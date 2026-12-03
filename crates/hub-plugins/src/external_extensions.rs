//! 将已鉴权外部插件 RPC 实现接入内核扩展 Trait。
use async_trait::async_trait;
use hub_core::{
    DataProvider, ExtensionRegistry, Gateway, InvocationContext, Middleware, Plugin,
    PluginMetadata, RpcConnection, Runtime, Source, Transport,
    UiContribution as UiContributionTrait, UiContributionDescriptor,
};
use hub_protocol::{ErrorCode, ExtensionPoint, Message, RpcError, ToolManifest};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::{collections::HashSet, sync::Arc, time::Duration};
use tokio::sync::RwLock;
use tokio_util::sync::CancellationToken;

/// hubd 使用的七类外部插件扩展注册表。
#[derive(Default)]
pub struct ExternalExtensionRegistries {
    sessions: RwLock<std::collections::HashMap<String, ExternalPluginSessionSlot>>,
    /// 外部连接传输注册表。
    pub transports: ExtensionRegistry<dyn Transport>,
    /// 外部工具运行时注册表。
    pub runtimes: ExtensionRegistry<dyn Runtime>,
    /// 外部工具来源注册表。
    pub sources: ExtensionRegistry<dyn Source>,
    /// 外部数据提供者注册表。
    pub data_providers: ExtensionRegistry<dyn DataProvider>,
    /// 外部调用中间件注册表。
    pub middlewares: ExtensionRegistry<dyn Middleware>,
    /// 外部 UI 贡献注册表。
    pub ui_contributions: ExtensionRegistry<dyn UiContributionTrait>,
    /// 外部网关注册表。
    pub gateways: ExtensionRegistry<dyn Gateway>,
}

impl ExternalExtensionRegistries {
    /// 按插件清单把活动会话适配到每个声明的扩展点。
    ///
    /// # Errors
    /// 清单实现 ID 与会话声明不匹配，或注册表出现重复 ID 时返回错误。
    #[allow(clippy::too_many_lines)]
    pub async fn register(
        &self,
        manifest: &hub_protocol::PluginManifest,
        session: Arc<hub_core::ExternalPluginSession>,
    ) -> Result<(), String> {
        let plugin_id = manifest.plugin.id.clone();
        if let Some(existing) = self.sessions.read().await.get(&plugin_id).cloned() {
            existing.set_session(session).await?;
            return Ok(());
        }
        let slot = ExternalPluginSessionSlot::new(manifest);
        slot.set_session(session).await?;
        for implementation in &manifest.implements {
            let key = format!("{}:{}", manifest.plugin.id, implementation.id);
            match implementation.extension {
                ExtensionPoint::Transport => {
                    register_adapter(
                        &self.transports,
                        &key,
                        implementation.priority,
                        Arc::new(
                            ExternalTransportAdapter::new_dynamic(slot.clone(), &implementation.id)
                                .map_err(|error| error.to_string())?,
                        ),
                    )
                    .await?;
                }
                ExtensionPoint::Runtime => {
                    register_adapter(
                        &self.runtimes,
                        &key,
                        implementation.priority,
                        Arc::new(
                            ExternalRuntimeAdapter::new_dynamic(slot.clone(), &implementation.id)
                                .map_err(|error| error.to_string())?,
                        ),
                    )
                    .await?;
                }
                ExtensionPoint::Source => {
                    register_adapter(
                        &self.sources,
                        &key,
                        implementation.priority,
                        Arc::new(
                            ExternalSourceAdapter::new_dynamic(slot.clone(), &implementation.id)
                                .map_err(|error| error.to_string())?,
                        ),
                    )
                    .await?;
                }
                ExtensionPoint::DataProvider => {
                    register_adapter(
                        &self.data_providers,
                        &key,
                        implementation.priority,
                        Arc::new(
                            ExternalDataProviderAdapter::new_dynamic(
                                slot.clone(),
                                &implementation.id,
                            )
                            .map_err(|error| error.to_string())?,
                        ),
                    )
                    .await?;
                }
                ExtensionPoint::Middleware => {
                    register_adapter(
                        &self.middlewares,
                        &key,
                        implementation.priority,
                        Arc::new(
                            ExternalMiddlewareAdapter::new_dynamic(
                                slot.clone(),
                                &implementation.id,
                            )
                            .map_err(|error| error.to_string())?,
                        ),
                    )
                    .await?;
                }
                ExtensionPoint::Ui => {
                    register_adapter(
                        &self.ui_contributions,
                        &key,
                        implementation.priority,
                        Arc::new(ManifestUiContributionAdapter::from_manifest(manifest)),
                    )
                    .await?;
                }
                ExtensionPoint::Gateway => {
                    register_adapter(
                        &self.gateways,
                        &key,
                        implementation.priority,
                        Arc::new(
                            ExternalGatewayAdapter::new_dynamic(slot.clone(), &implementation.id)
                                .map_err(|error| error.to_string())?,
                        ),
                    )
                    .await?;
                }
            }
        }
        self.sessions.write().await.insert(plugin_id, slot);
        Ok(())
    }

