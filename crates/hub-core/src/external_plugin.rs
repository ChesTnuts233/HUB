//! 已启动外部插件的 RPC 握手与扩展调用会话。
use crate::RpcConnection;
use hub_protocol::{
    EmptyResult, ErrorCode, ErrorResponse, ExtensionInvokeParams, ExtensionInvokeResult, Message,
    PluginDescribeParams, PluginHelloParams, PluginHelloResult, PluginLifecycleAction,
    PluginLifecycleParams, ProtocolVersion, Request, RequestId, Response, RpcError, method,
};
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    sync::{
        Arc,
        atomic::{AtomicI64, Ordering},
    },
    time::Duration,
};
use tokio::sync::{Mutex, oneshot};

type PendingPluginCalls = Arc<Mutex<HashMap<i64, oneshot::Sender<Result<Value, RpcError>>>>>;

/// 完成 handshake 与清单声明核对后的外部插件 RPC 连接。
pub struct ExternalPluginSession {
    connection: Arc<dyn RpcConnection>,
    pending: PendingPluginCalls,
    next_id: AtomicI64,
    reader: tokio::task::JoinHandle<()>,
    implementations: HashSet<(hub_protocol::ExtensionPoint, String)>,
    pub plugin_id: String,
    pub plugin_version: String,
    pub plugin_dependencies: Vec<String>,
    pub session_id: String,
    pub protocol: ProtocolVersion,
}

/// 接收插件的 hello 和 describe，校验令牌、协议版本及其扩展声明。
///
/// 成功后启动响应分派任务，并返回可发送生命周期和扩展调用请求的会话。
///
/// # Errors
/// 首帧缺失/顺序错误、插件身份或令牌不符、协议主版本冲突、声明与清单不匹配时失败。
#[allow(clippy::too_many_lines)]
pub async fn accept_external_plugin(
    connection: Arc<dyn RpcConnection>,
    manifest: &hub_protocol::PluginManifest,
    expected_token: &str,
) -> Result<ExternalPluginSession, String> {
    let Some(Message::Request(hello_request)) = connection.receive().await? else {
        return Err("外部插件必须首先发送 plugin.hello 请求".into());
    };
    if hello_request.method != method::PLUGIN_HELLO {
        return Err("外部插件首个方法必须是 plugin.hello".into());
    }
    let hello: PluginHelloParams =
        decode(hello_request.params.unwrap_or(Value::Null)).map_err(|error| error.message)?;
    if hello.token != expected_token
        || hello.plugin_id != manifest.plugin.id
        || hello.version != manifest.plugin.version
    {
        return Err("外部插件 token、ID 或版本与启动清单不匹配".into());
    }
    let protocol = ProtocolVersion::new(1, 0)
        .negotiate(hello.protocol)
        .ok_or_else(|| "插件协议主版本不兼容".to_owned())?;
    let session_id = uuid::Uuid::new_v4().to_string();
    send_reply(
        connection.as_ref(),
        hello_request.id,
        Ok(serde_json::to_value(PluginHelloResult {
            protocol,
            session_id: session_id.clone(),
        })
        .map_err(|error| error.to_string())?),
    )
    .await?;

    let Some(Message::Request(describe_request)) = connection.receive().await? else {
        return Err("plugin.hello 后必须发送 plugin.describe 请求".into());
    };
    if describe_request.method != method::PLUGIN_DESCRIBE {
        return Err("plugin.hello 后的方法必须是 plugin.describe".into());
    }
    let describe: PluginDescribeParams =
        decode(describe_request.params.unwrap_or(Value::Null)).map_err(|error| error.message)?;
    let expected: HashSet<_> = manifest
        .implements
        .iter()
        .map(|item| (item.extension.clone(), item.id.clone(), item.priority))
        .collect();
    let actual: HashSet<_> = describe
        .implementations
        .iter()
        .map(|item| (item.extension.clone(), item.id.clone(), item.priority))
        .collect();
    if actual != expected || actual.len() != describe.implementations.len() {
        let error = RpcError::business(
            ErrorCode::InvalidParams,
            "plugin.describe implementations must exactly match hub.plugin.toml",
        );
        send_reply(connection.as_ref(), describe_request.id, Err(error.clone())).await?;
        return Err(error.message);
    }
    send_reply(
        connection.as_ref(),
        describe_request.id,
        Ok(serde_json::to_value(EmptyResult {}).map_err(|error| error.to_string())?),
    )
    .await?;

    let pending: PendingPluginCalls = Arc::new(Mutex::new(HashMap::new()));
    let dispatch_pending = pending.clone();
    let dispatch_connection = connection.clone();
    let reader = tokio::spawn(async move {
        loop {
            let Ok(Some(message)) = dispatch_connection.receive().await else {
                break;
            };
            let (id, result) = match message {
                Message::Response(response) => (response.id, Ok(response.result)),
                Message::Error(error) => {
                    let Some(id) = error.id else { continue };
                    (id, Err(error.error))
                }
                Message::Request(_) => continue,
            };
            let RequestId::Number(id) = id else { continue };
            if let Some(sender) = dispatch_pending.lock().await.remove(&id) {
                let _ = sender.send(result);
            }
        }
    });
    Ok(ExternalPluginSession {
        connection,
        pending,
        next_id: AtomicI64::new(1),
        reader,
        implementations: actual
            .into_iter()
            .map(|(extension, id, _)| (extension, id))
            .collect(),
        plugin_id: manifest.plugin.id.clone(),
        plugin_version: manifest.plugin.version.clone(),
        plugin_dependencies: manifest.plugin.dependencies.clone(),
        session_id,
        protocol,
    })
}

