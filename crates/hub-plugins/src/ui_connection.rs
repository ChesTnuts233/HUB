//! 每帧读写前后重新核验宿主授权；失效关闭自己的会话，不扩大普通transport权限。
use async_trait::async_trait;
use hub_core::RpcConnection;
use hub_protocol::Message;
use std::{future::Future, pin::Pin, sync::Arc, time::Duration};
pub type UiLeaseCheck =
    Arc<dyn Fn() -> Pin<Box<dyn Future<Output = Result<(), String>> + Send>> + Send + Sync>;
pub struct UiLeaseConnection {
    pub inner: Arc<dyn RpcConnection>,
    pub check: UiLeaseCheck,
}
impl UiLeaseConnection {
    async fn verify(&self) -> Result<(), String> {
        tokio::time::timeout(Duration::from_secs(2), (self.check)())
            .await
            .map_err(|_| "UI authorization check timed out".to_owned())?
    }
}
#[async_trait]
impl RpcConnection for UiLeaseConnection {
    async fn receive(&self) -> Result<Option<Message>, String> {
        self.verify().await?;
        let message = self.inner.receive().await?;
        self.verify().await?;
        Ok(message)
    }
    async fn send(&self, message: Message) -> Result<(), String> {
        self.verify().await?;
        self.inner.send(message).await
    }
    async fn close(&self) {
        self.inner.close().await;
    }
}