    /// 注销插件的全部适配器，后续注册将建立新的会话槽。
    pub async fn unregister(&self, plugin_id: &str) {
        self.disconnect(plugin_id).await;
        self.sessions.write().await.remove(plugin_id);
        let prefix = format!("{plugin_id}:");
        macro_rules! clear {
            ($registry:expr) => {
                for (id, _) in $registry.ordered().await {
                    if id.starts_with(&prefix) {
                        $registry.remove(&id).await;
                    }
                }
            };
        }
        clear!(self.transports);
        clear!(self.runtimes);
        clear!(self.sources);
        clear!(self.data_providers);
        clear!(self.middlewares);
        clear!(self.ui_contributions);
        clear!(self.gateways);
    }

    /// 将崩溃插件的会话标为不可用，随后重新注册会恢复同一批动态适配器。
    pub async fn disconnect(&self, plugin_id: &str) {
        if let Some(slot) = self.sessions.read().await.get(plugin_id) {
            slot.clear().await;
        }
    }
}

async fn register_adapter<T: ?Sized + Send + Sync + 'static>(
    registry: &ExtensionRegistry<T>,
    id: &str,
    priority: i32,
    adapter: Arc<T>,
) -> Result<(), String> {
    if registry.get(id).await.is_some() {
        return Err(format!("外部扩展实现 ID 重复：{id}"));
    }
    registry.register(id, priority, adapter).await;
    Ok(())
}

#[derive(Clone)]
enum SessionAccess {
    Fixed(Arc<hub_core::ExternalPluginSession>),
    Dynamic(ExternalPluginSessionSlot),
}

/// 可在插件重启后重新绑定 RPC 会话的扩展句柄。
#[derive(Clone)]
pub struct ExternalPluginSessionSlot {
    session: Arc<RwLock<Option<Arc<hub_core::ExternalPluginSession>>>>,
    metadata: PluginMetadata,
    declarations: HashSet<(ExtensionPoint, String)>,
}

impl ExternalPluginSessionSlot {
    fn new(manifest: &hub_protocol::PluginManifest) -> Self {
        Self {
            session: Arc::new(RwLock::new(None)),
            metadata: PluginMetadata {
                id: manifest.plugin.id.clone(),
                version: manifest.plugin.version.clone(),
                dependencies: manifest.plugin.dependencies.clone(),
            },
            declarations: manifest
                .implements
                .iter()
                .map(|implementation| (implementation.extension.clone(), implementation.id.clone()))
                .collect(),
        }
    }

    async fn set_session(
        &self,
        session: Arc<hub_core::ExternalPluginSession>,
    ) -> Result<(), String> {
        if session.plugin_id != self.metadata.id || session.plugin_version != self.metadata.version
        {
            return Err("重启后的插件身份与已注册会话不匹配".into());
        }
        *self.session.write().await = Some(session);
        Ok(())
    }

    async fn clear(&self) {
        *self.session.write().await = None;
    }

    async fn current(&self) -> Result<Arc<hub_core::ExternalPluginSession>, RpcError> {
        self.session
            .read()
            .await
            .clone()
            .ok_or_else(|| RpcError::business(ErrorCode::ToolCrashed, "外部插件当前未连接"))
    }