impl Drop for ExternalPluginSession {
    fn drop(&mut self) {
        self.reader.abort();
    }
}

impl ExternalPluginSession {
    /// 判断该会话是否在插件清单中声明了扩展实现。
    #[must_use]
    pub fn declares(
        &self,
        extension: &hub_protocol::ExtensionPoint,
        implementation_id: &str,
    ) -> bool {
        self.implementations
            .contains(&(extension.clone(), implementation_id.to_owned()))
    }

    /// 请求外部插件启动其已声明的实现。
    ///
    /// # Errors
    /// RPC 传输失败、超时或插件返回错误时失败。
    pub async fn start(&self) -> Result<(), RpcError> {
        self.lifecycle(PluginLifecycleAction::Start).await
    }

    /// 请求外部插件停止。
    ///
    /// # Errors
    /// RPC 传输失败、超时或插件返回错误时失败。
    pub async fn stop(&self) -> Result<(), RpcError> {
        self.lifecycle(PluginLifecycleAction::Stop).await
    }

    /// 调用清单中声明的扩展实现。
    ///
    /// # Errors
    /// 未声明的实现返回权限错误；传输、超时或插件错误会原样返回。
    pub async fn invoke(
        &self,
        extension: hub_protocol::ExtensionPoint,
        implementation_id: &str,
        operation: &str,
        input: Value,
        timeout: Duration,
    ) -> Result<Value, RpcError> {
        if !self.declares(&extension, implementation_id) {
            return Err(RpcError::business(
                ErrorCode::PermissionDenied,
                "插件未声明该扩展实现",
            ));
        }
        let params = ExtensionInvokeParams {
            extension,
            implementation_id: implementation_id.to_owned(),
            operation: operation.to_owned(),
            input,
        };
        let value = self
            .request(method::EXTENSION_INVOKE, params, timeout)
            .await?;
        let result: ExtensionInvokeResult = decode(value)?;
        Ok(result.output)
    }

    async fn lifecycle(&self, action: PluginLifecycleAction) -> Result<(), RpcError> {
        let value = self
            .request(
                method::PLUGIN_LIFECYCLE,
                PluginLifecycleParams { action },
                Duration::from_secs(10),
            )
            .await?;
        let _: EmptyResult = decode(value)?;
        Ok(())
    }

