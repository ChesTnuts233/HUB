//! 已鉴权工具的 JSON-RPC 会话装配。
use crate::{CapabilitySpec, HubCore, RpcConnection, ToolEndpoint};
use async_trait::async_trait;
use hub_protocol::{
    CancelParams, CatalogDescribeParams, CatalogDescribeResult, CatalogEntry, CatalogListParams,
    CatalogListResult, DataGetParams, DataQueryParams, DataQueryResult, DataSetParams, EmptyResult,
    ErrorCode, ErrorResponse, EventPublishParams, EventSubscribeParams, InvokeParams, InvokeResult,
    LogParams, Message, ProgressParams, RegisterParams, Request, RequestId, Response, RpcError,
    ToolCancelParams, ToolInvokeParams, ToolManifest, method,
};
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicI64, Ordering},
    },
    time::Duration,
};
use tokio::sync::{Mutex, mpsc, oneshot};
use tokio_util::sync::CancellationToken;

/// 从清单和 Schema 构造内核会话数据。
#[derive(Clone)]
pub struct PeerDefinition {
    pub tool_id: String,
    pub capabilities: Vec<CapabilitySpec>,
    pub requires: HashSet<String>,
    pub publishes: HashSet<String>,
    pub subscribes: Vec<String>,
    pub max_concurrency: usize,
    local_names: HashSet<String>,
    pre_registered: bool,
    ui_restricted: bool,
}
impl PeerDefinition {
    /// 创建只调用其他工具的内建调用方会话。
    #[must_use]
    pub fn caller(tool_id: impl Into<String>, requires: HashSet<String>) -> Self {
        let tool_id = tool_id.into();
        Self {
            tool_id: tool_id.clone(),
            capabilities: Vec::new(),
            requires,
            publishes: HashSet::new(),
            subscribes: if tool_id == "com.hub.cli" {
                vec!["*".into()]
            } else {
                Vec::new()
            },
            max_concurrency: 1,
            local_names: HashSet::new(),
            pre_registered: true,
            ui_restricted: false,
        }
    }
    /// 宿主专用：为一个已鉴权 frame 建立独立调用方，不注册能力或复用 owner provider。
    /// `requires` 必须由可信安装清单、当前版本与策略交集计算，不能接收 iframe 自报值。
    /// 此定义本身不签发凭据；发行、版本撤权和 frame 绑定由宿主管理。
    #[must_use]
    pub fn restricted_ui_caller(owner: &str, requires: HashSet<String>) -> Self {
        let mut caller = Self::caller(format!("ui:{owner}:{}", uuid::Uuid::new_v4()), requires);
        caller.ui_restricted = true;
        caller
    }
    /// 读取并校验工具清单及其能力 Schema。
    ///
    /// # Errors
    /// 清单、Schema 不存在、无效或越出包目录时返回错误。
    pub fn load(manifest_path: impl AsRef<Path>) -> Result<Self, String> {
        let path = manifest_path.as_ref();
        let manifest = hub_protocol::load_tool_manifest(path).map_err(|error| error.to_string())?;
        Self::from_manifest(manifest, path.parent().unwrap_or_else(|| Path::new(".")))
    }

    /// 从已解析清单读取 Schema 并建立调用定义。
    ///
    /// # Errors
    /// Schema 无法读取、解析或编译时返回错误。
    pub fn from_manifest(manifest: ToolManifest, root: impl AsRef<Path>) -> Result<Self, String> {
        let root = root.as_ref();
        let mut capabilities = Vec::new();
        let mut local_names = HashSet::new();
        for capability in &manifest.provides {
            local_names.insert(capability.name.clone());
            let name = format!("{}.{}", manifest.tool.id, capability.name);
            capabilities.push(CapabilitySpec {
                name,
                description: capability.description.clone(),
                input_schema: read_schema(root, &capability.input)?,
                output_schema: read_schema(root, &capability.output)?,
                streaming: capability.streaming,
                timeout: Duration::from_millis(capability.timeout_ms.unwrap_or(300_000)),
            });
        }
        Ok(Self {
            tool_id: manifest.tool.id,
            capabilities,
            requires: manifest
                .requires
                .into_iter()
                .map(|item| item.capability)
                .collect(),
            publishes: manifest.events.publishes.into_iter().collect(),
            subscribes: manifest.events.subscribes,
            max_concurrency: manifest.runtime.max_concurrency.unwrap_or(32),
            local_names,
            pre_registered: false,
            ui_restricted: false,
        })
    }
}

fn read_schema(root: &Path, relative: &str) -> Result<Value, String> {
    let root = fs::canonicalize(root).map_err(|error| error.to_string())?;
    let path = fs::canonicalize(root.join(relative)).map_err(|error| error.to_string())?;
    if !path.starts_with(&root) {
        return Err(format!("Schema escaped tool package: {}", path.display()));
    }
    let value: Value = serde_json::from_slice(&fs::read(path).map_err(|error| error.to_string())?)
        .map_err(|error| error.to_string())?;
    jsonschema::JSONSchema::compile(&value).map_err(|error| error.to_string())?;
    Ok(value)
}

struct PendingCall {
    response: oneshot::Sender<Result<Value, RpcError>>,
    progress: crate::FeedbackSender<ProgressParams>,
    logs: Option<crate::FeedbackSender<LogParams>>,
}
struct RemoteEndpoint {
    connection: Arc<dyn RpcConnection>,
    next_id: AtomicI64,
    pending: Arc<std::sync::Mutex<HashMap<i64, PendingCall>>>,
}
struct PendingGuard {
    pending: Arc<std::sync::Mutex<HashMap<i64, PendingCall>>>,
    id: i64,
}
impl Drop for PendingGuard {
    fn drop(&mut self) {
        self.pending.lock().expect("pending calls").remove(&self.id);
    }
}
impl RemoteEndpoint {
    fn new(connection: Arc<dyn RpcConnection>) -> Self {
        Self {
            connection,
            next_id: AtomicI64::new(1),
            pending: Arc::new(std::sync::Mutex::new(HashMap::new())),
        }
    }
    fn response(&self, message: Message) {
        let (id, result) = match message {
            Message::Response(response) => (response.id, Ok(response.result)),
            Message::Error(error) => match error.id {
                Some(id) => (id, Err(error.error)),
                None => return,
            },
            Message::Request(_) => return,
        };
        let RequestId::Number(id) = id else {
            return;
        };
        if let Some(call) = self.pending.lock().unwrap().remove(&id) {
            let _ = call.response.send(result);
        }
    }
    fn progress(&self, value: Value) {
        let Ok(progress) = serde_json::from_value::<ProgressParams>(value) else {
            return;
        };
        let Ok(id) = progress.invocation_id.parse::<i64>() else {
            return;
        };
        if let Some(call) = self.pending.lock().unwrap().get(&id) {
            let _ = call.progress.send(progress);
        }
    }
    fn log(&self, log: LogParams) -> bool {
        let Ok(id) = log.invocation_id.parse::<i64>() else {
            return false;
        };
        // 仅在本提供方连接中按真实调用ID路由，不能从全局日志广播到调用方。
        if let Some(call) = self.pending.lock().unwrap().get(&id) {
            if let Some(logs) = &call.logs {
                return logs.send(log).is_ok();
            }
        }
        false
    }
    fn disconnect(&self) {
        for (_, call) in self.pending.lock().expect("pending calls").drain() {
            let _ = call.response.send(Err(RpcError::business(
                ErrorCode::ToolCrashed,
                "provider connection closed",
            )));
        }
    }
}
#[async_trait]
impl ToolEndpoint for RemoteEndpoint {
    async fn invoke(
        &self,
        capability: &str,
        input: Value,
        progress: crate::FeedbackSender<ProgressParams>,
        cancellation: CancellationToken,
    ) -> Result<Value, RpcError> {
        self.invoke_with_logs(capability, input, progress, None, cancellation)
            .await
    }
    async fn invoke_with_logs(
        &self,
        capability: &str,
        input: Value,
        progress: crate::FeedbackSender<ProgressParams>,
        logs: Option<crate::FeedbackSender<LogParams>>,
        cancellation: CancellationToken,
    ) -> Result<Value, RpcError> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let invocation_id = id.to_string();
        let (tx, rx) = oneshot::channel();
        self.pending.lock().unwrap().insert(
            id,
            PendingCall {
                response: tx,
                progress,
                logs,
            },
        );
        let _pending = PendingGuard {
            pending: self.pending.clone(),
            id,
        };
        let params = ToolInvokeParams {
            invocation_id: invocation_id.clone(),
            capability: capability.to_owned(),
            input,
        };
        let message = Message::Request(Request::new(
            method::TOOL_INVOKE,
            serde_json::to_value(params).map_err(|error| internal(error.to_string()))?,
            RequestId::Number(id),
        ));
        if let Err(error) = self.connection.send(message).await {
            self.pending.lock().unwrap().remove(&id);
            return Err(RpcError::business(ErrorCode::ToolCrashed, error));
        }
        tokio::select! {
            result = rx => {
                let value = result.map_err(|_| RpcError::business(ErrorCode::ToolCrashed, "tool response channel closed"))??;
                Ok(serde_json::from_value::<InvokeResult>(value.clone()).map_or(value.clone(), |result| result.output))
            }
            () = cancellation.cancelled() => {
                self.pending.lock().unwrap().remove(&id);
                let params = ToolCancelParams { invocation_id };
                let message = Message::Request(Request::notification(method::TOOL_CANCEL, serde_json::to_value(params).unwrap_or(Value::Null)));
                let _ = self.connection.send(message).await;
                Err(RpcError::business(ErrorCode::Cancelled, "tool invocation cancelled"))
            }
        }
    }
}