    fn declares(&self, extension: &ExtensionPoint, id: &str) -> bool {
        self.declarations
            .contains(&(extension.clone(), id.to_owned()))
    }
}

#[derive(Clone)]
struct AdapterIdentity {
    session: SessionAccess,
    extension: ExtensionPoint,
    implementation_id: String,
}

/// 通过已声明 transport 扩展实现创建外部 RPC 活连接。
pub struct ExternalTransportAdapter(AdapterIdentity);
impl ExternalTransportAdapter {
    /// 绑定清单中声明的 transport 实现。
    ///
    /// # Errors
    /// 会话未声明该实现时返回错误。
    pub fn new(
        session: Arc<hub_core::ExternalPluginSession>,
        id: &str,
    ) -> Result<Self, AdapterError> {
        Ok(Self(identity(session, ExtensionPoint::Transport, id)?))
    }
    fn new_dynamic(slot: ExternalPluginSessionSlot, id: &str) -> Result<Self, AdapterError> {
        Ok(Self(identity_dynamic(slot, ExtensionPoint::Transport, id)?))
    }
}
#[async_trait]
impl Plugin for ExternalTransportAdapter {
    fn metadata(&self) -> PluginMetadata {
        self.0.metadata()
    }
}
#[async_trait]
impl Transport for ExternalTransportAdapter {
    async fn accept(&self) -> Result<Box<dyn RpcConnection>, String> {
        let value = self
            .0
            .call("accept", Value::Null)
            .await
            .map_err(|error| error.message)?;
        let connection_id = value
            .get("connection_id")
            .and_then(Value::as_str)
            .ok_or_else(|| "transport.accept 必须返回 connection_id".to_owned())?;
        Ok(Box::new(ExternalTransportConnection {
            identity: self.0.clone(),
            connection_id: connection_id.to_owned(),
        }))
    }
}

struct ExternalTransportConnection {
    identity: AdapterIdentity,
    connection_id: String,
}
#[async_trait]
impl RpcConnection for ExternalTransportConnection {
    async fn receive(&self) -> Result<Option<Message>, String> {
        let value = self
            .identity
            .call("receive", json!({"connection_id":self.connection_id}))
            .await
            .map_err(|error| error.message)?;
        if value.is_null() {
            return Ok(None);
        }
        let message = value.get("message").cloned().unwrap_or(value);
        decode(message).map(Some)
    }

    async fn send(&self, message: Message) -> Result<(), String> {
        self.identity
            .call(
                "send",
                json!({"connection_id":self.connection_id,"message":message}),
            )
            .await
            .map_err(|error| error.message)?;
        Ok(())
    }

    async fn close(&self) {
        let _ = self
            .identity
            .call("close", json!({"connection_id":self.connection_id}))
            .await;
    }
}
impl AdapterIdentity {
    fn metadata(&self) -> PluginMetadata {
        match &self.session {
            SessionAccess::Fixed(session) => PluginMetadata {
                id: session.plugin_id.clone(),
                version: session.plugin_version.clone(),
                dependencies: session.plugin_dependencies.clone(),
            },
            SessionAccess::Dynamic(slot) => slot.metadata.clone(),
        }
    }
    async fn call(&self, operation: &str, input: Value) -> Result<Value, RpcError> {
        let session = match &self.session {
            SessionAccess::Fixed(session) => session.clone(),
            SessionAccess::Dynamic(slot) => slot.current().await?,
        };
        session
            .invoke(
                self.extension.clone(),
                &self.implementation_id,
                operation,
                input,
                Duration::from_secs(30),
            )
            .await
    }
}

/// 创建外部扩展适配器时的错误。
#[derive(Debug, thiserror::Error)]
pub enum AdapterError {
    /// 会话未声明对应扩展实现。
    #[error("外部插件未声明 {extension:?} 实现 {implementation_id}")]
    Undeclared {
        extension: ExtensionPoint,
        implementation_id: String,
    },
}

