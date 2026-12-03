//! 逐调用通知的消息数/序列化字节预算；提供方读循环只允许非阻塞入队。
use hub_protocol::{ErrorCode, RpcError};
use serde::Serialize;
use std::{io, sync::Arc};
use tokio::sync::{OwnedSemaphorePermit, Semaphore, mpsc};
use tokio_util::sync::CancellationToken;

pub const FEEDBACK_MESSAGES: usize = 32;
pub const FEEDBACK_BYTES: usize = 256 * 1024;
pub const FEEDBACK_FRAME_BYTES: usize = 64 * 1024;

/// 只计算到指定上限，不为了检查大消息先分配同样大的 JSON 缓冲。
pub(crate) fn serialized_size(value: &impl Serialize, limit: usize) -> Result<usize, String> {
    struct Counter {
        length: usize,
        limit: usize,
    }
    impl io::Write for Counter {
        fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
            if buffer.len() > self.limit.saturating_sub(self.length) {
                return Err(io::Error::other("serialized message exceeds byte limit"));
            }
            self.length += buffer.len();
            Ok(buffer.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let mut counter = Counter { length: 0, limit };
    serde_json::to_writer(&mut counter, value).map_err(|error| error.to_string())?;
    Ok(counter.length)
}

#[derive(Clone)]
pub(crate) struct FeedbackBudget {
    messages: Arc<Semaphore>,
    bytes: Arc<Semaphore>,
    error: Arc<std::sync::Mutex<Option<RpcError>>>,
    pub(crate) failed: CancellationToken,
}
impl FeedbackBudget {
    pub(crate) fn new() -> Self {
        Self {
            messages: Arc::new(Semaphore::new(FEEDBACK_MESSAGES)),
            bytes: Arc::new(Semaphore::new(FEEDBACK_BYTES)),
            error: Arc::new(std::sync::Mutex::new(None)),
            failed: CancellationToken::new(),
        }
    }
    pub(crate) fn error(&self) -> Option<RpcError> {
        self.error.lock().expect("feedback error lock").clone()
    }
    fn fail(&self, reason: &str) -> RpcError {
        let mut error = self.error.lock().expect("feedback error lock");
        let result = error
            .get_or_insert_with(|| {
                RpcError::business(
                    ErrorCode::ToolUnavailable,
                    format!("invocation feedback budget exceeded: {reason}"),
                )
            })
            .clone();
        self.failed.cancel();
        result
    }
}

/// 有界通知发送端；超限明确失败并使所属调用取消，不等待共享读循环。
pub struct FeedbackSender<T> {
    sender: mpsc::Sender<FeedbackItem<T>>,
    pub(crate) budget: FeedbackBudget,
}
/// 供内核嵌入调用方消费进度；网络转发内部保留预算直到写入结束。
pub struct FeedbackReceiver<T> {
    receiver: mpsc::Receiver<FeedbackItem<T>>,
}
impl<T> FeedbackReceiver<T> {
    pub async fn recv(&mut self) -> Option<T> {
        self.receiver.recv().await.map(|item| item.value)
    }
}
/// 创建具有默认通知预算的进度通道，替代无界嵌入调用回调。
#[must_use]
pub fn feedback_channel<T>() -> (FeedbackSender<T>, FeedbackReceiver<T>) {
    let (sender, receiver) = channel(FeedbackBudget::new());
    (sender, FeedbackReceiver { receiver })
}
impl<T> Clone for FeedbackSender<T> {
    fn clone(&self) -> Self {
        Self {
            sender: self.sender.clone(),
            budget: self.budget.clone(),
        }
    }
}
pub(crate) struct FeedbackItem<T> {
    pub(crate) value: T,
    _message: OwnedSemaphorePermit,
    _bytes: OwnedSemaphorePermit,
}
impl<T: Serialize> FeedbackSender<T> {
    /// 预算包含排队及正发送的通知，直到其写入结束才释放。
    /// # Errors
    /// 消息数、累计字节、单条大小超限，或接收端关闭时返回明确业务错误。
    /// # Panics
    /// 仅在内部预算锁已因其他panic中毒或内部长度约束被破坏时。
    pub fn send(&self, value: T) -> Result<(), RpcError> {
        if let Some(error) = self.budget.error() {
            return Err(error);
        }
        let length = serialized_size(&value, FEEDBACK_FRAME_BYTES)
            .map_err(|_| self.budget.fail("single notification > 64 KiB"))?;
        let message = self
            .budget
            .messages
            .clone()
            .try_acquire_owned()
            .map_err(|_| self.budget.fail("more than 32 outstanding notifications"))?;
        let bytes = self
            .budget
            .bytes
            .clone()
            .try_acquire_many_owned(u32::try_from(length).expect("bounded notification length"))
            .map_err(|_| {
                self.budget
                    .fail("more than 256 KiB outstanding notification JSON")
            })?;
        self.send_item(FeedbackItem {
            value,
            _message: message,
            _bytes: bytes,
        })
    }
    pub(crate) fn send_item(&self, item: FeedbackItem<T>) -> Result<(), RpcError> {
        self.sender
            .try_send(item)
            .map_err(|_| self.budget.fail("notification receiver closed or full"))
    }
}
pub(crate) fn channel<T>(
    budget: FeedbackBudget,
) -> (FeedbackSender<T>, mpsc::Receiver<FeedbackItem<T>>) {
    let (sender, receiver) = mpsc::channel(FEEDBACK_MESSAGES);
    (FeedbackSender { sender, budget }, receiver)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shared_budget_counts_messages_bytes_and_in_flight_items() {
        let budget = FeedbackBudget::new();
        let (sender, mut receiver) = channel(budget.clone());
        for _ in 0..FEEDBACK_MESSAGES {
            sender.send("small").unwrap();
        }
        let in_flight = receiver.try_recv().unwrap();
        assert!(sender.send("still full while writing").is_err());
        assert!(budget.failed.is_cancelled());
        drop(in_flight);
        drop(receiver);
        assert_eq!(budget.messages.available_permits(), FEEDBACK_MESSAGES);
        assert_eq!(budget.bytes.available_permits(), FEEDBACK_BYTES);

        let budget = FeedbackBudget::new();
        let (sender, receiver) = channel(budget.clone());
        for _ in 0..4 {
            sender.send("x".repeat(60 * 1024)).unwrap();
        }
        assert!(sender.send("x".repeat(20 * 1024)).is_err());
        drop(receiver);
        assert_eq!(budget.bytes.available_permits(), FEEDBACK_BYTES);

        let (sender, _receiver) = channel(FeedbackBudget::new());
        assert!(sender.send("x".repeat(FEEDBACK_FRAME_BYTES)).is_err());
        let (sender, _receiver) = channel(FeedbackBudget::new());
        sender.send("x".repeat(FEEDBACK_FRAME_BYTES - 2)).unwrap();
    }
}
