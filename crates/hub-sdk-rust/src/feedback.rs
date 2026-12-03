//! 调用方逐调用反馈顺序：共享读循环只做有界非阻塞入队，不执行用户回调。
use crate::{Cancellation, LogCallback, LogParams, ProgressCallback, ProgressParams, SdkError};
use serde_json::Value;
use std::sync::{Arc, Mutex};
use tokio::sync::{OwnedSemaphorePermit, Semaphore, mpsc, oneshot};

const MESSAGES: usize = 32;
const BYTES: usize = 256 * 1024;
const FRAME: usize = 64 * 1024;
type Reply = Arc<Mutex<Option<oneshot::Sender<Result<Value, SdkError>>>>>;

fn size(value: &impl serde::Serialize) -> Result<usize, SdkError> {
    struct Counter(usize);
    impl std::io::Write for Counter {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            if bytes.len() > FRAME.saturating_sub(self.0) {
                return Err(std::io::Error::other("feedback frame budget exceeded"));
            }
            self.0 += bytes.len();
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut counter = Counter(0);
    serde_json::to_writer(&mut counter, value).map_err(|_| {
        SdkError::Protocol("invocation feedback single frame exceeds 64 KiB".into())
    })?;
    Ok(counter.0)
}

enum Feedback {
    Progress(ProgressParams),
    Log(LogParams),
    Terminal(Result<Value, SdkError>),
}
struct Item {
    feedback: Feedback,
    // 包含执行中的回调，不能在出队时提前释放预算。
    _permits: Option<(OwnedSemaphorePermit, OwnedSemaphorePermit)>,
}
pub(super) struct Pending {
    queue: mpsc::Sender<Item>,
    reply: Reply,
    messages: Arc<Semaphore>,
    bytes: Arc<Semaphore>,
    pub(super) stopped: Cancellation,
    progress: bool,
    log: bool,
    cancel_on_drop: bool,
}
fn reply(sender: &Reply, result: Result<Value, SdkError>) {
    if let Some(sender) = sender
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take()
    {
        let _ = sender.send(result);
    }
}
impl Pending {
    pub(super) fn new(
        response: oneshot::Sender<Result<Value, SdkError>>,
        progress: Option<ProgressCallback>,
        log: Option<LogCallback>,
    ) -> Self {
        // 第33格只供终态使用；普通反馈仍严格受32条/256KiB/单条64KiB限制。
        let (queue, mut receiver) = mpsc::channel::<Item>(MESSAGES + 1);
        let response = Arc::new(Mutex::new(Some(response)));
        let stopped = Cancellation::default();
        let task_stopped = stopped.clone();
        let task_response = response.clone();
        let has_progress = progress.is_some();
        let has_log = log.is_some();
        tokio::spawn(async move {
            loop {
                let item = tokio::select! {
                    biased;
                    () = task_stopped.cancelled() => break,
                    item = receiver.recv() => match item {Some(item) => item, None => break},
                };
                // 回调合同仍要求快速返回；同步回调不能强制中断，但不会在共享读循环执行。
                let delivered =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        match &item.feedback {
                            Feedback::Progress(value) => {
                                if let Some(callback) = &progress {
                                    callback(value.clone());
                                }
                            }
                            Feedback::Log(value) => {
                                if let Some(callback) = &log {
                                    callback(value.clone());
                                }
                            }
                            Feedback::Terminal(_) => {}
                        }
                    }));
                if delivered.is_err() {
                    reply(
                        &task_response,
                        Err(SdkError::Protocol(
                            "invocation feedback callback panicked".into(),
                        )),
                    );
                    task_stopped.cancel();
                    break;
                }
                if let Feedback::Terminal(result) = item.feedback {
                    reply(&task_response, result);
                    break;
                }
            }
        });
        Self {
            queue,
            reply: response,
            messages: Arc::new(Semaphore::new(MESSAGES)),
            bytes: Arc::new(Semaphore::new(BYTES)),
            stopped,
            progress: has_progress,
            log: has_log,
            cancel_on_drop: true,
        }
    }
    fn enqueue(&self, feedback: Feedback, length: usize) -> Result<(), SdkError> {
        let error = || {
            SdkError::Protocol(
                "invocation feedback budget exceeded (32 messages / 256 KiB / single 64 KiB)"
                    .into(),
            )
        };
        if length > FRAME {
            return Err(error());
        }
        let message = self
            .messages
            .clone()
            .try_acquire_owned()
            .map_err(|_| error())?;
        let bytes = self
            .bytes
            .clone()
            .try_acquire_many_owned(u32::try_from(length).expect("bounded feedback frame"))
            .map_err(|_| error())?;
        self.queue
            .try_send(Item {
                feedback,
                _permits: Some((message, bytes)),
            })
            .map_err(|_| error())
    }
    pub(super) fn progress(&self, value: ProgressParams) -> Result<(), SdkError> {
        if !self.progress {
            return Ok(());
        }
        let length = size(&value)?;
        self.enqueue(Feedback::Progress(value), length)
    }
    pub(super) fn log(&self, value: LogParams) -> Result<(), SdkError> {
        if !self.log {
            return Ok(());
        }
        let length = size(&value)?;
        self.enqueue(Feedback::Log(value), length)
    }
    pub(super) fn finish(mut self, result: Result<Value, SdkError>) {
        // 所有前置反馈排队后才追加终态；保留槽保证结果不会因普通反馈满而消失。
        if self
            .queue
            .try_send(Item {
                feedback: Feedback::Terminal(result),
                _permits: None,
            })
            .is_err()
        {
            self.fail(SdkError::Disconnected);
        } else {
            self.cancel_on_drop = false;
        }
    }
    pub(super) fn fail(&self, error: SdkError) {
        self.stopped.cancel();
        reply(&self.reply, Err(error));
    }
}
impl Drop for Pending {
    fn drop(&mut self) {
        if self.cancel_on_drop {
            self.stopped.cancel();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::time::Duration;

    fn progress() -> ProgressParams {
        ProgressParams {
            invocation_id: "1".into(),
            progress: 0.25,
            message: Some("started".into()),
        }
    }
    fn log(length: usize) -> LogParams {
        LogParams {
            invocation_id: "1".into(),
            level: "info".into(),
            message: "x".repeat(length),
        }
    }
    #[tokio::test]
    async fn budgets_are_bounded_and_rejection_reclaims_queued_bytes() {
        for kind in ["messages", "bytes", "frame"] {
            let (tx, rx) = oneshot::channel();
            let pending = Pending::new(tx, Some(Arc::new(|_| {})), Some(Arc::new(|_| {})));
            let error = match kind {
                "messages" => {
                    for _ in 0..MESSAGES {
                        pending.progress(progress()).unwrap();
                    }
                    assert_eq!(pending.messages.available_permits(), 0);
                    pending.progress(progress()).unwrap_err()
                }
                "bytes" => {
                    for _ in 0..4 {
                        pending.log(log(60 * 1024)).unwrap();
                    }
                    pending.log(log(20 * 1024)).unwrap_err()
                }
                _ => pending.log(log(FRAME)).unwrap_err(),
            };
            let queue = pending.queue.clone();
            pending.fail(error);
            assert!(matches!(rx.await.unwrap(), Err(SdkError::Protocol(_))));
            tokio::time::timeout(Duration::from_secs(1), queue.closed())
                .await
                .unwrap();
            assert_eq!(pending.messages.available_permits(), MESSAGES);
            assert_eq!(pending.bytes.available_permits(), BYTES);
        }
    }
    #[tokio::test]
    async fn full_feedback_budget_reserves_terminal_slot_and_drains_in_order() {
        let (tx, rx) = oneshot::channel();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let capture = seen.clone();
        let pending = Pending::new(
            tx,
            Some(Arc::new(move |value| {
                capture.lock().unwrap().push(value.message.unwrap());
            })),
            None,
        );
        let bytes = pending.bytes.clone();
        for index in 0..MESSAGES {
            let mut value = progress();
            value.message = Some(index.to_string());
            pending.progress(value).unwrap();
        }
        pending.finish(Ok(json!("terminal")));
        assert_eq!(
            tokio::time::timeout(Duration::from_secs(1), rx)
                .await
                .unwrap()
                .unwrap()
                .unwrap(),
            json!("terminal")
        );
        assert_eq!(
            *seen.lock().unwrap(),
            (0..MESSAGES).map(|i| i.to_string()).collect::<Vec<_>>()
        );
        assert_eq!(bytes.available_permits(), BYTES);
    }
    #[tokio::test]
    async fn cancellation_after_wire_result_still_stops_waiting_callback_worker() {
        let (tx, rx) = oneshot::channel();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let capture = seen.clone();
        let pending = Pending::new(
            tx,
            Some(Arc::new(move |value| {
                capture.lock().unwrap().push(value.progress);
            })),
            None,
        );
        let stopped = pending.stopped.clone();
        let queue = pending.queue.clone();
        let bytes = pending.bytes.clone();
        pending.progress(progress()).unwrap();
        pending.finish(Ok(json!(true)));
        // 模拟exchange future超时/drop，pending已经因收到wire结果从共享表移除。
        stopped.cancel();
        drop(rx);
        tokio::time::timeout(Duration::from_secs(1), queue.closed())
            .await
            .unwrap();
        assert!(seen.lock().unwrap().is_empty());
        assert_eq!(bytes.available_permits(), BYTES);
    }
}