fn identity(
    session: Arc<hub_core::ExternalPluginSession>,
    extension: ExtensionPoint,
    implementation_id: &str,
) -> Result<AdapterIdentity, AdapterError> {
    if !session.declares(&extension, implementation_id) {
        return Err(AdapterError::Undeclared {
            extension,
            implementation_id: implementation_id.into(),
        });
    }
    Ok(AdapterIdentity {
        session: SessionAccess::Fixed(session),
        extension,
        implementation_id: implementation_id.into(),
    })
}

fn identity_dynamic(
    slot: ExternalPluginSessionSlot,
    extension: ExtensionPoint,
    implementation_id: &str,
) -> Result<AdapterIdentity, AdapterError> {
    if !slot.declares(&extension, implementation_id) {
        return Err(AdapterError::Undeclared {
            extension,
            implementation_id: implementation_id.into(),
        });
    }
    Ok(AdapterIdentity {
        session: SessionAccess::Dynamic(slot),
        extension,
        implementation_id: implementation_id.into(),
    })
}

/// 外部 Runtime Trait 适配器。
pub struct ExternalRuntimeAdapter(AdapterIdentity);
impl ExternalRuntimeAdapter {
    /// 绑定清单已声明的 runtime 实现。
    ///
    /// # Errors
    /// 会话未声明该实现时返回错误。
    pub fn new(
        session: Arc<hub_core::ExternalPluginSession>,
        id: &str,
    ) -> Result<Self, AdapterError> {
        Ok(Self(identity(session, ExtensionPoint::Runtime, id)?))
    }
    fn new_dynamic(slot: ExternalPluginSessionSlot, id: &str) -> Result<Self, AdapterError> {
        Ok(Self(identity_dynamic(slot, ExtensionPoint::Runtime, id)?))
    }
}
#[async_trait]
impl Plugin for ExternalRuntimeAdapter {
    fn metadata(&self) -> PluginMetadata {
        self.0.metadata()
    }
}
#[async_trait]
impl Runtime for ExternalRuntimeAdapter {
    async fn ensure_running(&self, tool_id: &str) -> Result<(), RpcError> {
        self.0
            .call("ensure_running", json!({"tool_id":tool_id}))
            .await?;
        Ok(())
    }
    async fn after_invoke(&self, tool_id: &str) {
        let _ = self
            .0
            .call("after_invoke", json!({"tool_id":tool_id}))
            .await;
    }
}

/// 外部 Source Trait 适配器。
pub struct ExternalSourceAdapter(AdapterIdentity);
impl ExternalSourceAdapter {
    /// 绑定清单已声明的 source 实现。
    ///
    /// # Errors
    /// 会话未声明该实现时返回错误。
    pub fn new(
        session: Arc<hub_core::ExternalPluginSession>,
        id: &str,
    ) -> Result<Self, AdapterError> {
        Ok(Self(identity(session, ExtensionPoint::Source, id)?))
    }
    fn new_dynamic(slot: ExternalPluginSessionSlot, id: &str) -> Result<Self, AdapterError> {
        Ok(Self(identity_dynamic(slot, ExtensionPoint::Source, id)?))
    }
}
#[async_trait]
impl Plugin for ExternalSourceAdapter {
    fn metadata(&self) -> PluginMetadata {
        self.0.metadata()
    }
}
#[async_trait]
impl Source for ExternalSourceAdapter {
    async fn list(&self) -> Result<Vec<ToolManifest>, String> {
        let value = self
            .0
            .call("list", Value::Null)
            .await
            .map_err(|error| error.message)?;
        decode(value.get("items").cloned().unwrap_or(value))
    }
    async fn install(&self, id: &str, version: Option<&str>) -> Result<ToolManifest, String> {
        let value = self
            .0
            .call("install", json!({"id":id,"version":version}))
            .await
            .map_err(|error| error.message)?;
        decode(value)
    }
}

