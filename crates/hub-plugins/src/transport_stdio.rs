//! 供 HUB 拉起子进程使用的 stdio JSON-RPC 传输。
use async_trait::async_trait;
use hub_core::{Plugin, PluginMetadata, RpcConnection, Transport};
use hub_protocol::{Message, read_frame, write_frame};
use std::sync::Arc;
use tokio::{
    io::{AsyncWriteExt, BufReader},
    process::{ChildStdin, ChildStdout},
    sync::{Mutex, mpsc},
};

/// stdio 传输连接的最大 JSON 帧大小。
pub const DEFAULT_MAX_FRAME_BYTES: usize = 8 * 1024 * 1024;

/// 管理 HUB 子进程 stdio 连接的传输插件。
pub struct StdioTransport {
    sender: mpsc::UnboundedSender<Arc<StdioConnection>>,
    receiver: Mutex<mpsc::UnboundedReceiver<Arc<StdioConnection>>>,
}
impl Default for StdioTransport {
    fn default() -> Self {
        let (sender, receiver) = mpsc::unbounded_channel();
        Self {
            sender,
            receiver: Mutex::new(receiver),
        }
    }
}
impl StdioTransport {
    /// 将已启动子进程的 stdout/stdin 挂接为 JSON-RPC 连接。
    pub fn attach(&self, stdout: ChildStdout, stdin: ChildStdin) -> Arc<StdioConnection> {
        let connection = Arc::new(StdioConnection::new(stdout, stdin, DEFAULT_MAX_FRAME_BYTES));
        let _ = self.sender.send(connection.clone());
        connection
    }
}
#[async_trait]
impl Plugin for StdioTransport {
    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            id: "transport-stdio".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            dependencies: vec![],
        }
    }
}
#[async_trait]
impl Transport for StdioTransport {
    async fn accept(&self) -> Result<Box<dyn RpcConnection>, String> {
        self.receiver
            .lock()
            .await
            .recv()
            .await
            .map(|connection| Box::new(StdioProxy(connection)) as Box<dyn RpcConnection>)
            .ok_or_else(|| "stdio 连接队列已关闭".to_owned())
    }
}

/// 双向 stdio JSON-RPC 连接；子进程日志应写 stderr。
pub struct StdioConnection {
    reader: Mutex<BufReader<ChildStdout>>,
    writer: Mutex<ChildStdin>,
    max_frame_bytes: usize,
}
impl StdioConnection {
    /// 创建连接。
    #[must_use]
    pub fn new(stdout: ChildStdout, stdin: ChildStdin, max_frame_bytes: usize) -> Self {
        Self {
            reader: Mutex::new(BufReader::new(stdout)),
            writer: Mutex::new(stdin),
            max_frame_bytes,
        }
    }
}
#[async_trait]
impl RpcConnection for StdioConnection {
    async fn receive(&self) -> Result<Option<Message>, String> {
        read_frame(&mut *self.reader.lock().await, self.max_frame_bytes)
            .await
            .map_err(|e| e.to_string())
    }
    async fn send(&self, message: Message) -> Result<(), String> {
        write_frame(
            &mut *self.writer.lock().await,
            &message,
            self.max_frame_bytes,
        )
        .await
        .map_err(|e| e.to_string())
    }
    async fn close(&self) {
        let _ = self.writer.lock().await.shutdown().await;
    }
}

// Transport::accept consumes boxed trait objects; the proxy keeps the same connection alive.
struct StdioProxy(Arc<StdioConnection>);
#[async_trait]
impl RpcConnection for StdioProxy {
    async fn receive(&self) -> Result<Option<Message>, String> {
        self.0.receive().await
    }
    async fn send(&self, message: Message) -> Result<(), String> {
        self.0.send(message).await
    }
    async fn close(&self) {
        self.0.close().await;
    }
}
