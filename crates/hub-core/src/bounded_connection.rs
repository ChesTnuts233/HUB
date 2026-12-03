//! 会话内所有写路径共享预算/串行锁/期限；中断写入会毒化并关闭整个连接。
use crate::{RpcConnection, feedback::serialized_size};
use async_trait::async_trait;
use hub_protocol::Message;
use std::{sync::Arc, time::Duration};
use tokio::sync::{Mutex, Semaphore};
use tokio_util::sync::CancellationToken;

pub const CONNECTION_WRITE_TIMEOUT: Duration = Duration::from_secs(2);
pub const CONNECTION_CLOSE_TIMEOUT: Duration = Duration::from_millis(250);
pub const CONNECTION_MESSAGES: usize = 16;
pub const CONNECTION_BYTES: usize = 8 * 1024 * 1024 + 1;

/// 所有发送者共用的有界连接外壳。中断半帧后禁止继续复用底层流。
pub struct BoundedConnection {
    inner: Arc<dyn RpcConnection>,
    closed: CancellationToken,
    writer: Mutex<()>,
    messages: Arc<Semaphore>,
    bytes: Arc<Semaphore>,
}

impl BoundedConnection {
    #[must_use]
    pub fn new(inner: Arc<dyn RpcConnection>) -> Self {
        Self {
            inner,
            closed: CancellationToken::new(),
            writer: Mutex::new(()),
            messages: Arc::new(Semaphore::new(CONNECTION_MESSAGES)),
            bytes: Arc::new(Semaphore::new(CONNECTION_BYTES)),
        }
    }
    async fn shutdown(&self) {
        self.closed.cancel();
        // 所有在等锁/写底层的send都会观察closed并释放锁；close自身也有期限。
        let _ = tokio::time::timeout(CONNECTION_CLOSE_TIMEOUT, self.inner.close()).await;
    }
    pub fn is_closed(&self) -> bool {
        self.closed.is_cancelled()
    }
}
struct WriteGuard {
    closed: CancellationToken,
    complete: bool,
}
impl Drop for WriteGuard {
    fn drop(&mut self) {
        if !self.complete {
            self.closed.cancel();
        }
    }
}
#[async_trait]
impl RpcConnection for BoundedConnection {
    async fn receive(&self) -> Result<Option<Message>, String> {
        tokio::select! {
            biased;
            () = self.closed.cancelled() => { self.shutdown().await; Ok(None) }
            result = self.inner.receive() => result,
        }
    }
    async fn send(&self, message: Message) -> Result<(), String> {
        if self.closed.is_cancelled() {
            self.shutdown().await;
            return Err("RPC connection closed after interrupted or failed write".into());
        }
        let mut guard = WriteGuard {
            closed: self.closed.clone(),
            complete: false,
        };
        let result = async {
            let length = serialized_size(&message, CONNECTION_BYTES - 1)? + 1;
            let _message = self.messages.clone().try_acquire_owned()
                .map_err(|_| "RPC connection write message budget exceeded".to_owned())?;
            let _bytes = self.bytes.clone().try_acquire_many_owned(u32::try_from(length).expect("bounded frame length"))
                .map_err(|_| "RPC connection write byte budget exceeded".to_owned())?;
            let write = async {
                let _writer = self.writer.lock().await;
                self.inner.send(message).await
            };
            tokio::select! {
                biased;
                () = self.closed.cancelled() => Err("RPC connection write cancelled; connection closed".into()),
                result = tokio::time::timeout(CONNECTION_WRITE_TIMEOUT, write) =>
                    result.unwrap_or_else(|_| Err("RPC connection write timed out; connection closed".into())),
            }
        }.await;
        if result.is_err() {
            self.shutdown().await;
        } else {
            guard.complete = true;
        }
        result
    }
    async fn close(&self) {
        self.shutdown().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tokio::sync::Notify;

    #[derive(Default)]
    struct BlockedWriter {
        entered: Notify,
        writes: AtomicUsize,
        closes: AtomicUsize,
    }
    #[async_trait]
    impl RpcConnection for BlockedWriter {
        async fn receive(&self) -> Result<Option<Message>, String> {
            std::future::pending().await
        }
        async fn send(&self, _: Message) -> Result<(), String> {
            self.writes.fetch_add(1, Ordering::SeqCst);
            // 模拟已经写出半帧，不允许取消后再向同一流写入下一帧。
            self.entered.notify_one();
            std::future::pending().await
        }
        async fn close(&self) {
            self.closes.fetch_add(1, Ordering::SeqCst);
        }
    }
    fn message() -> Message {
        Message::Request(hub_protocol::Request::notification(
            "test",
            serde_json::json!({"small":true}),
        ))
    }
    #[tokio::test]
    async fn interrupted_partial_write_poison_closes_and_refuses_reuse() {
        let raw = Arc::new(BlockedWriter::default());
        let connection = Arc::new(BoundedConnection::new(raw.clone()));
        let writing = connection.clone();
        let task = tokio::spawn(async move { writing.send(message()).await });
        raw.entered.notified().await;
        task.abort();
        assert!(task.await.unwrap_err().is_cancelled());
        assert!(connection.is_closed());
        assert!(connection.receive().await.unwrap().is_none());
        assert!(connection.send(message()).await.is_err());
        assert_eq!(raw.writes.load(Ordering::SeqCst), 1);
        assert!(raw.closes.load(Ordering::SeqCst) >= 1);
    }
    #[tokio::test]
    async fn write_deadline_covers_live_pending_writer_and_read_loop() {
        let raw = Arc::new(BlockedWriter::default());
        let connection = BoundedConnection::new(raw.clone());
        let error = tokio::time::timeout(Duration::from_secs(3), connection.send(message()))
            .await
            .unwrap()
            .unwrap_err();
        assert!(error.contains("timed out"));
        assert!(connection.is_closed());
        assert!(connection.receive().await.unwrap().is_none());
        assert_eq!(connection.messages.available_permits(), CONNECTION_MESSAGES);
        assert_eq!(connection.bytes.available_permits(), CONNECTION_BYTES);
    }
    #[tokio::test]
    async fn competing_writers_have_message_byte_and_frame_bounds() {
        let raw = Arc::new(BlockedWriter::default());
        let connection = Arc::new(BoundedConnection::new(raw.clone()));
        let mut tasks = Vec::new();
        for _ in 0..CONNECTION_MESSAGES {
            let connection = connection.clone();
            tasks.push(tokio::spawn(
                async move { connection.send(message()).await },
            ));
        }
        tokio::time::timeout(Duration::from_secs(1), async {
            while connection.messages.available_permits() != 0 {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        let error = connection.send(message()).await.unwrap_err();
        assert!(error.contains("message budget"));
        for task in tasks {
            assert!(
                tokio::time::timeout(Duration::from_secs(1), task)
                    .await
                    .unwrap()
                    .unwrap()
                    .is_err()
            );
        }
        assert_eq!(connection.messages.available_permits(), CONNECTION_MESSAGES);
        assert_eq!(raw.writes.load(Ordering::SeqCst), 1);

        let mut connection = BoundedConnection::new(Arc::new(BlockedWriter::default()));
        connection.bytes = Arc::new(Semaphore::new(8));
        assert!(
            connection
                .send(message())
                .await
                .unwrap_err()
                .contains("byte budget")
        );
        assert!(connection.is_closed());
        let connection = BoundedConnection::new(Arc::new(BlockedWriter::default()));
        let huge = Message::Request(hub_protocol::Request::notification(
            "test",
            serde_json::json!("x".repeat(CONNECTION_BYTES)),
        ));
        assert!(connection.send(huge).await.is_err());
        assert!(connection.is_closed());
    }
}