/// 外部 `DataProvider` Trait 适配器。
pub struct ExternalDataProviderAdapter(AdapterIdentity);
impl ExternalDataProviderAdapter {
    /// 绑定清单已声明的 `data_provider` 实现。
    ///
    /// # Errors
    /// 会话未声明该实现时返回错误。
    pub fn new(
        session: Arc<hub_core::ExternalPluginSession>,
        id: &str,
    ) -> Result<Self, AdapterError> {
        Ok(Self(identity(session, ExtensionPoint::DataProvider, id)?))
    }
    fn new_dynamic(slot: ExternalPluginSessionSlot, id: &str) -> Result<Self, AdapterError> {
        Ok(Self(identity_dynamic(
            slot,
            ExtensionPoint::DataProvider,
            id,
        )?))
    }
}
#[async_trait]
impl Plugin for ExternalDataProviderAdapter {
    fn metadata(&self) -> PluginMetadata {
        self.0.metadata()
    }
}
#[async_trait]
impl DataProvider for ExternalDataProviderAdapter {
    async fn get(&self, tool_id: &str, key: &str) -> Result<Option<Value>, String> {
        let value = self
            .0
            .call("get", json!({"tool_id":tool_id,"key":key}))
            .await
            .map_err(|error| error.message)?;
        decode(value.get("value").cloned().unwrap_or(Value::Null))
    }
    async fn set(&self, tool_id: &str, key: &str, value: Value) -> Result<(), String> {
        self.0
            .call("set", json!({"tool_id":tool_id,"key":key,"value":value}))
            .await
            .map_err(|error| error.message)?;
        Ok(())
    }
    async fn query(&self, tool_id: &str, query: Value) -> Result<Vec<Value>, String> {
        let value = self
            .0
            .call("query", json!({"tool_id":tool_id,"query":query}))
            .await
            .map_err(|error| error.message)?;
        decode(value.get("items").cloned().unwrap_or(value))
    }
}

/// 外部 Middleware Trait 适配器。
pub struct ExternalMiddlewareAdapter(AdapterIdentity);
impl ExternalMiddlewareAdapter {
    /// 绑定清单已声明的 middleware 实现。
    ///
    /// # Errors
    /// 会话未声明该实现时返回错误。
    pub fn new(
        session: Arc<hub_core::ExternalPluginSession>,
        id: &str,
    ) -> Result<Self, AdapterError> {
        Ok(Self(identity(session, ExtensionPoint::Middleware, id)?))
    }
    fn new_dynamic(slot: ExternalPluginSessionSlot, id: &str) -> Result<Self, AdapterError> {
        Ok(Self(identity_dynamic(
            slot,
            ExtensionPoint::Middleware,
            id,
        )?))
    }
}
#[async_trait]
impl Plugin for ExternalMiddlewareAdapter {
    fn metadata(&self) -> PluginMetadata {
        self.0.metadata()
    }
}
#[async_trait]
impl Middleware for ExternalMiddlewareAdapter {
    async fn before_invoke(&self, context: &InvocationContext) -> Result<(), RpcError> {
        let result = self
            .0
            .call(
                "before_invoke",
                json!({
                    "caller_tool":context.caller_tool,
                    "caller_session":context.caller_session,
                    "target_tool":context.target_tool,
                    "capability":context.capability,
                    "input":context.input,
                }),
            )
            .await?;
        match result.get("allow").and_then(Value::as_bool) {
            Some(true) => Ok(()),
            Some(false) => Err(RpcError::business(
                ErrorCode::PermissionDenied,
                result
                    .get("reason")
                    .and_then(Value::as_str)
                    .unwrap_or("middleware rejected invocation"),
            )),
            None => Err(RpcError::business(
                ErrorCode::InvalidParams,
                "middleware response must contain boolean allow",
            )),
        }
    }
}

/// 将清单中的 UI contribution 转为内核 UI 扩展接口。
pub struct ManifestUiContributionAdapter {
    metadata: PluginMetadata,
    contributions: Vec<UiContributionDescriptor>,
}
impl ManifestUiContributionAdapter {
    /// 从插件清单构造静态 UI 贡献适配器。
    #[must_use]
    pub fn from_manifest(manifest: &hub_protocol::PluginManifest) -> Self {
        Self {
            metadata: PluginMetadata {
                id: manifest.plugin.id.clone(),
                version: manifest.plugin.version.clone(),
                dependencies: manifest.plugin.dependencies.clone(),
            },
            contributions: manifest
                .ui
                .iter()
                .map(|entry| UiContributionDescriptor {
                    id: entry.id.clone(),
                    kind: entry.kind.clone(),
                    title: entry.title.clone(),
                    entry: entry.entry.clone(),
                })
                .collect(),
        }
    }
}
#[async_trait]
impl Plugin for ManifestUiContributionAdapter {
    fn metadata(&self) -> PluginMetadata {
        self.metadata.clone()
    }
}
#[async_trait]
impl UiContributionTrait for ManifestUiContributionAdapter {
    fn contributions(&self) -> Vec<UiContributionDescriptor> {
        self.contributions.clone()
    }
}