fn internal(message: String) -> RpcError {
    RpcError::business(ErrorCode::InternalError, message)
}
fn decode<T: DeserializeOwned>(value: Value) -> Result<T, RpcError> {
    serde_json::from_value(value)
        .map_err(|error| RpcError::business(ErrorCode::InvalidParams, error.to_string()))
}
async fn reply(
    connection: &dyn RpcConnection,
    id: Option<RequestId>,
    result: Result<Value, RpcError>,
) -> Result<(), String> {
    let Some(id) = id else {
        return Ok(());
    };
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

/// 将已鉴权的连接接入调用路由和事件总线。
///
/// 必须先收到匹配清单的 hub.register 请求。
///
/// # Errors
/// 传输失败、注册非法或连接关闭时返回说明。
pub async fn serve_peer(
    core: Arc<HubCore>,
    connection: Arc<dyn RpcConnection>,
    session_id: String,
    definition: PeerDefinition,
    daemon_shutdown: Option<CancellationToken>,
) -> Result<(), String> {
    serve_peer_with_management(
        core,
        connection,
        session_id,
        definition,
        daemon_shutdown,
        None,
    )
    .await
}

/// 由上层接收并执行管理请求，内核不依赖具体插件。
pub struct ManagementCommand {
    /// 来自已认证连接，不能从请求参数指定，用于绑定子UI会话归属。
    pub session_id: String,
    /// 已校验的管理方法。
    pub method: String,
    /// 已按协议类型校验的参数。
    pub params: Value,
    /// 请求结果通道。
    pub reply: oneshot::Sender<Result<Value, RpcError>>,
}

/// 上层仅为持引导令牌的管理会话传入管理通道；普通会话必须传 None。
/// # Errors
/// 连接失败或响应发送失败时返回错误。
#[allow(clippy::too_many_lines)]
pub async fn serve_peer_with_management(
    core: Arc<HubCore>,
    connection: Arc<dyn RpcConnection>,
    session_id: String,
    definition: PeerDefinition,
    daemon_shutdown: Option<tokio_util::sync::CancellationToken>,
    management: Option<mpsc::Sender<ManagementCommand>>,
) -> Result<(), String> {
    let connection: Arc<dyn RpcConnection> = if definition.ui_restricted {
        Arc::new(crate::ui_caller::UiConnection(connection))
    } else {
        connection
    };
    let connection: Arc<dyn RpcConnection> = Arc::new(crate::BoundedConnection::new(connection));
    let endpoint = Arc::new(RemoteEndpoint::new(connection.clone()));
    let active_calls = Arc::new(Mutex::new(HashMap::<String, CancellationToken>::new()));
    let shutdown = CancellationToken::new();
    let daemon_stop = daemon_shutdown.clone().unwrap_or_default();
    let mut call_tasks = tokio::task::JoinSet::new();
    let mut event_tasks = tokio::task::JoinSet::new();
    let mut connection_error = None;
    let mut registered = definition.pre_registered;
    let mut ui_guard = definition
        .ui_restricted
        .then(crate::ui_caller::UiRequestGuard::new);
    let tool_id = definition.tool_id.clone();
    if registered {
        core.connect_tool(
            session_id.clone(),
            definition.tool_id.clone(),
            Vec::new(),
            definition.requires.clone(),
            HashSet::new(),
            definition.subscribes.clone(),
            definition.max_concurrency,
            endpoint.clone(),
        )
        .await
        .map_err(|error| error.message)?;
    }
    let session_result: Result<(), String> = async {
    loop {
        let result = tokio::select! {
            () = daemon_stop.cancelled() => break,
            finished = event_tasks.join_next(), if !event_tasks.is_empty() => {
                if let Some(Err(error)) = finished {
                    connection_error = Some(format!("event task failed: {error}"));
                    break;
                }
                continue;
            }
            finished = call_tasks.join_next(), if !call_tasks.is_empty() => {
                if let Some(Err(error)) = finished {
                    connection_error = Some(format!("call task failed: {error}"));
                    break;
                }
                continue;
            }
            result = connection.receive() => result,
        };
        let mut message = match result {
            Ok(Some(message)) => message,
            Ok(None) => break,
            Err(error) => {
                connection_error = Some(error);
                break;
            }
        };
        if let Some(guard) = &mut ui_guard {
            let Message::Request(request) = &mut message else {
                connection_error = Some("UI caller cannot send provider responses".into());
                break;
            };
            if let Err(error) = guard.validate(request) {
                let exhausted = error.code == ErrorCode::ToolUnavailable as i32;
                reply(connection.as_ref(), request.id.clone(), Err(error)).await?;
                if exhausted { break; }
                continue;
            }
        }
        match message {
            Message::Response(_) | Message::Error(_) => endpoint.response(message),
            Message::Request(request) if request.method == method::PROGRESS => {
                endpoint
                    .progress(request.params.unwrap_or(Value::Null));
            }
            Message::Request(request) if request.method == method::LOG => {
                if let Ok(log) = serde_json::from_value::<hub_protocol::LogParams>(
                    request.params.unwrap_or(Value::Null),
                ) {
                    if endpoint.log(log.clone()) {
                        core.record_log(session_id.clone(), log.level, log.message);
                    }
                }
            }
            Message::Request(request) if request.method.starts_with("hub.admin.") && management.is_none() => {
                reply(connection.as_ref(), request.id, Err(RpcError::business(
                    ErrorCode::PermissionDenied, "management requires the bootstrap-token management session",
                ))).await?;
            }
            Message::Request(request) if request.method == method::REGISTER => {
                let id = request.id.clone();
                let result = if registered {
                    Err(RpcError::business(
                        ErrorCode::InvalidRequest,
                        "tool already registered",
                    ))
                } else {
                    decode::<RegisterParams>(request.params.unwrap_or(Value::Null)).and_then(
                        |registration| {
                            let actual: HashSet<_> = registration
                                .provides
                                .iter()
                                .map(|item| item.name.as_str())
                                .collect();
                            let expected: HashSet<_> =
                                definition.local_names.iter().map(String::as_str).collect();
                            if actual == expected {
                                Ok(())
                            } else {
                                Err(RpcError::business(
                                    ErrorCode::InvalidParams,
                                    "registered capabilities do not match hub.tool.toml",
                                ))
                            }
                        },
                    )
                };
                if let Err(error) = result {
                    reply(connection.as_ref(), id, Err(error)).await?;
                    continue;
                }
                core.connect_tool(
                    session_id.clone(),
                    definition.tool_id.clone(),
                    definition.capabilities.clone(),
                    definition.requires.clone(),
                    definition.publishes.clone(),
                    definition.subscribes.clone(),
                    definition.max_concurrency,
                    endpoint.clone(),
                )
                .await
                .map_err(|error| error.message)?;
                registered = true;
                reply(
                    connection.as_ref(),
                    id,
                    Ok(serde_json::to_value(EmptyResult {}).map_err(|error| error.to_string())?),
                )
                .await?;
            }
            Message::Request(request) if !registered => {
                reply(
                    connection.as_ref(),
                    request.id,
                    Err(RpcError::business(
                        ErrorCode::InvalidRequest,
                        "hub.register is required before other methods",
                    )),
                )
                .await?;
            }
            Message::Request(request) if request.method == method::INVOKE => {
                let Some(id) = request.id else {
                    continue;
                };
                let call_limit = if definition.ui_restricted { crate::ui_caller::UI_CALL_LIMIT } else { 32 };
                if call_tasks.len() >= call_limit {
                    reply(connection.as_ref(), Some(id), Err(RpcError::business(
                        ErrorCode::ToolUnavailable, format!("connection active call limit exceeded ({call_limit})"),
                    ))).await?;
                    continue;
                }
                let params = decode::<InvokeParams>(request.params.unwrap_or(Value::Null));
                let call_shutdown = shutdown.child_token();
                // 接受请求时先登记，避免紧随其后的 cancel 早于异步调用任务运行。
                let invocation = match &id {
                    RequestId::Number(value) => value.to_string(),
                    RequestId::String(value) => value.clone(),
                };
                if params.is_ok() {
                    active_calls.lock().await.insert(invocation.clone(), call_shutdown.clone());
                }
                let (session, core, connection, active_calls) = (
                    session_id.clone(),
                    core.clone(),
                    connection.clone(),
                    active_calls.clone(),
                );
                call_tasks.spawn(async move {
                    let params = match params {
                        Ok(params) => params,
                        Err(error) => {
                            let _ = reply(connection.as_ref(), Some(id), Err(error)).await;
                            return;
                        }
                    };
                    let cancellation = call_shutdown;
                    let budget = crate::feedback::FeedbackBudget::new();
                    let (progress_sender, mut progress_receiver) = crate::feedback::channel(budget.clone());
                    let (log_sender, mut log_receiver) = crate::feedback::channel(budget);
                    let invoke =
                        core.invoke_with_feedback(&session, params, cancellation.clone(), progress_sender, log_sender);
                    // join持续独立poll调用future。发送Pending不能阻止其中的deadline/cancel。
                    let forward = async {
                      let mut progress_open = true;
                      let mut logs_open = true;
                      while progress_open || logs_open {
                        tokio::select! {
                            progress = progress_receiver.recv(), if progress_open => if let Some(mut item) = progress {
                                item.value.invocation_id.clone_from(&invocation);
                                let message = Message::Request(Request::notification(method::PROGRESS, serde_json::to_value(&item.value).unwrap_or(Value::Null)));
                                connection.send(message).await?;
                                drop(item);
                            } else { progress_open = false; },
                            log = log_receiver.recv(), if logs_open => if let Some(mut item) = log {
                                item.value.invocation_id.clone_from(&invocation);
                                let message = Message::Request(Request::notification(method::LOG, serde_json::to_value(&item.value).unwrap_or(Value::Null)));
                                connection.send(message).await?;
                                drop(item);
                            } else { logs_open = false; },
                        }
                      }
                      Ok::<(), String>(())
                    };
                    let forward = async {
                        let result = forward.await;
                        if result.is_err() { cancellation.cancel(); }
                        result
                    };
                    let (output, delivered) = tokio::join!(invoke, forward);
                    if let Err(error) = delivered {
                        core.record_log(session.clone(), "error", format!("invocation feedback delivery failed: {error}"));
                    }
                    let result = output.map(|output| {
                        serde_json::to_value(InvokeResult { output }).unwrap_or(Value::Null)
                    });
                    active_calls.lock().await.remove(&invocation);
                    let _ = reply(connection.as_ref(), Some(id), result).await;
                });
            }
            Message::Request(request) if request.method == method::CANCEL => {
                let mut found = false;
                if let Ok(params) = decode::<CancelParams>(request.params.unwrap_or(Value::Null)) {
                    if let Some(token) = active_calls.lock().await.get(&params.invocation_id) {
                        token.cancel();
                        found = true;
                    }
                }
                if definition.ui_restricted && !found {
                    reply(connection.as_ref(), request.id, Err(crate::ui_caller::denied())).await?;
                    continue;
                }
                reply(
                    connection.as_ref(),
                    request.id,
                    Ok(serde_json::to_value(EmptyResult {}).map_err(|error| error.to_string())?),
                )
                .await?;
            }
            Message::Request(request) if request.method.starts_with("hub.admin.") => {
                let Some(sender) = &management else {
                    reply(connection.as_ref(), request.id, Err(RpcError::business(
                        ErrorCode::PermissionDenied, "management requires the bootstrap-token management session",
                    ))).await?;
                    continue;
                };
                // 管理通知不产生任何副作用。
                let Some(id) = request.id else { continue; };
                let params = request.params.unwrap_or(serde_json::json!({}));
                let validation = match request.method.as_str() {
                    method::ADMIN_STOP | method::ADMIN_STATUS => decode::<hub_protocol::AdminEmptyParams>(params.clone()).map(|_| ()),
                    method::ADMIN_PLUGIN_SET => decode::<hub_protocol::AdminPluginSetParams>(params.clone()).map(|_| ()),
                    method::ADMIN_PLUGIN_SETTINGS_GET => decode::<hub_protocol::AdminPluginSettingsGetParams>(params.clone()).map(|_| ()),
                    method::ADMIN_PLUGIN_SETTINGS_SET => decode::<hub_protocol::AdminPluginSettingsSetParams>(params.clone()).map(|_| ()),
                    method::ADMIN_TOOL_START => decode::<hub_protocol::AdminToolStartParams>(params.clone()).map(|_| ()),
                    method::ADMIN_UI_MOUNT => decode::<hub_protocol::AdminUiMountParams>(params.clone()).map(|_| ()),
                    method::ADMIN_UI_UNMOUNT => decode::<hub_protocol::AdminUiUnmountParams>(params.clone()).map(|_| ()),
                    _ => Err(RpcError::business(ErrorCode::MethodNotFound, "unknown management method")),
                };
                if let Err(error) = validation {
                    reply(connection.as_ref(), Some(id), Err(error)).await?;
                    continue;
                }
                if request.method == method::ADMIN_TOOL_START {
                    // 本连接等待，主accept loop保持运行，才能接收刚启动工具的hello/register。
                    let params: hub_protocol::AdminToolStartParams = decode(params).map_err(|error| error.message)?;
                    let result = core.start_tool(&params.id).await.map(|()| serde_json::json!({"id":params.id,"state":"running"}));
                    reply(connection.as_ref(), Some(id), result).await?;
                    continue;
                }
                if request.method == method::ADMIN_STOP {
                    reply(connection.as_ref(), Some(id), Ok(serde_json::json!({}))).await?;
                    if let Some(shutdown) = &daemon_shutdown { shutdown.cancel(); }
                    break;
                }
                let (reply_sender, receiver) = oneshot::channel();
                let result = if sender.send(ManagementCommand { session_id: session_id.clone(), method: request.method, params, reply: reply_sender }).await.is_err() {
                    Err(RpcError::business(ErrorCode::ToolUnavailable, "management service closed"))
                } else {
                    match tokio::time::timeout(Duration::from_secs(20), receiver).await {
                        Ok(Ok(result)) => result,
                        _ => Err(RpcError::business(ErrorCode::Timeout, "management operation timed out")),
                    }
                };
                reply(connection.as_ref(), Some(id), result).await?;
            }
            Message::Request(request) if request.method == method::EVENT_PUBLISH => {
                let result =
                    match decode::<EventPublishParams>(request.params.unwrap_or(Value::Null)) {
                        Ok(params) => core
                            .publish_event(&session_id, &params.topic, params.data)
                            .await
                            .map(|()| serde_json::to_value(EmptyResult {}).unwrap_or(Value::Null)),
                        Err(error) => Err(error),
                    };
                reply(connection.as_ref(), request.id, result).await?;
            }
            Message::Request(request) if request.method == method::EVENT_SUBSCRIBE => {
                match decode::<EventSubscribeParams>(request.params.unwrap_or(Value::Null)) {
                    Ok(params) => match core.subscribe_events(&session_id, &params.topic).await {
                        Ok(mut subscription) => {
                            let event_connection = connection.clone();
                            let stop = shutdown.clone();
                            event_tasks.spawn(async move {
                                loop {
                                    let event = tokio::select! { () = stop.cancelled() => break, result = subscription.recv() => match result { Ok(event) => event, Err(_) => break } };
                                    let msg = Message::Request(Request::notification(
                                        method::EVENT,
                                        serde_json::to_value(event).unwrap_or(Value::Null),
                                    ));
                                    if event_connection.send(msg).await.is_err() {
                                        break;
                                    }
                                }
                            });
                            reply(
                                connection.as_ref(),
                                request.id,
                                Ok(serde_json::to_value(EmptyResult {})
                                    .map_err(|error| error.to_string())?),
                            )
                            .await?;
                        }
                        Err(error) => reply(connection.as_ref(), request.id, Err(error)).await?,
                    },
                    Err(error) => reply(connection.as_ref(), request.id, Err(error)).await?,
                }
            }
            Message::Request(request) if request.method == method::CATALOG_LIST => {
                let result =
                    match decode::<CatalogListParams>(request.params.unwrap_or(Value::Null)) {
                        Ok(_) => {
                            let items = core
                                .catalog_list()
                                .await
                                .into_iter()
                                .filter(|(id, _, _)| !definition.ui_restricted || definition.requires.contains(id))
                                .map(|(id, name, description)| CatalogEntry {
                                    id,
                                    name,
                                    description,
                                })
                                .collect();
                            Ok(serde_json::to_value(CatalogListResult { items })
                                .unwrap_or(Value::Null))
                        }
                        Err(error) => Err(error),
                    };
                reply(connection.as_ref(), request.id, result).await?;
            }
            Message::Request(request) if request.method == method::DATA_GET => {
                let result = match decode::<DataGetParams>(request.params.unwrap_or(Value::Null)) {
                    Ok(params) => core
                        .data_get(&tool_id, &params.key)
                        .await
                        .map(|value| value.unwrap_or(Value::Null)),
                    Err(error) => Err(error),
                };
                reply(connection.as_ref(), request.id, result).await?;
            }
            Message::Request(request) if request.method == method::DATA_SET => {
                let result = match decode::<DataSetParams>(request.params.unwrap_or(Value::Null)) {
                    Ok(params) => core
                        .data_set(&tool_id, &params.key, params.value)
                        .await
                        .map(|()| serde_json::to_value(EmptyResult {}).unwrap_or(Value::Null)),
                    Err(error) => Err(error),
                };
                reply(connection.as_ref(), request.id, result).await?;
            }
            Message::Request(request) if request.method == method::DATA_QUERY => {
                let result = match decode::<DataQueryParams>(request.params.unwrap_or(Value::Null))
                {
                    Ok(params) => core.data_query(&tool_id, params.query).await.map(|items| {
                        serde_json::to_value(DataQueryResult { items }).unwrap_or(Value::Null)
                    }),
                    Err(error) => Err(error),
                };
                reply(connection.as_ref(), request.id, result).await?;
            }
            Message::Request(request) if request.method == method::CATALOG_DESCRIBE => {
                let result =
                    match decode::<CatalogDescribeParams>(request.params.unwrap_or(Value::Null)) {
                        Ok(params) if definition.ui_restricted && !definition.requires.contains(&params.capability) => Err(crate::ui_caller::denied()),
                        Ok(params) => core.catalog_describe(&params.capability).await.map(
                            |(description, input_schema, output_schema)| {
                                serde_json::to_value(CatalogDescribeResult {
                                    capability: params.capability,
                                    description,
                                    input_schema,
                                    output_schema,
                                })
                                .unwrap_or(Value::Null)
                            },
                        ),
                        Err(error) => Err(error),
                    };
                reply(connection.as_ref(), request.id, result).await?;
            }
            Message::Request(request) => {
                reply(
                    connection.as_ref(),
                    request.id,
                    Err(RpcError::business(
                        ErrorCode::MethodNotFound,
                        format!("unknown method {}", request.method),
                    )),
                )
                .await?;
            }
        }
    }
    Ok(())
    }.await;
    shutdown.cancel();
    endpoint.disconnect();
    connection.close().await;
    for token in active_calls.lock().await.values() {
        token.cancel();
    }
    let drain_result = tokio::time::timeout(Duration::from_secs(10), async {
        while let Some(result) = event_tasks.join_next().await {
            result.map_err(|error| error.to_string())?;
        }
        while let Some(result) = call_tasks.join_next().await {
            result.map_err(|error| error.to_string())?;
        }
        Ok::<_, String>(())
    })
    .await
    .map_err(|_| "active call shutdown/flush timed out".to_owned());
    if registered {
        core.disconnect_tool(&session_id).await;
    }
    session_result?;
    drain_result??;
    connection_error.map_or(Ok(()), Err)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::mpsc;

    struct MemoryConnection {
        incoming: Mutex<mpsc::Receiver<Message>>,
        outgoing: mpsc::Sender<Message>,
        blocked: Arc<tokio::sync::Notify>,
    }

    #[async_trait]
    impl RpcConnection for MemoryConnection {
        async fn receive(&self) -> Result<Option<Message>, String> {
            Ok(self.incoming.lock().await.recv().await)
        }
        async fn send(&self, message: Message) -> Result<(), String> {
            if self.outgoing.capacity() == 0 {
                self.blocked.notify_one();
            }
            self.outgoing
                .send(message)
                .await
                .map_err(|error| error.to_string())
        }
        async fn close(&self) {}
    }

    fn memory_connection() -> (
        Arc<MemoryConnection>,
        mpsc::Sender<Message>,
        mpsc::Receiver<Message>,
    ) {
        let (to_peer, incoming) = mpsc::channel(4);
        let (outgoing, from_peer) = mpsc::channel(4);
        (
            Arc::new(MemoryConnection {
                incoming: Mutex::new(incoming),
                outgoing,
                blocked: Arc::new(tokio::sync::Notify::new()),
            }),
            to_peer,
            from_peer,
        )
    }

    async fn ui_exchange(
        incoming: &mpsc::Sender<Message>,
        outgoing: &mut mpsc::Receiver<Message>,
        method: &str,
        params: Value,
    ) -> Message {
        incoming
            .send(Message::Request(Request::new(
                method,
                params,
                RequestId::String(uuid::Uuid::new_v4().to_string()),
            )))
            .await
            .unwrap();
        tokio::time::timeout(Duration::from_secs(2), outgoing.recv())
            .await
            .unwrap()
            .unwrap()
    }

    #[tokio::test]
    #[allow(clippy::too_many_lines)]
    async fn restricted_ui_rpc_filters_scope_preserves_schema_feedback_and_audit() {
        let core = Arc::new(HubCore::default());
        let (provider, _provider_in, mut provider_out) = memory_connection();
        let endpoint = Arc::new(RemoteEndpoint::new(provider));
        let capability = "com.example.ui.echo";
        core.connect_tool("provider", "com.example.ui", vec![CapabilitySpec {
            name: capability.into(), description: String::new(),
            input_schema: serde_json::json!({"type":"object","required":["text"],"properties":{"text":{"type":"string"}}}),
            output_schema: serde_json::json!({"type":"object"}), streaming: true, timeout: Duration::from_secs(2),
        }], HashSet::new(), HashSet::new(), Vec::new(), 1, endpoint.clone()).await.unwrap();
        core.add_installed_capabilities(vec![CapabilitySpec {
            name: "com.example.secret.read".into(),
            description: String::new(),
            input_schema: serde_json::json!({}),
            output_schema: serde_json::json!({}),
            streaming: false,
            timeout: Duration::from_secs(1),
        }])
        .await;
        let definition = PeerDefinition::restricted_ui_caller(
            "com.example.ui/panel",
            HashSet::from([capability.into()]),
        );
        let identity = definition.tool_id.clone();
        assert_ne!(identity, "com.example.ui");
        assert!(!definition.subscribes.iter().any(|item| item == "*"));
        let (connection, incoming, mut outgoing) = memory_connection();
        let server = tokio::spawn(serve_peer(
            core.clone(),
            connection,
            "frame".into(),
            definition,
            None,
        ));
        let listed = ui_exchange(
            &incoming,
            &mut outgoing,
            method::CATALOG_LIST,
            serde_json::json!({}),
        )
        .await;
        let Message::Response(listed) = listed else {
            panic!("catalog response")
        };
        assert_eq!(listed.result["items"].as_array().unwrap().len(), 1);
        assert_eq!(listed.result["items"][0]["id"], capability);
        for (method, params) in [
            (
                method::CATALOG_DESCRIBE,
                serde_json::json!({"capability":"com.example.secret.read"}),
            ),
            (method::DATA_GET, serde_json::json!({"key":"token"})),
            (method::ADMIN_STOP, serde_json::json!({})),
            (method::REGISTER, serde_json::json!({"provides":[]})),
            (
                method::INVOKE,
                serde_json::json!({"capability":"com.example.secret.read","input":{}}),
            ),
        ] {
            let Message::Error(error) = ui_exchange(&incoming, &mut outgoing, method, params).await
            else {
                panic!("permission error")
            };
            assert_eq!(error.error.code, ErrorCode::PermissionDenied as i32);
        }
        let Message::Error(invalid) = ui_exchange(
            &incoming,
            &mut outgoing,
            method::INVOKE,
            serde_json::json!({"capability":capability,"input":{}}),
        )
        .await
        else {
            panic!("schema error")
        };
        assert_eq!(invalid.error.code, ErrorCode::SchemaValidationFailed as i32);
        assert!(
            provider_out.try_recv().is_err(),
            "非法输入不能抵达 provider"
        );
        let call_id = uuid::Uuid::new_v4().to_string();
        let mut audit = core.subscribe();
        incoming
            .send(Message::Request(Request::new(
                method::INVOKE,
                serde_json::json!({"capability":capability,"input":{"text":"ok"}}),
                RequestId::String(call_id.clone()),
            )))
            .await
            .unwrap();
        let Message::Request(call) =
            tokio::time::timeout(Duration::from_secs(2), provider_out.recv())
                .await
                .unwrap()
                .unwrap()
        else {
            panic!("provider invoke")
        };
        let provider_id = call.params.as_ref().unwrap()["invocation_id"]
            .as_str()
            .unwrap()
            .to_owned();
        // 通过真实 remote endpoint/有界 relay 发两条源有序进度与逐调用日志。
        endpoint.progress(
            serde_json::json!({"invocation_id":provider_id,"progress":0.25,"message":"started"}),
        );
        endpoint.progress(
            serde_json::json!({"invocation_id":provider_id,"progress":1.0,"message":"finished"}),
        );
        assert!(endpoint.log(LogParams {
            invocation_id: provider_id,
            level: "info".into(),
            message: "only this frame".into()
        }));
        endpoint.response(Message::Response(Response {
            jsonrpc: "2.0".into(),
            id: call.id.unwrap(),
            result: serde_json::json!({"output":{"ok":true}}),
        }));
        let mut progress = Vec::new();
        let mut logs = 0;
        loop {
            match tokio::time::timeout(Duration::from_secs(2), outgoing.recv())
                .await
                .unwrap()
                .unwrap()
            {
                Message::Request(item) => {
                    let params = item.params.unwrap();
                    assert_eq!(params["invocation_id"], call_id);
                    if item.method == method::PROGRESS {
                        progress.push(params["message"].as_str().unwrap().to_owned());
                    } else {
                        assert_eq!(item.method, method::LOG);
                        logs += 1;
                    }
                }
                Message::Response(result) => {
                    assert_eq!(result.id, RequestId::String(call_id));
                    break;
                }
                Message::Error(error) => panic!("unexpected error: {error:?}"),
            }
        }
        assert_eq!(progress, ["started", "finished"]);
        assert_eq!(logs, 1);
        let record = tokio::time::timeout(Duration::from_secs(2), async {
            loop {
                if let crate::CoreEvent::CallCompleted(record) = audit.recv().await.unwrap() {
                    break record;
                }
            }
        })
        .await
        .unwrap();
        assert_eq!(record.caller_tool, identity);
        assert_eq!(record.caller_session, "frame");
        assert_eq!(record.result_code, None);
        assert!(
            core.sessions()
                .await
                .iter()
                .any(|(session, tool)| session == "provider" && tool == "com.example.ui")
        );
        drop(incoming);
        tokio::time::timeout(Duration::from_secs(2), server)
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        assert_eq!(core.sessions().await.len(), 1);
    }

    #[tokio::test]
    #[allow(clippy::too_many_lines)] // 两frame的真实调用、拒绝与断开清退保留在同一时序。
    async fn restricted_ui_disconnect_cancels_own_calls_and_rejects_cross_frame_cancel() {
        let core = Arc::new(HubCore::default());
        let (provider, _provider_in, mut provider_out) = memory_connection();
        let endpoint = Arc::new(RemoteEndpoint::new(provider));
        let capability = "com.example.ui.wait";
        core.connect_tool(
            "provider",
            "com.example.ui",
            vec![CapabilitySpec {
                name: capability.into(),
                description: String::new(),
                input_schema: serde_json::json!({}),
                output_schema: serde_json::json!({}),
                streaming: true,
                timeout: Duration::from_secs(2),
            }],
            HashSet::new(),
            HashSet::new(),
            Vec::new(),
            1,
            endpoint.clone(),
        )
        .await
        .unwrap();
        let (a, a_in, _a_out) = memory_connection();
        let (b, b_in, mut b_out) = memory_connection();
        let a_server = tokio::spawn(serve_peer(
            core.clone(),
            a,
            "frame-a".into(),
            PeerDefinition::restricted_ui_caller(
                "com.example.ui",
                HashSet::from([capability.into()]),
            ),
            None,
        ));
        let b_server = tokio::spawn(serve_peer(
            core.clone(),
            b,
            "frame-b".into(),
            PeerDefinition::restricted_ui_caller(
                "com.example.ui",
                HashSet::from([capability.into()]),
            ),
            None,
        ));
        let invocation = uuid::Uuid::new_v4().to_string();
        a_in.send(Message::Request(Request::new(
            method::INVOKE,
            serde_json::json!({"capability":capability,"input":{},"timeout_ms":10000}),
            RequestId::String(invocation.clone()),
        )))
        .await
        .unwrap();
        let Message::Request(call) =
            tokio::time::timeout(Duration::from_secs(2), provider_out.recv())
                .await
                .unwrap()
                .unwrap()
        else {
            panic!("invoke")
        };
        let Message::Error(error) = ui_exchange(
            &b_in,
            &mut b_out,
            method::CANCEL,
            serde_json::json!({"invocation_id":invocation}),
        )
        .await
        else {
            panic!("cross-frame cancellation must fail")
        };
        assert_eq!(error.error.code, ErrorCode::PermissionDenied as i32);
        assert_eq!(endpoint.pending.lock().unwrap().len(), 1);
        drop(a_in);
        let Message::Request(cancel) =
            tokio::time::timeout(Duration::from_secs(2), provider_out.recv())
                .await
                .unwrap()
                .unwrap()
        else {
            panic!("tool.cancel")
        };
        assert_eq!(cancel.method, method::TOOL_CANCEL);
        assert_eq!(
            cancel.params.unwrap()["invocation_id"],
            call.params.unwrap()["invocation_id"]
        );
        tokio::time::timeout(Duration::from_secs(2), a_server)
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        assert!(endpoint.pending.lock().unwrap().is_empty());
        assert!(
            core.sessions()
                .await
                .iter()
                .any(|(session, _)| session == "frame-b")
        );
        drop(b_in);
        tokio::time::timeout(Duration::from_secs(2), b_server)
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        assert_eq!(core.sessions().await.len(), 1);
    }

    #[tokio::test]
    #[allow(clippy::too_many_lines)] // 在途上限、目标取消与全部permit归还属于同一可观察生命周期。
    async fn restricted_ui_inflight_limit_and_cancel_are_real_session_boundaries() {
        let core = Arc::new(HubCore::default());
        let (provider, _provider_in, mut provider_out) = memory_connection();
        let endpoint = Arc::new(RemoteEndpoint::new(provider));
        let capability = "com.example.ui.wait";
        core.connect_tool(
            "provider",
            "com.example.ui",
            vec![CapabilitySpec {
                name: capability.into(),
                description: String::new(),
                input_schema: serde_json::json!({}),
                output_schema: serde_json::json!({}),
                streaming: false,
                timeout: Duration::from_secs(5),
            }],
            HashSet::new(),
            HashSet::new(),
            Vec::new(),
            1,
            endpoint,
        )
        .await
        .unwrap();
        let (connection, incoming, mut outgoing) = memory_connection();
        let server = tokio::spawn(serve_peer(
            core.clone(),
            connection,
            "frame".into(),
            PeerDefinition::restricted_ui_caller(
                "com.example.ui",
                HashSet::from([capability.into()]),
            ),
            None,
        ));
        let calls: Vec<_> = (0..9).map(|_| uuid::Uuid::new_v4().to_string()).collect();
        for id in &calls {
            incoming
                .send(Message::Request(Request::new(
                    method::INVOKE,
                    serde_json::json!({"capability":capability,"input":{},"timeout_ms":5000}),
                    RequestId::String(id.clone()),
                )))
                .await
                .unwrap();
        }
        let Message::Error(limit) = tokio::time::timeout(Duration::from_secs(2), outgoing.recv())
            .await
            .unwrap()
            .unwrap()
        else {
            panic!("inflight limit")
        };
        assert_eq!(limit.id, Some(RequestId::String(calls[8].clone())));
        assert_eq!(limit.error.code, ErrorCode::ToolUnavailable as i32);
        // 等目标真正进入处理器后，取消第一个调用；其他排队调用仍属于此 frame。
        let Message::Request(first) =
            tokio::time::timeout(Duration::from_secs(2), provider_out.recv())
                .await
                .unwrap()
                .unwrap()
        else {
            panic!("invoke")
        };
        let cancel_id = uuid::Uuid::new_v4().to_string();
        incoming
            .send(Message::Request(Request::new(
                method::CANCEL,
                serde_json::json!({"invocation_id":calls[0]}),
                RequestId::String(cancel_id.clone()),
            )))
            .await
            .unwrap();
        let Message::Response(cancelled) =
            tokio::time::timeout(Duration::from_secs(2), outgoing.recv())
                .await
                .unwrap()
                .unwrap()
        else {
            panic!("cancel ack")
        };
        assert_eq!(cancelled.id, RequestId::String(cancel_id));
        let Message::Request(cancel) =
            tokio::time::timeout(Duration::from_secs(2), provider_out.recv())
                .await
                .unwrap()
                .unwrap()
        else {
            panic!("tool.cancel")
        };
        assert_eq!(cancel.method, method::TOOL_CANCEL);
        assert_eq!(
            cancel.params.unwrap()["invocation_id"],
            first.params.unwrap()["invocation_id"]
        );
        // 收到limit响应即证明接收循环已按顺序接受前8条；断开时全部清退。
        drop(incoming);
        let drain = tokio::spawn(async move { while provider_out.recv().await.is_some() {} });
        let reader = tokio::spawn(async move { while outgoing.recv().await.is_some() {} });
        tokio::time::timeout(Duration::from_secs(3), server)
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        assert_eq!(core.sessions().await.len(), 1);
        assert_eq!(
            core.sessions.read().await["provider"]
                .semaphore
                .available_permits(),
            1
        );
        // 这里没有OS进程；两个本测试读循环在持有者释放后正常结束。
        core.disconnect_tool("provider").await;
        tokio::time::timeout(Duration::from_secs(2), drain)
            .await
            .unwrap()
            .unwrap();
        tokio::time::timeout(Duration::from_secs(2), reader)
            .await
            .unwrap()
            .unwrap();
    }

    #[tokio::test]
    async fn restricted_ui_cancel_received_before_call_task_is_polled_is_not_lost() {
        let core = Arc::new(HubCore::default());
        let (provider, _provider_in, mut provider_out) = memory_connection();
        let endpoint = Arc::new(RemoteEndpoint::new(provider));
        let capability = "com.example.ui.wait";
        core.connect_tool(
            "provider",
            "com.example.ui",
            vec![CapabilitySpec {
                name: capability.into(),
                description: String::new(),
                input_schema: serde_json::json!({}),
                output_schema: serde_json::json!({}),
                streaming: false,
                timeout: Duration::from_secs(5),
            }],
            HashSet::new(),
            HashSet::new(),
            Vec::new(),
            1,
            endpoint.clone(),
        )
        .await
        .unwrap();
        let (connection, incoming, mut outgoing) = memory_connection();
        let invocation = uuid::Uuid::new_v4().to_string();
        let cancel_id = uuid::Uuid::new_v4().to_string();
        // 两条请求在接收循环启动前已入队；生产接收循环不能依赖子任务先被调度。
        incoming
            .send(Message::Request(Request::new(
                method::INVOKE,
                serde_json::json!({"capability":capability,"input":{}}),
                RequestId::String(invocation.clone()),
            )))
            .await
            .unwrap();
        incoming
            .send(Message::Request(Request::new(
                method::CANCEL,
                serde_json::json!({"invocation_id":invocation}),
                RequestId::String(cancel_id.clone()),
            )))
            .await
            .unwrap();
        let server = tokio::spawn(serve_peer(
            core.clone(),
            connection,
            "frame".into(),
            PeerDefinition::restricted_ui_caller(
                "com.example.ui",
                HashSet::from([capability.into()]),
            ),
            None,
        ));
        let mut acknowledged = false;
        let mut cancelled = false;
        for _ in 0..2 {
            match tokio::time::timeout(Duration::from_secs(2), outgoing.recv())
                .await
                .unwrap()
                .unwrap()
            {
                Message::Response(result) => {
                    assert_eq!(result.id, RequestId::String(cancel_id.clone()));
                    acknowledged = true;
                }
                Message::Error(error) => {
                    assert_eq!(error.id, Some(RequestId::String(invocation.clone())));
                    assert_eq!(error.error.code, ErrorCode::Cancelled as i32);
                    cancelled = true;
                }
                other @ Message::Request(_) => panic!("unexpected UI response {other:?}"),
            }
        }
        assert!(acknowledged && cancelled);
        assert!(endpoint.pending.lock().unwrap().is_empty());
        drop(incoming);
        tokio::time::timeout(Duration::from_secs(2), server)
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        core.disconnect_tool("provider").await;
        // 最多一个实际invoke和它的cancel，不用sleep驱动生产竞态。
        while provider_out.try_recv().is_ok() {}
    }

    #[tokio::test]
    #[allow(clippy::too_many_lines)] // 单个场景保留活连接屏障、并行调用和失败清退的完整顺序。
    async fn restricted_ui_oversize_result_and_describe_close_only_that_frame() {
        for describe in [false, true] {
            let core = Arc::new(HubCore::default());
            let (provider, _provider_in, mut provider_out) = memory_connection();
            let endpoint = Arc::new(RemoteEndpoint::new(provider));
            let capability = "com.example.ui.large";
            core.connect_tool(
                "provider",
                "com.example.ui",
                vec![CapabilitySpec {
                    name: capability.into(),
                    description: String::new(),
                    input_schema: if describe {
                        serde_json::json!({"description":"x".repeat(512*1024)})
                    } else {
                        serde_json::json!({})
                    },
                    output_schema: serde_json::json!({}),
                    streaming: false,
                    timeout: Duration::from_secs(2),
                }],
                HashSet::new(),
                HashSet::new(),
                Vec::new(),
                1,
                endpoint.clone(),
            )
            .await
            .unwrap();
            let (oversize, incoming, mut outgoing) = memory_connection();
            let (healthy, healthy_in, mut healthy_out) = memory_connection();
            let def = || {
                PeerDefinition::restricted_ui_caller(
                    "com.example.ui",
                    HashSet::from([capability.into()]),
                )
            };
            let server = tokio::spawn(serve_peer(
                core.clone(),
                oversize,
                "large-frame".into(),
                def(),
                None,
            ));
            let other = tokio::spawn(serve_peer(
                core.clone(),
                healthy,
                "healthy-frame".into(),
                def(),
                None,
            ));
            let (method, params) = if describe {
                (
                    method::CATALOG_DESCRIBE,
                    serde_json::json!({"capability":capability}),
                )
            } else {
                (
                    method::INVOKE,
                    serde_json::json!({"capability":capability,"input":{}}),
                )
            };
            incoming
                .send(Message::Request(Request::new(
                    method,
                    params,
                    RequestId::String(uuid::Uuid::new_v4().to_string()),
                )))
                .await
                .unwrap();
            if !describe {
                let Message::Request(call) =
                    tokio::time::timeout(Duration::from_secs(2), provider_out.recv())
                        .await
                        .unwrap()
                        .unwrap()
                else {
                    panic!("actual provider invoke")
                };
                endpoint.response(Message::Response(Response {
                    jsonrpc: "2.0".into(),
                    id: call.id.unwrap(),
                    result: serde_json::json!({"output":"x".repeat(512*1024)}),
                }));
            }
            // 检查整serve_peer→UiConnection→BoundedConnection路径，不只是Sink包装器。
            assert!(
                tokio::time::timeout(Duration::from_secs(3), outgoing.recv())
                    .await
                    .unwrap()
                    .is_none(),
                "超限关闭连接，不伪造typed output回执"
            );
            let result = tokio::time::timeout(Duration::from_secs(3), server)
                .await
                .unwrap()
                .unwrap();
            if describe {
                assert!(result.unwrap_err().contains("512 KiB"));
            } else {
                result.unwrap();
            }
            assert!(
                !core
                    .sessions()
                    .await
                    .iter()
                    .any(|(id, _)| id == "large-frame")
            );
            assert!(endpoint.pending.lock().unwrap().is_empty());
            assert_eq!(
                core.sessions.read().await["provider"]
                    .semaphore
                    .available_permits(),
                1
            );
            assert!(
                matches!(
                    ui_exchange(
                        &healthy_in,
                        &mut healthy_out,
                        method::CATALOG_LIST,
                        serde_json::json!({})
                    )
                    .await,
                    Message::Response(_)
                ),
                "其他frame仍能使用同一core/provider"
            );
            drop(incoming);
            drop(healthy_in);
            tokio::time::timeout(Duration::from_secs(2), other)
                .await
                .unwrap()
                .unwrap()
                .unwrap();
            core.disconnect_tool("provider").await;
        }
    }

    #[tokio::test]
    #[allow(clippy::too_many_lines)] // 单个场景保留活连接屏障、并行调用和失败清退的完整顺序。
    async fn slow_reader_timeout_and_cancel_drive_provider_cleanup() {
        let mut failures = Vec::new();
        for cancel_explicitly in [false, true] {
            let core = Arc::new(HubCore::default());
            let (provider_connection, provider_in, mut provider_out) = memory_connection();
            let endpoint = Arc::new(RemoteEndpoint::new(provider_connection.clone()));
            core.connect_tool(
                "slow-target",
                "com.example.slow",
                vec![CapabilitySpec {
                    name: "com.example.slow.run".into(),
                    description: String::new(),
                    input_schema: serde_json::json!({}),
                    output_schema: serde_json::json!({}),
                    streaming: true,
                    timeout: Duration::from_secs(10),
                }],
                HashSet::new(),
                HashSet::new(),
                Vec::new(),
                1,
                endpoint.clone(),
            )
            .await
            .unwrap();
            let pump_endpoint = endpoint.clone();
            let (processed, processed_rx) = oneshot::channel();
            let pump = tokio::spawn(async move {
                let mut processed = Some(processed);
                let mut count = 0;
                while let Some(Message::Request(request)) =
                    provider_connection.receive().await.unwrap()
                {
                    let params = request.params.unwrap();
                    if request.method == method::LOG {
                        pump_endpoint.log(serde_json::from_value(params).unwrap());
                    } else {
                        pump_endpoint.progress(params);
                    }
                    count += 1;
                    if count == 8 {
                        let _ = processed.take().unwrap().send(());
                    }
                }
            });
            let (caller_connection, caller_in, from_caller) = memory_connection();
            let mut audit_events = core.events.subscribe();
            let blocked = caller_connection.blocked.clone();
            let caller = tokio::spawn(serve_peer(
                core.clone(),
                caller_connection,
                "slow-caller".into(),
                PeerDefinition::caller(
                    "com.hub.cli",
                    HashSet::from(["com.example.slow.run".into()]),
                ),
                None,
            ));
            caller_in
                .send(Message::Request(Request::new(
                    method::INVOKE,
                    serde_json::json!({
                        "capability":"com.example.slow.run","input":{},
                        "timeout_ms": if cancel_explicitly { 10000 } else { 150 }
                    }),
                    RequestId::Number(71),
                )))
                .await
                .unwrap();
            let Message::Request(request) =
                tokio::time::timeout(Duration::from_secs(1), provider_out.recv())
                    .await
                    .unwrap()
                    .unwrap()
            else {
                panic!("tool.invoke expected")
            };
            let invocation_id = request.params.unwrap()["invocation_id"].clone();
            for index in 0..8 {
                let (method, params) = if index % 2 == 0 {
                    (
                        method::LOG,
                        serde_json::json!({"invocation_id":invocation_id,"level":"info","message":"small log"}),
                    )
                } else {
                    (
                        method::PROGRESS,
                        serde_json::json!({"invocation_id":invocation_id,"progress":0.5}),
                    )
                };
                provider_in
                    .send(Message::Request(Request::notification(method, params)))
                    .await
                    .unwrap();
            }
            tokio::time::timeout(Duration::from_secs(1), processed_rx)
                .await
                .unwrap()
                .unwrap();
            tokio::time::timeout(Duration::from_secs(1), blocked.notified())
                .await
                .unwrap();
            assert_eq!(from_caller.len(), 4, "保持接收端不读，不能drop触发立即Err");
            if cancel_explicitly {
                caller_in
                    .send(Message::Request(Request::notification(
                        method::CANCEL,
                        serde_json::json!({"invocation_id":"71"}),
                    )))
                    .await
                    .unwrap();
            }
            let observed =
                tokio::time::timeout(Duration::from_millis(600), provider_out.recv()).await;
            if observed.is_ok() {
                tokio::time::timeout(Duration::from_millis(600), async {
                    loop {
                        if let crate::CoreEvent::CallCompleted(record) =
                            audit_events.recv().await.unwrap()
                        {
                            assert_eq!(
                                record.result_code,
                                Some(if cancel_explicitly {
                                    ErrorCode::Cancelled
                                } else {
                                    ErrorCode::Timeout
                                } as i32)
                            );
                            break;
                        }
                    }
                })
                .await
                .unwrap();
            }
            let cleaned = endpoint.pending.lock().unwrap().is_empty();
            let slots = core.sessions.read().await["slow-target"]
                .semaphore
                .available_permits();
            if cleaned && slots == 1 {
                // 同一连接的另一调用仍能进入/完成内核，不能被前一个Pending写阻塞。
                let mut completed = core.events.subscribe();
                caller_in
                    .send(Message::Request(Request::new(
                        method::INVOKE,
                        serde_json::json!({
                            "capability":"com.example.slow.run","input":{},"timeout_ms":1000
                        }),
                        RequestId::Number(72),
                    )))
                    .await
                    .unwrap();
                let Message::Request(second) =
                    tokio::time::timeout(Duration::from_secs(1), provider_out.recv())
                        .await
                        .unwrap()
                        .unwrap()
                else {
                    panic!("second tool.invoke")
                };
                endpoint.response(Message::Response(Response {
                    jsonrpc: "2.0".into(),
                    id: second.id.unwrap(),
                    result: serde_json::json!({"output":{"ok":true}}),
                }));
                tokio::time::timeout(Duration::from_secs(1), async {
                    loop {
                        if let crate::CoreEvent::CallCompleted(record) =
                            completed.recv().await.unwrap()
                        {
                            if record.caller_session == "slow-caller" {
                                assert_eq!(record.result_code, None);
                                break;
                            }
                        }
                    }
                })
                .await
                .unwrap();
                assert!(endpoint.pending.lock().unwrap().is_empty());
                // 独立健康连接可以继续收到自己的日志/结果，不受慢连接拖累。
                let (healthy_connection, healthy_in, mut healthy_out) = memory_connection();
                let healthy = tokio::spawn(serve_peer(
                    core.clone(),
                    healthy_connection,
                    "healthy-caller".into(),
                    PeerDefinition::caller(
                        "com.hub.cli",
                        HashSet::from(["com.example.slow.run".into()]),
                    ),
                    None,
                ));
                healthy_in
                    .send(Message::Request(Request::new(
                        method::INVOKE,
                        serde_json::json!({
                            "capability":"com.example.slow.run","input":{}
                        }),
                        RequestId::Number(71),
                    )))
                    .await
                    .unwrap();
                let Message::Request(request) =
                    tokio::time::timeout(Duration::from_secs(1), provider_out.recv())
                        .await
                        .unwrap()
                        .unwrap()
                else {
                    panic!("healthy tool.invoke")
                };
                let params = request.params.unwrap();
                assert!(endpoint.log(LogParams {
                    invocation_id: params["invocation_id"].as_str().unwrap().into(),
                    level: "info".into(),
                    message: "only healthy".into()
                }));
                endpoint.response(Message::Response(Response {
                    jsonrpc: "2.0".into(),
                    id: request.id.unwrap(),
                    result: serde_json::json!({"output":{"ok":true}}),
                }));
                let Message::Request(log) =
                    tokio::time::timeout(Duration::from_secs(1), healthy_out.recv())
                        .await
                        .unwrap()
                        .unwrap()
                else {
                    panic!("healthy log")
                };
                assert_eq!(log.method, method::LOG);
                let log = log.params.unwrap();
                assert_eq!(log["invocation_id"], "71");
                assert_eq!(log["message"], "only healthy");
                assert!(matches!(
                    tokio::time::timeout(Duration::from_secs(1), healthy_out.recv())
                        .await
                        .unwrap()
                        .unwrap(),
                    Message::Response(_)
                ));
                drop(healthy_in);
                tokio::time::timeout(Duration::from_secs(1), healthy)
                    .await
                    .unwrap()
                    .unwrap()
                    .unwrap();
                assert_eq!(from_caller.len(), 4, "慢连接仍保持不读");
            }
            // 仅在测量结束后释放测试资源；原实现也不能让失败测试遗留任务。
            drop(from_caller);
            drop(caller_in);
            drop(provider_in);
            tokio::time::timeout(Duration::from_secs(3), caller)
                .await
                .unwrap()
                .unwrap()
                .ok();
            pump.await.unwrap();
            let mode = if cancel_explicitly {
                "cancel"
            } else {
                "timeout"
            };
            if !matches!(observed, Ok(Some(Message::Request(Request { method, .. }))) if method == method::TOOL_CANCEL)
                || !cleaned
                || slots != 1
            {
                failures.push(format!("slow-reader {mode}: tool.cancel must progress while caller send remains Pending; pending_cleaned={cleaned}, available_slots={slots}"));
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("; "));
    }

    #[tokio::test]
    #[allow(clippy::too_many_lines)] // 三种预算与两调用隔离共享同一可观察生命周期。
    async fn feedback_overflow_cancels_only_its_call_and_releases_pending() {
        use crate::feedback::{FeedbackBudget, channel};
        for mode in ["messages", "bytes", "single"] {
            let core = Arc::new(HubCore::default());
            let (connection, _incoming, mut outgoing) = memory_connection();
            let endpoint = Arc::new(RemoteEndpoint::new(connection));
            core.connect_tool(
                "provider",
                "com.example.budget",
                vec![CapabilitySpec {
                    name: "com.example.budget.run".into(),
                    description: String::new(),
                    input_schema: serde_json::json!({}),
                    output_schema: serde_json::json!({}),
                    streaming: true,
                    timeout: Duration::from_secs(5),
                }],
                HashSet::new(),
                HashSet::new(),
                Vec::new(),
                2,
                endpoint.clone(),
            )
            .await
            .unwrap();
            core.connect_tool(
                "caller",
                "com.example.caller",
                Vec::new(),
                HashSet::from(["com.example.budget.run".into()]),
                HashSet::new(),
                Vec::new(),
                2,
                endpoint.clone(),
            )
            .await
            .unwrap();
            let mut calls = Vec::new();
            let mut receivers = Vec::new();
            let mut budgets = Vec::new();
            for _ in 0..2 {
                let budget = FeedbackBudget::new();
                let (progress, received_progress) = channel(budget.clone());
                let (logs, received_logs) = channel(budget.clone());
                receivers.push((received_progress, received_logs));
                budgets.push(budget);
                let core = core.clone();
                calls.push(tokio::spawn(async move {
                    core.invoke_with_feedback(
                        "caller",
                        InvokeParams {
                            capability: "com.example.budget.run".into(),
                            input: serde_json::json!({}),
                            timeout_ms: Some(5000),
                        },
                        CancellationToken::new(),
                        progress,
                        logs,
                    )
                    .await
                }));
                assert!(matches!(
                    tokio::time::timeout(Duration::from_secs(1), outgoing.recv())
                        .await
                        .unwrap()
                        .unwrap(),
                    Message::Request(_)
                ));
            }
            let (count, size) = match mode {
                "messages" => (33, 8),
                "bytes" => (5, 60 * 1024),
                _ => (1, 65 * 1024),
            };
            let mut rejected = false;
            for _ in 0..count {
                rejected |= !endpoint.log(LogParams {
                    invocation_id: "1".into(),
                    level: "info".into(),
                    message: "x".repeat(size),
                });
            }
            assert!(
                rejected && budgets[0].failed.is_cancelled(),
                "{mode}必须显式超限"
            );
            let cancellation = tokio::time::timeout(Duration::from_secs(1), outgoing.recv())
                .await
                .unwrap()
                .unwrap();
            assert!(
                matches!(cancellation, Message::Request(Request { method, .. }) if method == method::TOOL_CANCEL)
            );
            let error = tokio::time::timeout(Duration::from_secs(1), &mut calls[0])
                .await
                .unwrap()
                .unwrap()
                .unwrap_err();
            assert_eq!(error.code, ErrorCode::ToolUnavailable as i32);
            assert!(error.message.contains("feedback budget exceeded"));
            assert_eq!(endpoint.pending.lock().unwrap().len(), 1);
            assert!(!budgets[1].failed.is_cancelled());
            assert!(endpoint.log(LogParams {
                invocation_id: "2".into(),
                level: "info".into(),
                message: "healthy".into()
            }));
            assert_eq!(receivers[1].1.try_recv().unwrap().value.message, "healthy");
            endpoint.response(Message::Response(Response {
                jsonrpc: "2.0".into(),
                id: RequestId::Number(2),
                result: serde_json::json!({"output":{"ok":true}}),
            }));
            assert!(
                tokio::time::timeout(Duration::from_secs(1), &mut calls[1])
                    .await
                    .unwrap()
                    .unwrap()
                    .is_ok()
            );
            assert!(endpoint.pending.lock().unwrap().is_empty());
            assert_eq!(
                core.sessions.read().await["provider"]
                    .semaphore
                    .available_permits(),
                2
            );
        }
    }

    #[tokio::test]
    async fn admin_stop_is_available_to_local_cli_and_cancels_daemon() {
        let (connection, to_peer, mut from_peer) = memory_connection();
        let shutdown = CancellationToken::new();
        let peer = tokio::spawn(serve_peer_with_management(
            Arc::new(HubCore::default()),
            connection,
            "cli-session".into(),
            PeerDefinition::caller("com.hub.cli", HashSet::new()),
            Some(shutdown.clone()),
            Some(mpsc::channel(1).0),
        ));
        to_peer
            .send(Message::Request(Request::new(
                method::ADMIN_STOP,
                serde_json::json!({}),
                RequestId::Number(7),
            )))
            .await
            .unwrap();
        let response = from_peer.recv().await.unwrap();
        assert!(matches!(
            response,
            Message::Response(Response {
                id: RequestId::Number(7),
                ..
            })
        ));
        peer.await.unwrap().unwrap();
        assert!(shutdown.is_cancelled());
    }

    #[tokio::test]
    async fn admin_stop_is_rejected_for_tool_sessions() {
        let (connection, to_peer, mut from_peer) = memory_connection();
        let peer = tokio::spawn(serve_peer(
            Arc::new(HubCore::default()),
            connection,
            "tool-session".into(),
            PeerDefinition::caller("com.example.tool", HashSet::new()),
            None,
        ));
        to_peer
            .send(Message::Request(Request::new(
                method::ADMIN_STOP,
                serde_json::json!({}),
                RequestId::Number(8),
            )))
            .await
            .unwrap();
        let response = from_peer.recv().await.unwrap();
        assert!(matches!(
            response,
            Message::Error(ErrorResponse {
                error: RpcError { code, .. },
                ..
            }) if code == ErrorCode::PermissionDenied as i32
        ));
        drop(to_peer);
        peer.await.unwrap().unwrap();
    }

    #[tokio::test]
    async fn local_cli_can_subscribe_to_event_topics() {
        let core = Arc::new(HubCore::default());
        let (connection, to_peer, mut from_peer) = memory_connection();
        let peer = tokio::spawn(serve_peer(
            core,
            connection,
            "cli-events".into(),
            PeerDefinition::caller("com.hub.cli", HashSet::new()),
            None,
        ));
        to_peer
            .send(Message::Request(Request::new(
                method::EVENT_SUBSCRIBE,
                serde_json::json!({"topic":"demo.ready"}),
                RequestId::Number(9),
            )))
            .await
            .unwrap();
        assert!(matches!(
            from_peer.recv().await.unwrap(),
            Message::Response(Response {
                id: RequestId::Number(9),
                ..
            })
        ));
        drop(to_peer);
        peer.await.unwrap().unwrap();
    }

    #[tokio::test]
    async fn failed_reply_cancels_active_call_and_waits_for_audit_before_disconnect() {
        struct WaitingEndpoint(Arc<tokio::sync::Notify>);
        #[async_trait]
        impl ToolEndpoint for WaitingEndpoint {
            async fn invoke(
                &self,
                _: &str,
                _: Value,
                _: crate::FeedbackSender<ProgressParams>,
                _: CancellationToken,
            ) -> Result<Value, RpcError> {
                self.0.notify_one();
                std::future::pending().await
            }
        }
        let core = Arc::new(HubCore::default());
        let entered = Arc::new(tokio::sync::Notify::new());
        core.connect_tool(
            "target",
            "com.example.target",
            vec![CapabilitySpec {
                name: "com.example.target.run".into(),
                description: String::new(),
                input_schema: serde_json::json!({}),
                output_schema: serde_json::json!({}),
                streaming: false,
                timeout: Duration::from_secs(30),
            }],
            HashSet::new(),
            HashSet::new(),
            Vec::new(),
            1,
            Arc::new(WaitingEndpoint(entered.clone())),
        )
        .await
        .unwrap();
        let (audit, mut records) = mpsc::channel::<crate::CallAudit>(1);
        core.set_call_audit(Some(audit)).await;
        let (connection, to_peer, from_peer) = memory_connection();
        let peer = tokio::spawn(serve_peer(
            core.clone(),
            connection,
            "caller".into(),
            PeerDefinition::caller(
                "com.hub.cli",
                HashSet::from(["com.example.target.run".into()]),
            ),
            None,
        ));
        to_peer
            .send(Message::Request(Request::new(
                method::INVOKE,
                serde_json::json!({
                    "capability":"com.example.target.run","input":{}
                }),
                RequestId::Number(1),
            )))
            .await
            .unwrap();
        tokio::time::timeout(Duration::from_secs(2), entered.notified())
            .await
            .unwrap();
        drop(from_peer);
        to_peer
            .send(Message::Request(Request::new(
                method::CATALOG_LIST,
                serde_json::json!({}),
                RequestId::Number(2),
            )))
            .await
            .unwrap();
        let record = tokio::time::timeout(Duration::from_secs(2), records.recv())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(record.record.result_code, Some(ErrorCode::Cancelled as i32));
        assert!(!peer.is_finished(), "退出必须等待数据库确认");
        record.persisted.send(Ok(())).unwrap();
        assert!(
            tokio::time::timeout(Duration::from_secs(2), peer)
                .await
                .unwrap()
                .unwrap()
                .is_err()
        );
        assert!(
            core.invoke(
                "caller",
                InvokeParams {
                    capability: "com.example.target.run".into(),
                    input: serde_json::json!({}),
                    timeout_ms: Some(10)
                },
                CancellationToken::new()
            )
            .await
            .is_err()
        );
    }

    #[tokio::test]
    #[allow(clippy::too_many_lines)]
    async fn in_memory_rpc_bridge_routes_call_progress_logs_and_result() {
        let core = Arc::new(HubCore::default());
        let (target_connection, to_target, mut from_target) = memory_connection();
        let target = tokio::spawn(serve_peer(
            core.clone(),
            target_connection,
            "target-session".into(),
            PeerDefinition {
                tool_id: "com.example.target".into(),
                capabilities: vec![crate::CapabilitySpec {
                    name: "com.example.target.echo".into(),
                    description: "echo".into(),
                    input_schema: serde_json::json!({"type":"object"}),
                    output_schema: serde_json::json!({"type":"object"}),
                    streaming: false,
                    timeout: Duration::from_secs(3),
                }],
                requires: HashSet::new(),
                publishes: HashSet::new(),
                subscribes: Vec::new(),
                max_concurrency: 1,
                local_names: HashSet::from(["echo".into()]),
                pre_registered: false,
                ui_restricted: false,
            },
            None,
        ));
        let (caller_connection, to_caller, mut from_caller) = memory_connection();
        let caller = tokio::spawn(serve_peer(
            core,
            caller_connection,
            "caller-session".into(),
            PeerDefinition::caller(
                "com.hub.cli",
                HashSet::from(["com.example.target.echo".into()]),
            ),
            None,
        ));
        to_target
            .send(Message::Request(Request::new(
                method::REGISTER,
                serde_json::json!({"provides":[{"name":"echo","description":"echo","streaming":false}]}),
                RequestId::Number(1),
            )))
            .await
            .unwrap();
        assert!(matches!(
            from_target.recv().await.unwrap(),
            Message::Response(Response {
                id: RequestId::Number(1),
                ..
            })
        ));
        to_caller
            .send(Message::Request(Request::new(
                method::INVOKE,
                serde_json::json!({
                    "capability":"com.example.target.echo",
                    "input":{"value":7}
                }),
                RequestId::Number(11),
            )))
            .await
            .unwrap();
        let forwarded = tokio::time::timeout(Duration::from_secs(2), from_target.recv())
            .await
            .unwrap()
            .unwrap();
        let Message::Request(forwarded) = forwarded else {
            panic!("expected forwarded tool.invoke request");
        };
        assert_eq!(forwarded.method, method::TOOL_INVOKE);
        let forwarded_id = forwarded
            .id
            .clone()
            .expect("tool invocation has a request ID");
        to_target
            .send(Message::Request(Request::notification(
                method::PROGRESS,
                serde_json::json!({
                    "invocation_id":forwarded.params.as_ref().unwrap()["invocation_id"],
                    "progress":0.5,
                    "message":"half done"
                }),
            )))
            .await
            .unwrap();
        to_target
            .send(Message::Request(Request::notification(
                method::LOG,
                serde_json::json!({
                    "invocation_id":"9999","level":"info","message":"unrelated"
                }),
            )))
            .await
            .unwrap();
        to_target
            .send(Message::Request(Request::notification(
                method::LOG,
                serde_json::json!({
                    "invocation_id":forwarded.params.as_ref().unwrap()["invocation_id"],
                    "level":"info","message":"call log"
                }),
            )))
            .await
            .unwrap();
        to_target
            .send(Message::Response(Response {
                jsonrpc: "2.0".into(),
                result: serde_json::json!({"output":{"value":7,"echoed":true}}),
                id: forwarded_id,
            }))
            .await
            .unwrap();
        let mut notifications = HashSet::new();
        for _ in 0..2 {
            let Message::Request(notification) = from_caller.recv().await.unwrap() else {
                panic!("progress and logs must precede the response");
            };
            let params = notification.params.unwrap();
            assert_eq!(params["invocation_id"], "11");
            if notification.method == method::LOG {
                assert_eq!(params["message"], "call log");
            }
            notifications.insert(notification.method);
        }
        assert_eq!(
            notifications,
            HashSet::from([method::PROGRESS.into(), method::LOG.into()])
        );
        let result = from_caller.recv().await.unwrap();
        assert!(
            matches!(result, Message::Response(Response { id: RequestId::Number(11), result, .. }) if result["output"]["echoed"] == true)
        );
        drop(to_target);
        drop(to_caller);
        target.await.unwrap().unwrap();
        caller.await.unwrap().unwrap();
    }
    #[tokio::test]
    async fn logs_are_scoped_to_endpoint_and_removed_on_error_or_cancel() {
        let (connection_a, _incoming_a, mut outgoing_a) = memory_connection();
        let (connection_b, _incoming_b, mut outgoing_b) = memory_connection();
        let endpoint_a = Arc::new(RemoteEndpoint::new(connection_a));
        let endpoint_b = Arc::new(RemoteEndpoint::new(connection_b));
        let (logs_a, mut received_a) =
            crate::feedback::channel(crate::feedback::FeedbackBudget::new());
        let (logs_b, mut received_b) =
            crate::feedback::channel(crate::feedback::FeedbackBudget::new());
        let cancel = CancellationToken::new();
        let mut calls = Vec::new();
        for (endpoint, logs, cancellation) in [
            (endpoint_a.clone(), logs_a, cancel.clone()),
            (endpoint_b.clone(), logs_b, CancellationToken::new()),
        ] {
            calls.push(tokio::spawn(async move {
                endpoint
                    .invoke_with_logs(
                        "echo",
                        Value::Null,
                        crate::feedback::channel(crate::feedback::FeedbackBudget::new()).0,
                        Some(logs),
                        cancellation,
                    )
                    .await
            }));
        }
        for outgoing in [&mut outgoing_a, &mut outgoing_b] {
            let message = tokio::time::timeout(Duration::from_secs(2), outgoing.recv())
                .await
                .unwrap()
                .unwrap();
            assert!(matches!(
                message,
                Message::Request(Request {
                    id: Some(RequestId::Number(1)),
                    ..
                })
            ));
        }
        let log = LogParams {
            invocation_id: "1".into(),
            level: "info".into(),
            message: "private".into(),
        };
        endpoint_a.log(log.clone());
        assert_eq!(received_a.try_recv().unwrap().value.message, "private");
        assert!(
            received_b.try_recv().is_err(),
            "相同ID的另一提供方不得收到日志"
        );
        cancel.cancel();
        let cancelled = tokio::time::timeout(Duration::from_secs(2), &mut calls[0])
            .await
            .unwrap()
            .unwrap()
            .unwrap_err();
        assert_eq!(cancelled.code, ErrorCode::Cancelled as i32);
        endpoint_b.response(Message::Error(ErrorResponse {
            jsonrpc: "2.0".into(),
            id: Some(RequestId::Number(1)),
            error: RpcError::business(ErrorCode::InternalError, "fixture error"),
        }));
        assert!(
            tokio::time::timeout(Duration::from_secs(2), &mut calls[1])
                .await
                .unwrap()
                .unwrap()
                .is_err()
        );
        for endpoint in [endpoint_a, endpoint_b] {
            assert!(endpoint.pending.lock().unwrap().is_empty());
            endpoint.log(log.clone());
        }
        assert!(received_a.try_recv().is_err());
        assert!(received_b.try_recv().is_err());
    }

    #[tokio::test]
    async fn cli_identity_alone_cannot_authorize_management() {
        let (connection, to_peer, mut from_peer) = memory_connection();
        let shutdown = CancellationToken::new();
        let peer = tokio::spawn(serve_peer(
            Arc::new(HubCore::default()),
            connection,
            "not-management".into(),
            PeerDefinition::caller("com.hub.cli", HashSet::new()),
            Some(shutdown.clone()),
        ));
        for method in [
            method::ADMIN_STOP,
            method::ADMIN_STATUS,
            method::ADMIN_PLUGIN_SET,
            method::ADMIN_PLUGIN_SETTINGS_GET,
            method::ADMIN_PLUGIN_SETTINGS_SET,
            method::ADMIN_TOOL_START,
            method::ADMIN_UI_MOUNT,
            method::ADMIN_UI_UNMOUNT,
            "hub.admin.unknown",
        ] {
            to_peer
                .send(Message::Request(Request::new(
                    method,
                    serde_json::json!({}),
                    RequestId::Number(20),
                )))
                .await
                .unwrap();
            assert!(
                matches!(from_peer.recv().await.unwrap(),Message::Error(ErrorResponse{error,..}) if error.code==ErrorCode::PermissionDenied as i32)
            );
            assert!(!shutdown.is_cancelled());
        }
        drop(to_peer);
        peer.await.unwrap().unwrap();
    }
    #[tokio::test]
    async fn admin_start_validates_closed_fields_and_never_routes_to_plugin_manager() {
        let (connection, to_peer, mut from_peer) = memory_connection();
        let peer = tokio::spawn(serve_peer_with_management(
            Arc::new(HubCore::default()),
            connection,
            "start-cli".into(),
            PeerDefinition::caller("com.hub.cli", HashSet::new()),
            None,
            Some(mpsc::channel(1).0),
        ));
        for (params, code) in [
            (
                serde_json::json!({"id":"missing","path":"outside"}),
                ErrorCode::InvalidParams,
            ),
            (serde_json::json!({"id":"missing"}), ErrorCode::ToolNotFound),
        ] {
            to_peer
                .send(Message::Request(Request::new(
                    method::ADMIN_TOOL_START,
                    params,
                    RequestId::Number(1),
                )))
                .await
                .unwrap();
            let response = tokio::time::timeout(Duration::from_secs(2), from_peer.recv())
                .await
                .unwrap()
                .unwrap();
            assert!(
                matches!(response, Message::Error(ErrorResponse { error, .. }) if error.code == code as i32)
            );
        }
        drop(to_peer);
        peer.await.unwrap().unwrap();
    }
}