    async fn request<P: serde::Serialize>(
        &self,
        method_name: &str,
        params: P,
        timeout: Duration,
    ) -> Result<Value, RpcError> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (sender, receiver) = oneshot::channel();
        self.pending.lock().await.insert(id, sender);
        let request = Message::Request(Request::new(
            method_name,
            serde_json::to_value(params).map_err(|error| internal(error.to_string()))?,
            RequestId::Number(id),
        ));
        if let Err(error) = self.connection.send(request).await {
            self.pending.lock().await.remove(&id);
            return Err(RpcError::business(ErrorCode::ToolCrashed, error));
        }
        match tokio::time::timeout(timeout, receiver).await {
            Ok(Ok(result)) => result,
            Ok(Err(_)) => Err(RpcError::business(
                ErrorCode::ToolCrashed,
                "plugin connection closed",
            )),
            Err(_) => {
                self.pending.lock().await.remove(&id);
                Err(RpcError::business(
                    ErrorCode::Timeout,
                    "plugin extension call timed out",
                ))
            }
        }
    }
}

fn decode<T: DeserializeOwned>(value: Value) -> Result<T, RpcError> {
    serde_json::from_value(value)
        .map_err(|error| RpcError::business(ErrorCode::InvalidParams, error.to_string()))
}

fn internal(message: String) -> RpcError {
    RpcError::business(ErrorCode::InternalError, message)
}