/// 外部 Gateway Trait 适配器。
pub struct ExternalGatewayAdapter(AdapterIdentity);
impl ExternalGatewayAdapter {
    /// 绑定清单已声明的 gateway 实现。
    ///
    /// # Errors
    /// 会话未声明该实现时返回错误。
    pub fn new(
        session: Arc<hub_core::ExternalPluginSession>,
        id: &str,
    ) -> Result<Self, AdapterError> {
        Ok(Self(identity(session, ExtensionPoint::Gateway, id)?))
    }
    fn new_dynamic(slot: ExternalPluginSessionSlot, id: &str) -> Result<Self, AdapterError> {
        Ok(Self(identity_dynamic(slot, ExtensionPoint::Gateway, id)?))
    }
}
#[async_trait]
impl Plugin for ExternalGatewayAdapter {
    fn metadata(&self) -> PluginMetadata {
        self.0.metadata()
    }
}
#[async_trait]
impl Gateway for ExternalGatewayAdapter {
    async fn serve(&self, shutdown: CancellationToken) -> Result<(), String> {
        self.0
            .call("serve.start", Value::Null)
            .await
            .map_err(|error| error.message)?;
        shutdown.cancelled().await;
        self.0
            .call("serve.stop", Value::Null)
            .await
            .map_err(|error| error.message)?;
        Ok(())
    }
}

fn decode<T: DeserializeOwned>(value: Value) -> Result<T, String> {
    serde_json::from_value(value).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use hub_protocol::{
        ExtensionInvokeParams, ExtensionInvokeResult, PluginDescribeParams, PluginHelloParams,
        PluginImplementation, PluginImplementationDescriptor, PluginInfo, PluginManifest,
        PluginRuntimeKind, ProtocolVersion, Request, RequestId, Response, method,
    };
    use tokio::sync::mpsc;

    struct MemoryConnection {
        incoming: tokio::sync::Mutex<mpsc::UnboundedReceiver<Message>>,
        outgoing: mpsc::UnboundedSender<Message>,
    }

    fn memory_pair() -> (Arc<MemoryConnection>, Arc<MemoryConnection>) {
        let (left_sender, left_receiver) = mpsc::unbounded_channel();
        let (right_sender, right_receiver) = mpsc::unbounded_channel();
        (
            Arc::new(MemoryConnection {
                incoming: tokio::sync::Mutex::new(left_receiver),
                outgoing: right_sender,
            }),
            Arc::new(MemoryConnection {
                incoming: tokio::sync::Mutex::new(right_receiver),
                outgoing: left_sender,
            }),
        )
    }

    #[async_trait]
    impl RpcConnection for MemoryConnection {
        async fn receive(&self) -> Result<Option<Message>, String> {
            Ok(self.incoming.lock().await.recv().await)
        }
        async fn send(&self, message: Message) -> Result<(), String> {
            self.outgoing
                .send(message)
                .map_err(|error| error.to_string())
        }
        async fn close(&self) {}
    }

    fn manifest() -> PluginManifest {
        PluginManifest {
            plugin: PluginInfo {
                id: "com.example.transport".into(),
                name: "Transport fixture".into(),
                version: "1.0.0".into(),
                description: String::new(),
                dependencies: Vec::new(),
            },
            implements: vec![PluginImplementation {
                extension: ExtensionPoint::Transport,
                id: "fixture".into(),
                priority: 0,
            }],
            runtime: PluginRuntimeKind::Exe,
            entry: "plugin.exe".into(),
            ui: vec![],
            requires: Vec::new(),
            settings: Vec::new(),
        }
    }

    #[tokio::test]
    #[allow(clippy::too_many_lines)]
    async fn external_transport_forwards_active_rpc_connections() {
        let manifest = manifest();
        let plugin_manifest = manifest.clone();
        let (hub, plugin) = memory_pair();
        let (sent_sender, mut sent_receiver) = mpsc::unbounded_channel::<Message>();
        let plugin_task = tokio::spawn(async move {
            plugin
                .send(Message::Request(Request::new(
                    method::PLUGIN_HELLO,
                    serde_json::to_value(PluginHelloParams {
                        token: "secret".into(),
                        plugin_id: "com.example.transport".into(),
                        version: "1.0.0".into(),
                        protocol: ProtocolVersion::new(1, 0),
                    })
                    .unwrap(),
                    RequestId::Number(1),
                )))
                .await
                .unwrap();
            assert!(matches!(
                plugin.receive().await.unwrap(),
                Some(Message::Response(_))
            ));
            plugin
                .send(Message::Request(Request::new(
                    method::PLUGIN_DESCRIBE,
                    serde_json::to_value(PluginDescribeParams {
                        implementations: plugin_manifest
                            .implements
                            .iter()
                            .map(|item| PluginImplementationDescriptor {
                                extension: item.extension.clone(),
                                id: item.id.clone(),
                                priority: item.priority,
                            })
                            .collect(),
                    })
                    .unwrap(),
                    RequestId::Number(2),
                )))
                .await
                .unwrap();
            assert!(matches!(
                plugin.receive().await.unwrap(),
                Some(Message::Response(_))
            ));

            while let Some(Message::Request(request)) = plugin.receive().await.unwrap() {
                let call: ExtensionInvokeParams =
                    serde_json::from_value(request.params.unwrap()).unwrap();
                let output = match call.operation.as_str() {
                    "accept" => serde_json::json!({"connection_id":"remote-1"}),
                    "receive" => serde_json::to_value(Message::Request(Request::new(
                        "tool.invoke",
                        serde_json::json!({"capability":"com.example.echo"}),
                        RequestId::String("remote-call".into()),
                    )))
                    .unwrap(),
                    "send" => {
                        sent_sender
                            .send(serde_json::from_value(call.input["message"].clone()).unwrap())
                            .unwrap();
                        Value::Null
                    }
                    "close" => Value::Null,
                    other => panic!("unexpected transport operation: {other}"),
                };
                plugin
                    .send(Message::Response(Response {
                        jsonrpc: "2.0".into(),
                        result: serde_json::to_value(ExtensionInvokeResult { output }).unwrap(),
                        id: request.id.unwrap(),
                    }))
                    .await
                    .unwrap();
                if call.operation == "close" {
                    break;
                }
            }
        });

        let session = Arc::new(
            tokio::time::timeout(
                Duration::from_secs(5),
                hub_core::accept_external_plugin(hub, &manifest, "secret"),
            )
            .await
            .unwrap()
            .unwrap(),
        );
        let transport = ExternalTransportAdapter::new(session, "fixture").unwrap();
        let connection = tokio::time::timeout(Duration::from_secs(5), transport.accept())
            .await
            .unwrap()
            .unwrap();
        assert!(matches!(
            tokio::time::timeout(Duration::from_secs(5), connection.receive())
                .await
                .unwrap()
                .unwrap(),
            Some(Message::Request(_))
        ));
        let expected = Message::Response(Response {
            jsonrpc: "2.0".into(),
            result: json!({"ok":true}),
            id: RequestId::Number(9),
        });
        tokio::time::timeout(Duration::from_secs(5), connection.send(expected.clone()))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            tokio::time::timeout(Duration::from_secs(5), sent_receiver.recv())
                .await
                .unwrap()
                .unwrap(),
            expected
        );
        tokio::time::timeout(Duration::from_secs(5), connection.close())
            .await
            .unwrap();
        tokio::time::timeout(Duration::from_secs(5), plugin_task)
            .await
            .unwrap()
            .unwrap();
    }
}