async fn send_reply(
    connection: &dyn RpcConnection,
    id: Option<RequestId>,
    result: Result<Value, RpcError>,
) -> Result<(), String> {
    let Some(id) = id else { return Ok(()) };
    let message = match result {
        Ok(result) => Message::Response(Response {
            jsonrpc: "2.0".into(),
            result,
            id,
        }),
        Err(error) => Message::Error(ErrorResponse {
            jsonrpc: "2.0".into(),
            error,
            id: Some(id),
        }),
    };
    connection.send(message).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::mpsc;

    struct MemoryConnection {
        incoming: Mutex<mpsc::UnboundedReceiver<Message>>,
        outgoing: mpsc::UnboundedSender<Message>,
    }
    #[async_trait::async_trait]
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

    fn pair() -> (Arc<dyn RpcConnection>, Arc<dyn RpcConnection>) {
        let (left_sender, left_receiver) = mpsc::unbounded_channel();
        let (right_sender, right_receiver) = mpsc::unbounded_channel();
        let left = Arc::new(MemoryConnection {
            incoming: Mutex::new(right_receiver),
            outgoing: left_sender,
        });
        let right = Arc::new(MemoryConnection {
            incoming: Mutex::new(left_receiver),
            outgoing: right_sender,
        });
        (left, right)
    }

    fn plugin_manifest() -> hub_protocol::PluginManifest {
        hub_protocol::PluginManifest {
            plugin: hub_protocol::PluginInfo {
                id: "com.example.plugin".into(),
                name: "Plugin".into(),
                version: "1.0.0".into(),
                description: String::new(),
                dependencies: Vec::new(),
            },
            implements: vec![hub_protocol::PluginImplementation {
                extension: hub_protocol::ExtensionPoint::Source,
                id: "source-local".into(),
                priority: 4,
            }],
            runtime: hub_protocol::PluginRuntimeKind::Python,
            entry: "main.py".into(),
            ui: vec![],
            requires: Vec::new(),
            settings: Vec::new(),
        }
    }

    #[tokio::test]
    async fn plugin_handshake_matches_manifest_and_routes_declared_extension_calls() {
        let manifest = plugin_manifest();
        let (hub, plugin) = pair();
        let plugin_task = tokio::spawn(async move {
            plugin.send(Message::Request(Request::new(method::PLUGIN_HELLO, serde_json::json!({"token":"secret","plugin_id":"com.example.plugin","version":"1.0.0","protocol":{"major":1,"minor":1}}), RequestId::Number(1)))).await.unwrap();
            assert!(matches!(
                plugin.receive().await.unwrap(),
                Some(Message::Response(_))
            ));
            plugin.send(Message::Request(Request::new(method::PLUGIN_DESCRIBE, serde_json::json!({"implementations":[{"extension":"source","id":"source-local","priority":4}]}), RequestId::Number(2)))).await.unwrap();
            assert!(matches!(
                plugin.receive().await.unwrap(),
                Some(Message::Response(_))
            ));
            while let Some(Message::Request(request)) = plugin.receive().await.unwrap() {
                let result = if request.method == method::EXTENSION_INVOKE {
                    serde_json::json!({"output":{"alive":true}})
                } else {
                    serde_json::json!({})
                };
                plugin
                    .send(Message::Response(Response {
                        jsonrpc: "2.0".into(),
                        result,
                        id: request.id.unwrap(),
                    }))
                    .await
                    .unwrap();
            }
        });
        let session = accept_external_plugin(hub, &manifest, "secret")
            .await
            .unwrap();
        assert_eq!(session.protocol, ProtocolVersion::new(1, 0));
        session.start().await.unwrap();
        let output = session
            .invoke(
                hub_protocol::ExtensionPoint::Source,
                "source-local",
                "list",
                serde_json::json!({}),
                Duration::from_secs(1),
            )
            .await
            .unwrap();
        assert_eq!(output, serde_json::json!({"alive":true}));
        assert_eq!(
            session
                .invoke(
                    hub_protocol::ExtensionPoint::Source,
                    "source-other",
                    "list",
                    Value::Null,
                    Duration::from_secs(1)
                )
                .await
                .unwrap_err()
                .code,
            ErrorCode::PermissionDenied as i32
        );
        session.stop().await.unwrap();
        drop(session);
        plugin_task.abort();
    }

    #[tokio::test]
    async fn plugin_handshake_rejects_wrong_token() {
        let manifest = plugin_manifest();
        let (hub, plugin) = pair();
        let plugin_task = tokio::spawn(async move {
            plugin
                .send(Message::Request(Request::new(
                    method::PLUGIN_HELLO,
                    serde_json::json!({
                        "token":"wrong-token",
                        "plugin_id":"com.example.plugin",
                        "version":"1.0.0",
                        "protocol":{"major":1,"minor":0}
                    }),
                    RequestId::Number(1),
                )))
                .await
                .unwrap();
        });
        let Err(error) = accept_external_plugin(hub, &manifest, "expected-token").await else {
            panic!("错误 token 应被拒绝");
        };
        assert!(error.contains("token"));
        plugin_task.await.unwrap();
    }

    #[tokio::test]
    async fn plugin_handshake_rejects_implementation_declaration_mismatch() {
        let manifest = plugin_manifest();
        let (hub, plugin) = pair();
        let plugin_task = tokio::spawn(async move {
            plugin
                .send(Message::Request(Request::new(
                    method::PLUGIN_HELLO,
                    serde_json::json!({
                        "token":"expected-token",
                        "plugin_id":"com.example.plugin",
                        "version":"1.0.0",
                        "protocol":{"major":1,"minor":0}
                    }),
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
                    serde_json::json!({
                        "implementations":[{"extension":"source","id":"unlisted","priority":4}]
                    }),
                    RequestId::Number(2),
                )))
                .await
                .unwrap();
            assert!(matches!(
                plugin.receive().await.unwrap(),
                Some(Message::Error(_))
            ));
        });
        let Err(error) = accept_external_plugin(hub, &manifest, "expected-token").await else {
            panic!("错误实现声明应被拒绝");
        };
        assert!(error.contains("exactly match"));
        plugin_task.await.unwrap();
    }
}
