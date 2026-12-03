//! HUB 微内核的插件宿主、会话目录、能力调用路由和事件总线。
#![allow(missing_docs)]

mod feedback;
mod rpc;
mod ui_caller;
pub use feedback::{
    FEEDBACK_BYTES, FEEDBACK_FRAME_BYTES, FEEDBACK_MESSAGES, FeedbackReceiver, FeedbackSender,
    feedback_channel,
};
mod bounded_connection;
pub use bounded_connection::{
    BoundedConnection, CONNECTION_CLOSE_TIMEOUT, CONNECTION_WRITE_TIMEOUT,
};
pub use rpc::{ManagementCommand, PeerDefinition, serve_peer, serve_peer_with_management};
mod external_plugin;
pub use external_plugin::{ExternalPluginSession, accept_external_plugin};

use async_trait::async_trait;
use hub_protocol::{
    ErrorCode, EventParams, InvokeParams, LogParams, ProgressParams, RpcError, ToolManifest,
    validate_capability_input, validate_capability_output,
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap, HashSet, VecDeque},
    sync::{
        Arc, Mutex as StdMutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tokio::{
    process::Command,
    sync::{Notify, RwLock, Semaphore, broadcast, mpsc, oneshot},
};
use tokio_util::sync::CancellationToken;

/// 内核事件。
#[derive(Debug, Clone)]
pub enum CoreEvent {
    Progress {
        source_session: String,
        params: ProgressParams,
    },
    Log {
        source_session: String,
        level: String,
        message: String,
    },
    PublishedEvent(EventParams),
    CallCompleted(CallRecord),
    SessionConnected {
        session_id: String,
        tool_id: String,
    },
    SessionDisconnected {
        session_id: String,
        tool_id: String,
    },
    PluginStatus(PluginStatus),
}

/// 一次能力调用的审计数据。
#[derive(Debug, Clone)]
pub struct CallRecord {
    pub caller_session: String,
    pub caller_tool: String,
    pub target_tool: String,
    pub capability: String,
    pub elapsed: Duration,
    pub result_code: Option<i32>,
}

/// 独立持久化订阅；有界队列施加背压，确认成功后才能返回调用结果。
pub struct CallAudit {
    pub record: CallRecord,
    pub persisted: oneshot::Sender<Result<(), String>>,
}

/// 注册能力所需的 schema 和行为元数据。
#[derive(Debug, Clone)]
pub struct CapabilitySpec {
    pub name: String,
    pub description: String,
    pub input_schema: Value,
    pub output_schema: Value,
    pub streaming: bool,
    pub timeout: Duration,
}

/// 工具端调用处理接口，传输实现负责把 RPC 请求适配到此接口。
#[async_trait]
pub trait ToolEndpoint: Send + Sync {
    async fn invoke(
        &self,
        capability: &str,
        input: Value,
        progress: FeedbackSender<ProgressParams>,
        cancellation: CancellationToken,
    ) -> Result<Value, RpcError>;
    /// 为远端端点提供逐调用日志通道；旧端点保持原调用接口。
    async fn invoke_with_logs(
        &self,
        capability: &str,
        input: Value,
        progress: FeedbackSender<ProgressParams>,
        _logs: Option<FeedbackSender<LogParams>>,
        cancellation: CancellationToken,
    ) -> Result<Value, RpcError> {
        self.invoke(capability, input, progress, cancellation).await
    }
    async fn cancel(&self, _invocation_id: &str) {}
}

#[derive(Clone)]
struct Session {
    id: String,
    tool_id: String,
    capabilities: HashMap<String, CapabilitySpec>,
    requires: HashSet<String>,
    publishes: HashSet<String>,
    subscribes: Vec<String>,
    endpoint: Arc<dyn ToolEndpoint>,
    semaphore: Arc<Semaphore>,
    closed: CancellationToken,
}

/// 扩展点插件元信息。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginMetadata {
    pub id: String,
    pub version: String,
    pub dependencies: Vec<String>,
}
/// 插件初始化和生命周期状态。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PluginPhase {
    Discovered,
    Initialized,
    Running,
    Failed(String),
    Stopped,
}
/// 对外可见的插件状态。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginStatus {
    pub id: String,
    pub phase: PluginPhase,
}

/// 所有插件的公共生命周期。
#[async_trait]
pub trait Plugin: Send + Sync {
    fn metadata(&self) -> PluginMetadata;
    async fn initialize(&self) -> Result<(), String> {
        Ok(())
    }
    async fn start(&self) -> Result<(), String> {
        Ok(())
    }
    async fn stop(&self) -> Result<(), String> {
        Ok(())
    }
}
/// 已建立的传输连接源。
#[async_trait]
pub trait Transport: Plugin {
    async fn accept(&self) -> Result<Box<dyn RpcConnection>, String>;
}
/// JSON-RPC 连接适配器。
#[async_trait]
pub trait RpcConnection: Send + Sync {
    async fn receive(&self) -> Result<Option<hub_protocol::Message>, String>;
    async fn send(&self, message: hub_protocol::Message) -> Result<(), String>;
    async fn close(&self);
}
/// 按需启动工具的运行时。
#[async_trait]
pub trait Runtime: Plugin {
    async fn ensure_running(&self, tool_id: &str) -> Result<(), RpcError>;
    /// 能力调用即将进入工具处理器时通知运行时增加活动调用计数。
    async fn before_invoke(&self, _tool_id: &str) {}
    /// 能力调用结束后通知运行时执行 oneshot 退出或 daemon 空闲回收。
    async fn after_invoke(&self, _tool_id: &str) {}
}
/// 工具来源。
#[async_trait]
pub trait Source: Plugin {
    async fn list(&self) -> Result<Vec<ToolManifest>, String>;
    async fn install(&self, id: &str, version: Option<&str>) -> Result<ToolManifest, String>;
}
/// 本地或远程数据存储抽象。
#[async_trait]
pub trait DataProvider: Plugin {
    async fn get(&self, tool_id: &str, key: &str) -> Result<Option<Value>, String>;
    async fn set(&self, tool_id: &str, key: &str, value: Value) -> Result<(), String>;
    async fn query(&self, tool_id: &str, query: Value) -> Result<Vec<Value>, String>;
}
/// 调用链中间件。
#[async_trait]
pub trait Middleware: Plugin {
    async fn before_invoke(&self, context: &InvocationContext) -> Result<(), RpcError>;
}
/// 界面贡献点。
#[async_trait]
pub trait UiContribution: Plugin {
    fn contributions(&self) -> Vec<UiContributionDescriptor>;
}
/// 界面扩展描述。
#[derive(Debug, Clone)]
pub struct UiContributionDescriptor {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub entry: String,
}
/// 对外网关扩展点。
#[async_trait]
pub trait Gateway: Plugin {
    async fn serve(&self, shutdown: CancellationToken) -> Result<(), String>;
}

/// 调用中间件的不可变上下文。
#[derive(Debug, Clone)]
pub struct InvocationContext {
    pub caller_tool: String,
    pub caller_session: String,
    pub target_tool: String,
    pub capability: String,
    pub input: Value,
}

/// 按实现 ID 保存优先级扩展实例的注册表。
pub struct ExtensionRegistry<T: ?Sized> {
    entries: RwLock<BTreeMap<String, (i32, Arc<T>)>>,
}
impl<T: ?Sized> Default for ExtensionRegistry<T> {
    fn default() -> Self {
        Self {
            entries: RwLock::new(BTreeMap::new()),
        }
    }
}
impl<T: ?Sized> ExtensionRegistry<T> {
    pub async fn register(
        &self,
        id: impl Into<String>,
        priority: i32,
        implementation: Arc<T>,
    ) -> Option<Arc<T>> {
        self.entries
            .write()
            .await
            .insert(id.into(), (priority, implementation))
            .map(|(_, value)| value)
    }
    /// 移除扩展实现，已持有的调用引用由调用者完成后释放。
    pub async fn remove(&self, id: &str) {
        self.entries.write().await.remove(id);
    }
    pub async fn get(&self, id: &str) -> Option<Arc<T>> {
        self.entries
            .read()
            .await
            .get(id)
            .map(|(_, value)| value.clone())
    }
    pub async fn ordered(&self) -> Vec<(String, Arc<T>)> {
        let entries = self.entries.read().await;
        let mut values = entries
            .iter()
            .map(|(id, (priority, value))| (*priority, id.clone(), value.clone()))
            .collect::<Vec<_>>();
        values.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        values
            .into_iter()
            .map(|(_, id, value)| (id, value))
            .collect()
    }
}

/// 插件发现与生命周期管理。依赖按拓扑顺序启动、逆序停止；失败状态单独保留。
pub struct PluginHost {
    plugins: RwLock<HashMap<String, Arc<dyn Plugin>>>,
    states: RwLock<HashMap<String, PluginPhase>>,
    started_order: RwLock<Vec<String>>,
}
impl Default for PluginHost {
    fn default() -> Self {
        Self {
            plugins: RwLock::new(HashMap::new()),
            states: RwLock::new(HashMap::new()),
            started_order: RwLock::new(Vec::new()),
        }
    }
}
impl PluginHost {
    /// 注册一个插件；重复 ID 会被拒绝。
    ///
    /// # Errors
    /// 插件 ID 已存在时返回错误。
    pub async fn register(&self, plugin: Arc<dyn Plugin>) -> Result<(), String> {
        let meta = plugin.metadata();
        let mut plugins = self.plugins.write().await;
        if plugins.contains_key(&meta.id) {
            return Err(format!("插件 {} 已注册", meta.id));
        }
        self.states
            .write()
            .await
            .insert(meta.id.clone(), PluginPhase::Discovered);
        plugins.insert(meta.id, plugin);
        Ok(())
    }
    pub async fn start_all(&self) {
        let plugins = self.plugins.read().await.clone();
        let mut pending = plugins.keys().cloned().collect::<HashSet<_>>();
        let mut started = Vec::new();
        while !pending.is_empty() {
            let ready = pending
                .iter()
                .filter(|id| {
                    plugins[*id]
                        .metadata()
                        .dependencies
                        .iter()
                        .all(|dep| !pending.contains(dep))
                })
                .cloned()
                .collect::<Vec<_>>();
            if ready.is_empty() {
                for id in pending.drain() {
                    self.set_phase(&id, PluginPhase::Failed("依赖缺失或存在循环依赖".into()))
                        .await;
                }
                break;
            }
            for id in ready {
                pending.remove(&id);
                let plugin = &plugins[&id];
                let mut dependency_failed = false;
                for dependency in &plugin.metadata().dependencies {
                    if !matches!(
                        self.phase(dependency).await,
                        Some(PluginPhase::Initialized | PluginPhase::Running)
                    ) {
                        dependency_failed = true;
                        break;
                    }
                }
                let result = if dependency_failed {
                    Err("依赖插件未能初始化".into())
                } else {
                    plugin.initialize().await
                };
                match result {
                    Err(error) => self.set_phase(&id, PluginPhase::Failed(error)).await,
                    Ok(()) => match plugin.start().await {
                        Ok(()) => {
                            self.set_phase(&id, PluginPhase::Running).await;
                            started.push(id);
                        }
                        Err(error) => self.set_phase(&id, PluginPhase::Failed(error)).await,
                    },
                }
            }
        }
        *self.started_order.write().await = started;
    }
    pub async fn stop_all(&self) {
        let mut order = self.started_order.write().await.clone();
        order.reverse();
        let plugins = self.plugins.read().await;
        for id in order {
            if let Some(plugin) = plugins.get(&id) {
                match plugin.stop().await {
                    Ok(()) => self.set_phase(&id, PluginPhase::Stopped).await,
                    Err(e) => self.set_phase(&id, PluginPhase::Failed(e)).await,
                }
            }
        }
    }
    pub async fn statuses(&self) -> Vec<PluginStatus> {
        self.states
            .read()
            .await
            .iter()
            .map(|(id, phase)| PluginStatus {
                id: id.clone(),
                phase: phase.clone(),
            })
            .collect()
    }
    async fn phase(&self, id: &str) -> Option<PluginPhase> {
        self.states.read().await.get(id).cloned()
    }
    async fn set_phase(&self, id: &str, phase: PluginPhase) {
        self.states.write().await.insert(id.to_owned(), phase);
    }
}

fn log_rank(level: &str) -> usize {
    match level {
        "trace" => 0,
        "debug" => 1,
        "info" => 2,
        "warn" => 3,
        "error" => 4,
        _ => 5,
    }
}

const MAX_ENGINE_LOGS: usize = 512;
const MAX_ENGINE_LOG_MESSAGE_BYTES: usize = 4096;

/// HUB 引擎内置的结构化核心日志条目。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineLogEntry {
    pub seq: u64,
    pub timestamp_ms: u64,
    pub level: String,
    pub source: String,
    pub message: String,
}

#[derive(Default)]
struct EngineLogBuffer {
    next_seq: u64,
    entries: VecDeque<EngineLogEntry>,
}

fn truncate_utf8(input: &str, max_bytes: usize) -> String {
    if input.len() <= max_bytes {
        return input.to_owned();
    }
    let mut end = max_bytes;
    while !input.is_char_boundary(end) {
        end -= 1;
    }
    input[..end].to_owned()
}

/// 已安装工具和在线会话的核心路由状态。
pub struct HubCore {
    sessions: RwLock<HashMap<String, Session>>,
    manifests: RwLock<HashMap<String, ToolManifest>>,
    installed_capabilities: RwLock<HashMap<String, CapabilitySpec>>,
    runtime: RwLock<Option<Arc<dyn Runtime>>>,
    data_provider: RwLock<Option<Arc<dyn DataProvider>>>,
    middleware: RwLock<Vec<Arc<dyn Middleware>>>,
    audit_sender: RwLock<Option<mpsc::Sender<CallAudit>>>,
    topic_counts: RwLock<HashMap<String, Arc<AtomicUsize>>>,
    changed: Notify,
    events: broadcast::Sender<CoreEvent>,
    log_threshold: AtomicUsize,
    engine_logs: StdMutex<EngineLogBuffer>,
}
/// 按清单订阅权限过滤的事件接收器。
#[derive(Debug)]
pub struct TopicSubscription {
    pattern: String,
    receiver: broadcast::Receiver<CoreEvent>,
    subscribers: Arc<AtomicUsize>,
}
impl Drop for TopicSubscription {
    fn drop(&mut self) {
        self.subscribers.fetch_sub(1, Ordering::SeqCst);
    }
}
impl TopicSubscription {
    /// 读取下一条符合订阅主题的事件。
    ///
    /// # Errors
    /// 底层事件总线关闭或接收滞后时返回广播错误。
    pub async fn recv(&mut self) -> Result<EventParams, broadcast::error::RecvError> {
        loop {
            if let CoreEvent::PublishedEvent(event) = self.receiver.recv().await? {
                if topic_matches(&self.pattern, &event.topic) {
                    return Ok(event);
                }
            }
        }
    }
}
impl Default for HubCore {
    fn default() -> Self {
        let (events, _) = broadcast::channel(512);
        Self {
            sessions: RwLock::new(HashMap::new()),
            manifests: RwLock::new(HashMap::new()),
            installed_capabilities: RwLock::new(HashMap::new()),
            runtime: RwLock::new(None),
            data_provider: RwLock::new(None),
            middleware: RwLock::new(Vec::new()),
            audit_sender: RwLock::new(None),
            topic_counts: RwLock::new(HashMap::new()),
            log_threshold: AtomicUsize::new(2),
            engine_logs: StdMutex::new(EngineLogBuffer::default()),
            changed: Notify::new(),
            events,
        }
    }
}
impl HubCore {
    /// 注入独立审计订阅，不依赖任何内置插件实现；None 关闭新订阅并允许排空。
    pub async fn set_call_audit(&self, sender: Option<mpsc::Sender<CallAudit>>) {
        *self.audit_sender.write().await = sender;
    }

    /// 系统事件仅在存在匹配消费者时派发；返回是否已入事件队列，不代表消费确认。
    pub async fn publish_system_event(&self, topic: &str, data: Value) -> bool {
        if !self
            .topic_counts
            .read()
            .await
            .iter()
            .any(|(pattern, count)| {
                count.load(Ordering::SeqCst) > 0 && topic_matches(pattern, topic)
            })
        {
            return false;
        }
        self.events
            .send(CoreEvent::PublishedEvent(EventParams {
                topic: topic.into(),
                publisher: "com.hub.system".into(),
                data,
            }))
            .is_ok()
    }

    /// 设置本地或远程数据提供者。
    pub async fn set_data_provider(&self, provider: Arc<dyn DataProvider>) {
        *self.data_provider.write().await = Some(provider);
    }

    /// 按工具命名空间读取数据。
    ///
    /// # Errors
    /// 数据提供者未配置或读取失败时返回业务错误。
    pub async fn data_get(&self, tool_id: &str, key: &str) -> Result<Option<Value>, RpcError> {
        let provider = self.data_provider.read().await.clone().ok_or_else(|| {
            RpcError::business(ErrorCode::ToolUnavailable, "data provider is unavailable")
        })?;
        provider
            .get(tool_id, key)
            .await
            .map_err(|message| RpcError::business(ErrorCode::InternalError, message))
    }

    /// 按工具命名空间写入数据。
    ///
    /// # Errors
    /// 数据提供者未配置或写入失败时返回业务错误。
    pub async fn data_set(&self, tool_id: &str, key: &str, value: Value) -> Result<(), RpcError> {
        let provider = self.data_provider.read().await.clone().ok_or_else(|| {
            RpcError::business(ErrorCode::ToolUnavailable, "data provider is unavailable")
        })?;
        provider
            .set(tool_id, key, value)
            .await
            .map_err(|message| RpcError::business(ErrorCode::InternalError, message))
    }

    /// 查询当前工具命名空间。
    ///
    /// # Errors
    /// 数据提供者未配置或查询失败时返回业务错误。
    pub async fn data_query(&self, tool_id: &str, query: Value) -> Result<Vec<Value>, RpcError> {
        let provider = self.data_provider.read().await.clone().ok_or_else(|| {
            RpcError::business(ErrorCode::ToolUnavailable, "data provider is unavailable")
        })?;
        provider
            .query(tool_id, query)
            .await
            .map_err(|message| RpcError::business(ErrorCode::InternalError, message))
    }

    pub async fn set_runtime(&self, runtime: Arc<dyn Runtime>) {
        *self.runtime.write().await = Some(runtime);
    }
    /// 原子替换当前活动中间件列表。
    pub async fn set_middlewares(&self, middleware: Vec<Arc<dyn Middleware>>) {
        *self.middleware.write().await = middleware;
    }
    pub async fn add_middleware(&self, middleware: Arc<dyn Middleware>) {
        self.middleware.write().await.push(middleware);
    }
    /// 装配已安装能力 Schema，目录查询不要求工具正在运行。
    pub async fn add_installed_capabilities(&self, capabilities: Vec<CapabilitySpec>) {
        let mut installed = self.installed_capabilities.write().await;
        for capability in capabilities {
            installed.insert(capability.name.clone(), capability);
        }
    }
    pub async fn add_tool_manifest(&self, manifest: ToolManifest) {
        self.manifests
            .write()
            .await
            .insert(manifest.tool.id.clone(), manifest);
    }
    pub fn subscribe(&self) -> broadcast::Receiver<CoreEvent> {
        self.events.subscribe()
    }
    /// 设置日志事件的最低级别，未知级别或 off 禁止输出。
    pub fn set_log_level(&self, level: &str) {
        self.log_threshold.store(log_rank(level), Ordering::Relaxed);
    }
    /// 记录一条 HUB 引擎核心日志（受当前日志级别阈值约束）。
    pub fn log_engine(
        &self,
        source: impl Into<String>,
        level: impl Into<String>,
        message: impl Into<String>,
    ) {
        let level = level.into();
        let rank = log_rank(&level);
        if rank == 5 || rank < self.log_threshold.load(Ordering::Relaxed) {
            return;
        }
        let timestamp_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX));
        let source = truncate_utf8(&source.into(), 128);
        let message = truncate_utf8(&message.into(), MAX_ENGINE_LOG_MESSAGE_BYTES);
        let mut buffer = self
            .engine_logs
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        buffer.next_seq = buffer.next_seq.saturating_add(1);
        let seq = buffer.next_seq;
        if buffer.entries.len() >= MAX_ENGINE_LOGS {
            buffer.entries.pop_front();
        }
        buffer.entries.push_back(EngineLogEntry {
            seq,
            timestamp_ms,
            level,
            source,
            message,
        });
    }
    /// 读取最近至多 `limit` 条引擎核心日志（按时间顺序）。
    #[must_use]
    pub fn engine_logs(&self, limit: usize) -> Vec<EngineLogEntry> {
        let buffer = self
            .engine_logs
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let take = limit.min(buffer.entries.len());
        buffer
            .entries
            .iter()
            .skip(buffer.entries.len().saturating_sub(take))
            .cloned()
            .collect()
    }
    pub fn record_log(
        &self,
        source_session: impl Into<String>,
        level: impl Into<String>,
        message: impl Into<String>,
    ) {
        let level = level.into();
        let rank = log_rank(&level);
        if rank == 5 || rank < self.log_threshold.load(Ordering::Relaxed) {
            return;
        }
        let source_session = source_session.into();
        let message = message.into();
        self.log_engine(source_session.clone(), level.clone(), message.clone());
        let _ = self.events.send(CoreEvent::Log {
            source_session,
            level,
            message,
        });
    }
    pub async fn sessions(&self) -> Vec<(String, String)> {
        self.sessions
            .read()
            .await
            .values()
            .map(|s| (s.id.clone(), s.tool_id.clone()))
            .collect()
    }
    pub async fn catalog_list(&self) -> Vec<(String, String, Option<String>)> {
        let sessions = self.sessions.read().await;
        let mut items = sessions
            .values()
            .flat_map(|session| {
                session
                    .capabilities
                    .values()
                    .map(|capability| (capability.name.clone(), capability.description.clone()))
            })
            .collect::<Vec<_>>();
        items.extend(
            self.installed_capabilities
                .read()
                .await
                .values()
                .map(|capability| (capability.name.clone(), capability.description.clone())),
        );
        items.sort_by(|left, right| left.0.cmp(&right.0));
        items.dedup_by(|left, right| left.0 == right.0);
        items
            .into_iter()
            .map(|(id, name)| (id, name, None))
            .collect()
    }
    /// 查询能力描述和输入输出 Schema。
    ///
    /// # Errors
    /// 能力既未安装也未注册时返回 `CAPABILITY_NOT_FOUND`。
    pub async fn catalog_describe(
        &self,
        capability: &str,
    ) -> Result<(String, Value, Value), RpcError> {
        let connected = self.sessions.read().await.values().find_map(|session| {
            session.capabilities.get(capability).map(|item| {
                (
                    item.description.clone(),
                    item.input_schema.clone(),
                    item.output_schema.clone(),
                )
            })
        });
        if let Some(found) = connected {
            return Ok(found);
        }
        self.installed_capabilities
            .read()
            .await
            .get(capability)
            .map(|item| {
                (
                    item.description.clone(),
                    item.input_schema.clone(),
                    item.output_schema.clone(),
                )
            })
            .ok_or_else(|| {
                RpcError::business(
                    ErrorCode::CapabilityNotFound,
                    "capability is not installed or registered",
                )
            })
    }
    /// 完成已认证会话的能力注册。
    ///
    /// # Errors
    /// Session ID 冲突或会话数据无效时返回协议错误。
    #[allow(clippy::too_many_arguments)]
    pub async fn connect_tool(
        &self,
        session_id: impl Into<String>,
        tool_id: impl Into<String>,
        capabilities: Vec<CapabilitySpec>,
        requires: HashSet<String>,
        publishes: HashSet<String>,
        subscribes: Vec<String>,
        max_concurrency: usize,
        endpoint: Arc<dyn ToolEndpoint>,
    ) -> Result<(), RpcError> {
        let id = session_id.into();
        let tool = tool_id.into();
        let mut sessions = self.sessions.write().await;
        if sessions.contains_key(&id) {
            return Err(RpcError::business(
                ErrorCode::InvalidParams,
                "session id already connected",
            ));
        }
        let caps = capabilities
            .into_iter()
            .map(|cap| (cap.name.clone(), cap))
            .collect();
        sessions.insert(
            id.clone(),
            Session {
                id: id.clone(),
                tool_id: tool.clone(),
                capabilities: caps,
                requires,
                publishes,
                subscribes,
                endpoint,
                semaphore: Arc::new(Semaphore::new(max_concurrency.max(1))),
                closed: CancellationToken::new(),
            },
        );
        drop(sessions);
        self.changed.notify_waiters();
        if tool != "com.hub.cli" {
            self.log_engine(&tool, "info", format!("session connected ({id})"));
        }
        let _ = self.events.send(CoreEvent::SessionConnected {
            session_id: id,
            tool_id: tool,
        });
        Ok(())
    }
    pub async fn disconnect_tool(&self, session_id: &str) {
        if let Some(session) = self.sessions.write().await.remove(session_id) {
            session.closed.cancel();
            self.changed.notify_waiters();
            if session.tool_id != "com.hub.cli" {
                self.log_engine(
                    &session.tool_id,
                    "info",
                    format!("session disconnected ({})", session.id),
                );
            }
            let _ = self.events.send(CoreEvent::SessionDisconnected {
                session_id: session.id,
                tool_id: session.tool_id,
            });
        }
    }
    /// 通过已连接会话发起受权限、Schema、中间件和超时控制的能力调用。
    ///
    /// # Errors
    /// 会话、权限、启动、取消、超时或输入输出 Schema 校验失败时返回业务错误。
    #[allow(clippy::bind_instead_of_map)]
    pub async fn invoke(
        &self,
        caller_session: &str,
        params: InvokeParams,
        cancellation: CancellationToken,
    ) -> Result<Value, RpcError> {
        self.invoke_inner(caller_session, params, cancellation, None, None)
            .await
    }
    /// 调用能力并将目标工具的进度转发给调用方连接。
    ///
    /// # Errors
    /// 会话、权限、启动、取消、超时或输入输出 Schema 校验失败时返回业务错误。
    pub async fn invoke_with_progress(
        &self,
        caller_session: &str,
        params: InvokeParams,
        cancellation: CancellationToken,
        forwarded_progress: FeedbackSender<ProgressParams>,
    ) -> Result<Value, RpcError> {
        self.invoke_inner(
            caller_session,
            params,
            cancellation,
            Some(forwarded_progress),
            None,
        )
        .await
    }
    pub(crate) async fn invoke_with_feedback(
        &self,
        caller_session: &str,
        params: InvokeParams,
        cancellation: CancellationToken,
        progress: FeedbackSender<ProgressParams>,
        logs: FeedbackSender<LogParams>,
    ) -> Result<Value, RpcError> {
        self.invoke_inner(
            caller_session,
            params,
            cancellation,
            Some(progress),
            Some(logs),
        )
        .await
    }
    #[allow(clippy::bind_instead_of_map, clippy::too_many_lines)]
    async fn invoke_inner(
        &self,
        caller_session: &str,
        params: InvokeParams,
        cancellation: CancellationToken,
        forwarded_progress: Option<FeedbackSender<ProgressParams>>,
        forwarded_logs: Option<FeedbackSender<LogParams>>,
    ) -> Result<Value, RpcError> {
        let start = Instant::now();
        // 每个已接收调用持有发送端，关闭时持久化订阅会等最后一条确认完成。
        let audit_sender = self.audit_sender.read().await.clone();
        let caller = self
            .sessions
            .read()
            .await
            .get(caller_session)
            .cloned()
            .ok_or_else(|| {
                RpcError::business(
                    ErrorCode::PermissionDenied,
                    "caller session is not connected",
                )
            })?;
        let target_tool = params
            .capability
            .rsplit_once('.')
            .map(|(prefix, _)| prefix)
            .ok_or_else(|| {
                RpcError::business(ErrorCode::CapabilityNotFound, "invalid capability name")
            })?
            .to_owned();
        let context = InvocationContext {
            caller_tool: caller.tool_id.clone(),
            caller_session: caller.id.clone(),
            target_tool: target_tool.clone(),
            capability: params.capability.clone(),
            input: params.input.clone(),
        };
        let result = async {
        if !caller.requires.contains(&params.capability) {
            return Err(RpcError::business(
                ErrorCode::PermissionDenied,
                "capability is not declared in caller requires",
            ));
        }
        for middleware in self.middleware.read().await.clone() {
            middleware.before_invoke(&context).await?;
        }
        let deadline = Duration::from_millis(params.timeout_ms.unwrap_or(300_000));
        let target = tokio::select! {
            target = self.wait_for_capability(&params.capability, &target_tool, deadline) => target?,
            () = cancellation.cancelled() => return Err(RpcError::business(ErrorCode::Cancelled, "call cancelled before routing")),
        };
        let spec = target.capabilities.get(&params.capability).ok_or_else(|| {
            RpcError::business(
                ErrorCode::CapabilityNotFound,
                "capability is not registered",
            )
        })?;
        validate_capability_input(&spec.input_schema, &params.input)?;
        let permit = tokio::select! {
            permit = tokio::time::timeout(deadline, target.semaphore.clone().acquire_owned()) => permit,
            () = cancellation.cancelled() => return Err(RpcError::business(ErrorCode::Cancelled, "queued call cancelled")),
        }
            .map_err(|_| RpcError::business(ErrorCode::Timeout, "queued call timed out"))?
            .map_err(|_| RpcError::business(ErrorCode::ToolUnavailable, "tool is shutting down"))?;
        let feedback_budget = forwarded_progress.as_ref().map_or_else(
            feedback::FeedbackBudget::new, |sender| sender.budget.clone());
        let (progress_tx, mut progress_rx) = feedback::channel::<ProgressParams>(feedback_budget.clone());
        let event_tx = self.events.clone();
        let session_id = target.id.clone();
        let relay = tokio::spawn(async move {
            while let Some(item) = progress_rx.recv().await {
                let params = item.value.clone();
                if let Some(forwarded_progress) = &forwarded_progress {
                    let _ = forwarded_progress.send_item(item);
                }
                let _ = event_tx.send(CoreEvent::Progress {
                    source_session: session_id.clone(),
                    params,
                });
            }
        });
        let child = cancellation.child_token();
        let target_closed = target.closed.clone();
        if let Some(runtime) = self.runtime.read().await.clone() {
            runtime.before_invoke(&target.tool_id).await;
        }
        let result = {
        let call =
            target
                .endpoint
                .invoke_with_logs(&params.capability, params.input, progress_tx, forwarded_logs, child.clone());
        tokio::pin!(call);
        tokio::select! {
            biased;
            result = &mut call => result,
            () = feedback_budget.failed.cancelled() => {
                child.cancel();
                let _ = tokio::time::timeout(Duration::from_secs(1), &mut call).await;
                Err(feedback_budget.error().expect("feedback limit failure"))
            },
            () = tokio::time::sleep(deadline) => {
                child.cancel();
                // 允许接入层发送带真实调用ID的tool.cancel；直接drop会跳过它的取消分支。
                let _ = tokio::time::timeout(Duration::from_secs(1), &mut call).await;
                Err(RpcError::business(ErrorCode::Timeout, "tool call timed out"))
            },
            () = cancellation.cancelled() => {
                child.cancel();
                let _ = tokio::time::timeout(Duration::from_secs(1), &mut call).await;
                let _ = tokio::time::timeout(Duration::from_secs(1), target.endpoint.cancel("caller_cancelled")).await;
                Err(RpcError::business(ErrorCode::Cancelled, "call cancelled"))
            },
            () = target_closed.cancelled() => { child.cancel(); Err(RpcError::business(ErrorCode::ToolCrashed, "target tool disconnected during call")) },
        }
        }; // 先释放仍持有progress_tx的调用future，再等待进度转发任务结束。
        if let Some(runtime) = self.runtime.read().await.clone() {
            runtime.after_invoke(&target.tool_id).await;
        }
        let _ = relay.await;
        drop(permit);
        feedback_budget.error().map_or(result, Err).and_then(|value| {
            validate_capability_output(&spec.output_schema, &value)?;
            Ok(value)
        })
        }.await;
        let result_code = result.as_ref().err().map(|e| e.code);
        let record = CallRecord {
            caller_session: caller.id,
            caller_tool: caller.tool_id,
            target_tool,
            capability: params.capability,
            elapsed: start.elapsed(),
            result_code,
        };
        if let Some(code) = record.result_code {
            self.log_engine(
                &record.target_tool,
                "warn",
                format!(
                    "call {} from {} failed (code={code}, elapsed={}ms)",
                    record.capability,
                    record.caller_tool,
                    record.elapsed.as_millis()
                ),
            );
        } else {
            self.log_engine(
                &record.target_tool,
                "info",
                format!(
                    "call {} from {} succeeded ({}ms)",
                    record.capability,
                    record.caller_tool,
                    record.elapsed.as_millis()
                ),
            );
        }
        let _ = self.events.send(CoreEvent::CallCompleted(record.clone()));
        if let Some(sender) = audit_sender {
            let (persisted, confirmation) = oneshot::channel();
            sender
                .send(CallAudit { record, persisted })
                .await
                .map_err(|_| {
                    RpcError::business(ErrorCode::InternalError, "call audit subscriber closed")
                })?;
            confirmation
                .await
                .map_err(|_| {
                    RpcError::business(ErrorCode::InternalError, "call audit acknowledgement lost")
                })?
                .map_err(|error| {
                    RpcError::business(
                        ErrorCode::InternalError,
                        format!("call record persistence failed: {error}"),
                    )
                })?;
        }
        result
    }
    /// 显式请求runtime启动工具并等待真实会话注册；不试调能力或伪造在线。
    /// # Errors
    /// 未安装、attached未连接、runtime失败或15秒未就绪时返回业务错误。
    pub async fn start_tool(&self, tool_id: &str) -> Result<(), RpcError> {
        self.start_tool_with_budget(tool_id, Duration::from_secs(15))
            .await
    }
    async fn start_tool_with_budget(
        &self,
        tool_id: &str,
        budget: Duration,
    ) -> Result<(), RpcError> {
        if tool_id.is_empty()
            || tool_id.len() > 200
            || tool_id.starts_with('-')
            || tool_id.contains("..")
            || !tool_id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
        {
            return Err(RpcError::business(
                ErrorCode::InvalidParams,
                "invalid tool ID",
            ));
        }
        let mode = self
            .manifests
            .read()
            .await
            .get(tool_id)
            .map(|manifest| manifest.runtime.mode)
            .ok_or_else(|| RpcError::business(ErrorCode::ToolNotFound, "tool is not installed"))?;
        let ready = async {
            // 先建立Notify等待点，避免注册发生在检查与await之间被丢掉。
            let changed = self.changed.notified();
            tokio::pin!(changed);
            changed.as_mut().enable();
            if self
                .sessions
                .read()
                .await
                .values()
                .any(|session| session.tool_id == tool_id)
            {
                return Ok(());
            }
            if mode == hub_protocol::RunMode::Attached {
                return Err(RpcError::business(
                    ErrorCode::ToolUnavailable,
                    "attached tool must connect from its host",
                ));
            }
            let runtime = self.runtime.read().await.clone().ok_or_else(|| {
                RpcError::business(ErrorCode::ToolUnavailable, "runtime is unavailable")
            })?;
            runtime.ensure_running(tool_id).await?;
            loop {
                if self
                    .sessions
                    .read()
                    .await
                    .values()
                    .any(|session| session.tool_id == tool_id)
                {
                    return Ok(());
                }
                changed.as_mut().await;
                changed.set(self.changed.notified());
                changed.as_mut().enable();
            }
        };
        tokio::time::timeout(budget, ready).await.map_err(|_| {
            RpcError::business(
                ErrorCode::ToolStartFailed,
                "tool did not register before startup deadline",
            )
        })?
    }
    async fn wait_for_capability(
        &self,
        capability: &str,
        tool_id: &str,
        timeout: Duration,
    ) -> Result<Session, RpcError> {
        let wait = async {
            loop {
                let notified = self.changed.notified();
                tokio::pin!(notified);
                if let Some(session) = self
                    .sessions
                    .read()
                    .await
                    .values()
                    .find(|s| s.tool_id == tool_id && s.capabilities.contains_key(capability))
                    .cloned()
                {
                    return Ok(session);
                }
                let runtime = self.runtime.read().await.clone();
                if let Some(runtime) = runtime {
                    runtime.ensure_running(tool_id).await?;
                } else {
                    return Err(RpcError::business(
                        ErrorCode::ToolNotFound,
                        "target tool is not connected",
                    ));
                }
                notified.await;
            }
        };
        tokio::time::timeout(timeout, wait).await.map_err(|_| {
            RpcError::business(
                ErrorCode::ToolStartFailed,
                "runtime did not register tool before timeout",
            )
        })?
    }
    /// 发布清单中声明的事件主题。
    ///
    /// # Errors
    /// 发布者未连接或未声明该主题时返回权限错误。
    pub async fn publish_event(
        &self,
        session_id: &str,
        topic: &str,
        data: Value,
    ) -> Result<(), RpcError> {
        let sessions = self.sessions.read().await;
        let publisher = sessions.get(session_id).ok_or_else(|| {
            RpcError::business(
                ErrorCode::PermissionDenied,
                "publisher session is not connected",
            )
        })?;
        if !publisher.publishes.contains(topic) {
            return Err(RpcError::business(
                ErrorCode::PermissionDenied,
                "event topic is not declared in manifest",
            ));
        }
        let event = EventParams {
            topic: topic.to_owned(),
            publisher: publisher.tool_id.clone(),
            data,
        };
        let allowed = sessions.values().any(|s| {
            s.subscribes
                .iter()
                .any(|pattern| topic_matches(pattern, topic))
        });
        if allowed {
            let _ = self.events.send(CoreEvent::PublishedEvent(event));
        }
        Ok(())
    }
    /// 为清单已订阅的主题建立过滤后的事件流。
    ///
    /// # Errors
    /// 会话未连接或没有声明匹配订阅主题时返回权限错误。
    pub async fn subscribe_events(
        &self,
        session_id: &str,
        pattern: &str,
    ) -> Result<TopicSubscription, RpcError> {
        let sessions = self.sessions.read().await;
        let session = sessions.get(session_id).ok_or_else(|| {
            RpcError::business(
                ErrorCode::PermissionDenied,
                "subscriber session is not connected",
            )
        })?;
        if !session
            .subscribes
            .iter()
            .any(|declared| declared == pattern || declared == "*")
        {
            return Err(RpcError::business(
                ErrorCode::PermissionDenied,
                "event topic is not declared in manifest",
            ));
        }
        let subscribers = self
            .topic_counts
            .write()
            .await
            .entry(pattern.into())
            .or_default()
            .clone();
        let receiver = self.events.subscribe();
        subscribers.fetch_add(1, Ordering::SeqCst);
        Ok(TopicSubscription {
            pattern: pattern.to_owned(),
            receiver,
            subscribers,
        })
    }
}

/// 匹配精确主题或末尾星号前缀订阅。
#[must_use]
pub fn topic_matches(pattern: &str, topic: &str) -> bool {
    if pattern == "*" {
        true
    } else if let Some(prefix) = pattern.strip_suffix(".*") {
        topic.starts_with(prefix) && topic.as_bytes().get(prefix.len()) == Some(&b'.')
    } else {
        pattern == topic
    }
}

/// 基于指数退避计算外部插件崩溃后的重启间隔，最大 60 秒。
#[must_use]
pub fn restart_delay(attempt: u32) -> Duration {
    Duration::from_secs(1_u64.checked_shl(attempt.min(6)).unwrap_or(60).min(60))
}

/// 监控外部插件进程，在退出后按指数退避重启，直到收到取消信号。
///
/// # Errors
/// 子进程无法创建或等待失败时返回 IO 错误。
pub async fn supervise_process(
    command: &mut Command,
    shutdown: CancellationToken,
    restarted: mpsc::UnboundedSender<u32>,
) -> Result<(), std::io::Error> {
    let mut attempt = 0_u32;
    loop {
        let mut child = command.spawn()?;
        tokio::select! {
            () = shutdown.cancelled() => { child.kill().await?; return Ok(()); }
            status = child.wait() => {
                status?;
                if shutdown.is_cancelled() { return Ok(()); }
                attempt = attempt.saturating_add(1);
                let _ = restarted.send(attempt);
                tokio::select! { () = shutdown.cancelled() => return Ok(()), () = tokio::time::sleep(restart_delay(attempt)) => {} }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tokio::sync::Notify;

    struct Echo;
    #[async_trait]
    impl ToolEndpoint for Echo {
        async fn invoke(
            &self,
            _capability: &str,
            input: Value,
            progress: crate::FeedbackSender<ProgressParams>,
            _cancel: CancellationToken,
        ) -> Result<Value, RpcError> {
            let _ = progress.send(ProgressParams {
                invocation_id: "i".into(),
                progress: 0.5,
                message: Some("half".into()),
            });
            Ok(input)
        }
    }
    struct DenyMiddleware;
    #[async_trait]
    impl Plugin for DenyMiddleware {
        fn metadata(&self) -> PluginMetadata {
            PluginMetadata {
                id: "deny".into(),
                version: "1.0.0".into(),
                dependencies: vec![],
            }
        }
    }
    #[async_trait]
    impl Middleware for DenyMiddleware {
        async fn before_invoke(&self, _context: &InvocationContext) -> Result<(), RpcError> {
            Err(RpcError::business(
                ErrorCode::PermissionDenied,
                "denied by test middleware",
            ))
        }
    }
    struct CountEndpoint(AtomicUsize);
    #[async_trait]
    impl ToolEndpoint for CountEndpoint {
        async fn invoke(
            &self,
            _capability: &str,
            input: Value,
            _progress: crate::FeedbackSender<ProgressParams>,
            _cancellation: CancellationToken,
        ) -> Result<Value, RpcError> {
            self.0.fetch_add(1, Ordering::SeqCst);
            Ok(input)
        }
    }
    fn spec() -> CapabilitySpec {
        CapabilitySpec {
            name: "com.example.b.echo".into(),
            description: "echo".into(),
            input_schema: serde_json::json!({"type":"object"}),
            output_schema: serde_json::json!({"type":"object"}),
            streaming: true,
            timeout: Duration::from_secs(2),
        }
    }
    struct ProbePlugin {
        meta: PluginMetadata,
        events: Arc<std::sync::Mutex<Vec<String>>>,
    }
    #[async_trait]
    impl Plugin for ProbePlugin {
        fn metadata(&self) -> PluginMetadata {
            self.meta.clone()
        }
        async fn initialize(&self) -> Result<(), String> {
            self.events
                .lock()
                .unwrap()
                .push(format!("init:{}", self.meta.id));
            Ok(())
        }
        async fn start(&self) -> Result<(), String> {
            self.events
                .lock()
                .unwrap()
                .push(format!("start:{}", self.meta.id));
            Ok(())
        }
        async fn stop(&self) -> Result<(), String> {
            self.events
                .lock()
                .unwrap()
                .push(format!("stop:{}", self.meta.id));
            Ok(())
        }
    }

    #[tokio::test]
    async fn plugin_host_starts_by_dependencies_and_stops_in_reverse() {
        let host = PluginHost::default();
        let events = Arc::new(std::sync::Mutex::new(Vec::new()));
        host.register(Arc::new(ProbePlugin {
            meta: PluginMetadata {
                id: "second".into(),
                version: "1".into(),
                dependencies: vec!["first".into()],
            },
            events: events.clone(),
        }))
        .await
        .unwrap();
        host.register(Arc::new(ProbePlugin {
            meta: PluginMetadata {
                id: "first".into(),
                version: "1".into(),
                dependencies: vec![],
            },
            events: events.clone(),
        }))
        .await
        .unwrap();
        host.start_all().await;
        assert_eq!(
            &events.lock().unwrap()[..4],
            ["init:first", "start:first", "init:second", "start:second"]
        );
        host.stop_all().await;
        assert_eq!(&events.lock().unwrap()[4..], ["stop:second", "stop:first"]);
    }

    struct InitFailurePlugin(PluginMetadata);
    #[async_trait]
    impl Plugin for InitFailurePlugin {
        fn metadata(&self) -> PluginMetadata {
            self.0.clone()
        }
        async fn initialize(&self) -> Result<(), String> {
            Err("fixture initialization failure".into())
        }
    }

    #[tokio::test]
    async fn plugin_initialization_failure_is_isolated_from_independent_plugins() {
        let host = PluginHost::default();
        let events = Arc::new(std::sync::Mutex::new(Vec::new()));
        host.register(Arc::new(InitFailurePlugin(PluginMetadata {
            id: "broken".into(),
            version: "1".into(),
            dependencies: vec![],
        })))
        .await
        .unwrap();
        host.register(Arc::new(ProbePlugin {
            meta: PluginMetadata {
                id: "independent".into(),
                version: "1".into(),
                dependencies: vec![],
            },
            events: events.clone(),
        }))
        .await
        .unwrap();
        host.register(Arc::new(ProbePlugin {
            meta: PluginMetadata {
                id: "dependent".into(),
                version: "1".into(),
                dependencies: vec!["broken".into()],
            },
            events: events.clone(),
        }))
        .await
        .unwrap();

        host.start_all().await;
        let statuses = host.statuses().await;
        assert!(statuses.iter().any(|status| {
            status.id == "broken"
                && status.phase == PluginPhase::Failed("fixture initialization failure".into())
        }));
        assert!(statuses.iter().any(|status| {
            status.id == "dependent"
                && status.phase == PluginPhase::Failed("依赖插件未能初始化".into())
        }));
        assert!(
            statuses.iter().any(|status| {
                status.id == "independent" && status.phase == PluginPhase::Running
            })
        );
        assert_eq!(
            &events.lock().unwrap()[..2],
            ["init:independent", "start:independent"]
        );
    }
    fn params() -> InvokeParams {
        InvokeParams {
            capability: "com.example.b.echo".into(),
            input: serde_json::json!({"ok":true}),
            timeout_ms: Some(2000),
        }
    }

    #[tokio::test]
    async fn route_validates_requires_forwards_progress_and_records_call() {
        let core = HubCore::default();
        let mut events = core.subscribe();
        core.connect_tool(
            "a-session",
            "com.example.a",
            vec![],
            HashSet::from(["com.example.b.echo".into()]),
            HashSet::new(),
            vec![],
            2,
            Arc::new(Echo),
        )
        .await
        .unwrap();
        core.connect_tool(
            "b-session",
            "com.example.b",
            vec![spec()],
            HashSet::new(),
            HashSet::new(),
            vec![],
            2,
            Arc::new(Echo),
        )
        .await
        .unwrap();
        let result = core
            .invoke("a-session", params(), CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(result["ok"], true);
        assert!(matches!(
            events.recv().await.unwrap(),
            CoreEvent::SessionConnected { .. }
        ));
        let mut found_progress = false;
        let mut found_record = false;
        for _ in 0..4 {
            if let Ok(event) = events.recv().await {
                match event {
                    CoreEvent::Progress { .. } => found_progress = true,
                    CoreEvent::CallCompleted(r) => found_record = r.result_code.is_none(),
                    _ => {}
                }
                if found_progress && found_record {
                    break;
                }
            }
        }
        assert!(found_progress && found_record);
    }

    #[tokio::test]
    async fn missing_requires_is_denied_before_target_receives_call() {
        let core = HubCore::default();
        core.connect_tool(
            "a",
            "com.example.a",
            vec![],
            HashSet::new(),
            HashSet::new(),
            vec![],
            1,
            Arc::new(Echo),
        )
        .await
        .unwrap();
        let error = core
            .invoke("a", params(), CancellationToken::new())
            .await
            .unwrap_err();
        assert_eq!(error.code, ErrorCode::PermissionDenied as i32);
    }

    #[tokio::test]
    async fn middleware_denial_prevents_target_invocation() {
        let core = HubCore::default();
        let endpoint = Arc::new(CountEndpoint(AtomicUsize::new(0)));
        core.connect_tool(
            "a",
            "com.example.a",
            vec![],
            HashSet::from(["com.example.b.echo".into()]),
            HashSet::new(),
            vec![],
            1,
            Arc::new(Echo),
        )
        .await
        .unwrap();
        core.connect_tool(
            "b",
            "com.example.b",
            vec![spec()],
            HashSet::new(),
            HashSet::new(),
            vec![],
            1,
            endpoint.clone(),
        )
        .await
        .unwrap();
        core.add_middleware(Arc::new(DenyMiddleware)).await;
        assert_eq!(
            core.invoke("a", params(), CancellationToken::new())
                .await
                .unwrap_err()
                .code,
            ErrorCode::PermissionDenied as i32
        );
        assert_eq!(endpoint.0.load(Ordering::SeqCst), 0);
    }

    struct FakeRuntime {
        calls: AtomicUsize,
        notify: Arc<Notify>,
    }
    #[async_trait]
    impl Plugin for FakeRuntime {
        fn metadata(&self) -> PluginMetadata {
            PluginMetadata {
                id: "fake-runtime".into(),
                version: "1".into(),
                dependencies: vec![],
            }
        }
    }
    #[async_trait]
    impl Runtime for FakeRuntime {
        async fn ensure_running(&self, _: &str) -> Result<(), RpcError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            self.notify.notify_waiters();
            Ok(())
        }
    }
    #[tokio::test]
    async fn runtime_launch_is_requested_and_timeout_is_reported() {
        let core = HubCore::default();
        core.connect_tool(
            "a",
            "com.example.a",
            vec![],
            HashSet::from(["com.example.b.echo".into()]),
            HashSet::new(),
            vec![],
            1,
            Arc::new(Echo),
        )
        .await
        .unwrap();
        let runtime = Arc::new(FakeRuntime {
            calls: AtomicUsize::new(0),
            notify: Arc::new(Notify::new()),
        });
        core.set_runtime(runtime.clone()).await;
        let error = core
            .invoke("a", params(), CancellationToken::new())
            .await
            .unwrap_err();
        assert_eq!(error.code, ErrorCode::ToolStartFailed as i32);
        assert!(runtime.calls.load(Ordering::SeqCst) > 0);
    }

    struct ConnectingRuntime {
        core: std::sync::Weak<HubCore>,
        launched: AtomicUsize,
    }
    #[async_trait]
    impl Plugin for ConnectingRuntime {
        fn metadata(&self) -> PluginMetadata {
            PluginMetadata {
                id: "connecting-runtime".into(),
                version: "1".into(),
                dependencies: vec![],
            }
        }
    }
    #[async_trait]
    impl Runtime for ConnectingRuntime {
        async fn ensure_running(&self, _tool_id: &str) -> Result<(), RpcError> {
            if self.launched.fetch_add(1, Ordering::SeqCst) == 0 {
                let core = self.core.upgrade().ok_or_else(|| {
                    RpcError::business(ErrorCode::InternalError, "test core dropped")
                })?;
                tokio::spawn(async move {
                    core.connect_tool(
                        "lazy",
                        "com.example.b",
                        vec![spec()],
                        HashSet::new(),
                        HashSet::new(),
                        vec![],
                        1,
                        Arc::new(Echo),
                    )
                    .await
                    .unwrap();
                });
            }
            Ok(())
        }
    }

    #[tokio::test]
    async fn runtime_launch_registers_target_and_call_succeeds() {
        let core = Arc::new(HubCore::default());
        core.connect_tool(
            "a",
            "com.example.a",
            vec![],
            HashSet::from(["com.example.b.echo".into()]),
            HashSet::new(),
            vec![],
            1,
            Arc::new(Echo),
        )
        .await
        .unwrap();
        core.set_runtime(Arc::new(ConnectingRuntime {
            core: Arc::downgrade(&core),
            launched: AtomicUsize::new(0),
        }))
        .await;
        let result = core
            .invoke("a", params(), CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(result["ok"], true);
    }
    fn start_manifest(mode: hub_protocol::RunMode) -> ToolManifest {
        let mut manifest: ToolManifest = serde_json::from_value(serde_json::json!({
            "tool":{"id":"com.example.b","name":"B","version":"1.0.0"},
            "runtime":{"kind":"exe","entry":"provider","mode":"daemon"}
        }))
        .unwrap();
        manifest.runtime.mode = mode;
        manifest
    }
    #[tokio::test]
    async fn explicit_start_registers_without_invoking_and_reuses_live_session() {
        let core = Arc::new(HubCore::default());
        core.add_tool_manifest(start_manifest(hub_protocol::RunMode::Daemon))
            .await;
        let runtime = Arc::new(ConnectingRuntime {
            core: Arc::downgrade(&core),
            launched: AtomicUsize::new(0),
        });
        core.set_runtime(runtime.clone()).await;
        let (audit, mut records) = mpsc::channel(1);
        core.set_call_audit(Some(audit)).await;
        core.start_tool("com.example.b").await.unwrap();
        core.start_tool("com.example.b").await.unwrap();
        assert_eq!(runtime.launched.load(Ordering::SeqCst), 1);
        assert!(records.try_recv().is_err());
        assert_eq!(core.sessions().await.len(), 1);
    }
    #[tokio::test]
    async fn explicit_start_rejects_missing_attached_and_unregistered_runtime() {
        let core = HubCore::default();
        let runtime = Arc::new(FakeRuntime {
            calls: AtomicUsize::new(0),
            notify: Arc::new(Notify::new()),
        });
        core.set_runtime(runtime.clone()).await;
        assert_eq!(
            core.start_tool("missing").await.unwrap_err().code,
            ErrorCode::ToolNotFound as i32
        );
        assert_eq!(
            core.start_tool("../outside").await.unwrap_err().code,
            ErrorCode::InvalidParams as i32
        );
        core.add_tool_manifest(start_manifest(hub_protocol::RunMode::Attached))
            .await;
        assert_eq!(
            core.start_tool("com.example.b").await.unwrap_err().code,
            ErrorCode::ToolUnavailable as i32
        );
        assert_eq!(runtime.calls.load(Ordering::SeqCst), 0);
        core.add_tool_manifest(start_manifest(hub_protocol::RunMode::Daemon))
            .await;
        assert_eq!(
            core.start_tool_with_budget("com.example.b", Duration::from_millis(1))
                .await
                .unwrap_err()
                .code,
            ErrorCode::ToolStartFailed as i32
        );
        assert_eq!(runtime.calls.load(Ordering::SeqCst), 1);
        assert!(core.sessions().await.is_empty());
    }

    struct SlowEndpoint {
        started: Option<Arc<Notify>>,
    }
    #[async_trait]
    impl ToolEndpoint for SlowEndpoint {
        async fn invoke(
            &self,
            _capability: &str,
            input: Value,
            _progress: crate::FeedbackSender<ProgressParams>,
            cancellation: CancellationToken,
        ) -> Result<Value, RpcError> {
            if let Some(started) = &self.started {
                started.notify_one();
            }
            tokio::select! {
                () = cancellation.cancelled() => Err(RpcError::business(ErrorCode::Cancelled, "cancelled")),
                () = tokio::time::sleep(Duration::from_secs(30)) => Ok(input),
            }
        }
    }
    async fn connect_pair(core: &HubCore, target: Arc<dyn ToolEndpoint>) {
        core.connect_tool(
            "a",
            "com.example.a",
            vec![],
            HashSet::from(["com.example.b.echo".into()]),
            HashSet::new(),
            vec![],
            1,
            Arc::new(Echo),
        )
        .await
        .unwrap();
        core.connect_tool(
            "b",
            "com.example.b",
            vec![spec()],
            HashSet::new(),
            HashSet::new(),
            vec![],
            1,
            target,
        )
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn invocation_timeout_and_caller_cancel_return_distinct_codes() {
        let core = HubCore::default();
        connect_pair(&core, Arc::new(SlowEndpoint { started: None })).await;
        let mut short = params();
        short.timeout_ms = Some(20);
        let timed_out = core
            .invoke("a", short, CancellationToken::new())
            .await
            .unwrap_err();
        assert_eq!(timed_out.code, ErrorCode::Timeout as i32);

        let core = Arc::new(HubCore::default());
        connect_pair(&core, Arc::new(SlowEndpoint { started: None })).await;
        let cancellation = CancellationToken::new();
        let task_token = cancellation.clone();
        let task_core = core.clone();
        let task = tokio::spawn(async move { task_core.invoke("a", params(), task_token).await });
        tokio::time::sleep(Duration::from_millis(20)).await;
        cancellation.cancel();
        let cancelled = task.await.unwrap().unwrap_err();
        assert_eq!(cancelled.code, ErrorCode::Cancelled as i32);
    }

    struct UncooperativeEndpoint;
    #[async_trait]
    impl ToolEndpoint for UncooperativeEndpoint {
        async fn invoke(
            &self,
            _capability: &str,
            _input: Value,
            progress: crate::FeedbackSender<ProgressParams>,
            _cancellation: CancellationToken,
        ) -> Result<Value, RpcError> {
            std::future::pending::<()>().await;
            drop(progress);
            unreachable!()
        }
        async fn cancel(&self, _invocation_id: &str) {
            std::future::pending::<()>().await;
        }
    }

    #[tokio::test]
    async fn uncooperative_endpoint_cannot_hold_timeout_or_cancel_open() {
        let core = HubCore::default();
        connect_pair(&core, Arc::new(UncooperativeEndpoint)).await;
        let mut short = params();
        short.timeout_ms = Some(10);
        let result = tokio::time::timeout(
            Duration::from_secs(3),
            core.invoke("a", short, CancellationToken::new()),
        )
        .await
        .expect("progress sender must be dropped after cancellation grace");
        assert_eq!(result.unwrap_err().code, ErrorCode::Timeout as i32);

        let cancellation = CancellationToken::new();
        let cancel = cancellation.clone();
        let invocation = core.invoke("a", params(), cancellation);
        let ((), result) = tokio::join!(
            async {
                tokio::time::sleep(Duration::from_millis(10)).await;
                cancel.cancel();
            },
            tokio::time::timeout(Duration::from_secs(4), invocation)
        );
        assert_eq!(
            result
                .expect("cancel hook must be bounded")
                .unwrap_err()
                .code,
            ErrorCode::Cancelled as i32
        );
    }

    #[tokio::test]
    async fn disconnecting_target_fails_pending_call_as_crashed() {
        let core = Arc::new(HubCore::default());
        let started = Arc::new(Notify::new());
        connect_pair(
            &core,
            Arc::new(SlowEndpoint {
                started: Some(started.clone()),
            }),
        )
        .await;
        let task_core = core.clone();
        let task = tokio::spawn(async move {
            task_core
                .invoke("a", params(), CancellationToken::new())
                .await
        });
        started.notified().await;
        core.disconnect_tool("b").await;
        assert_eq!(
            task.await.unwrap().unwrap_err().code,
            ErrorCode::ToolCrashed as i32
        );
    }

    struct LimitedEndpoint {
        active: AtomicUsize,
        max_active: AtomicUsize,
        calls: AtomicUsize,
        first_started: Notify,
    }
    #[async_trait]
    impl ToolEndpoint for LimitedEndpoint {
        async fn invoke(
            &self,
            _capability: &str,
            input: Value,
            _progress: crate::FeedbackSender<ProgressParams>,
            _cancellation: CancellationToken,
        ) -> Result<Value, RpcError> {
            let active = self.active.fetch_add(1, Ordering::SeqCst) + 1;
            self.max_active.fetch_max(active, Ordering::SeqCst);
            if self.calls.fetch_add(1, Ordering::SeqCst) == 0 {
                self.first_started.notify_one();
            }
            tokio::time::sleep(Duration::from_millis(80)).await;
            self.active.fetch_sub(1, Ordering::SeqCst);
            Ok(input)
        }
    }

    #[tokio::test]
    async fn per_tool_concurrency_limit_queues_calls_until_a_slot_is_free() {
        let core = Arc::new(HubCore::default());
        let endpoint = Arc::new(LimitedEndpoint {
            active: AtomicUsize::new(0),
            max_active: AtomicUsize::new(0),
            calls: AtomicUsize::new(0),
            first_started: Notify::new(),
        });
        for session in ["caller-one", "caller-two"] {
            core.connect_tool(
                session,
                "com.example.caller",
                vec![],
                HashSet::from(["com.example.b.echo".into()]),
                HashSet::new(),
                vec![],
                1,
                Arc::new(Echo),
            )
            .await
            .unwrap();
        }
        core.connect_tool(
            "target",
            "com.example.b",
            vec![spec()],
            HashSet::new(),
            HashSet::new(),
            vec![],
            1,
            endpoint.clone(),
        )
        .await
        .unwrap();

        let first_core = core.clone();
        let first = tokio::spawn(async move {
            first_core
                .invoke("caller-one", params(), CancellationToken::new())
                .await
        });
        tokio::time::timeout(Duration::from_secs(1), endpoint.first_started.notified())
            .await
            .expect("首个调用未启动");
        let second_core = core.clone();
        let second = tokio::spawn(async move {
            second_core
                .invoke("caller-two", params(), CancellationToken::new())
                .await
        });
        tokio::time::sleep(Duration::from_millis(20)).await;
        assert_eq!(endpoint.calls.load(Ordering::SeqCst), 1);
        first.await.unwrap().unwrap();
        second.await.unwrap().unwrap();
        assert_eq!(endpoint.calls.load(Ordering::SeqCst), 2);
        assert_eq!(endpoint.max_active.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn event_stream_only_accepts_manifest_subscriptions() {
        let core = HubCore::default();
        core.connect_tool(
            "pub",
            "com.example.publisher",
            vec![],
            HashSet::new(),
            HashSet::from(["com.example.ready".into()]),
            vec![],
            1,
            Arc::new(Echo),
        )
        .await
        .unwrap();
        core.connect_tool(
            "sub",
            "com.example.subscriber",
            vec![],
            HashSet::new(),
            HashSet::new(),
            vec!["com.example.*".into()],
            1,
            Arc::new(Echo),
        )
        .await
        .unwrap();
        assert_eq!(
            core.subscribe_events("sub", "wrong.*")
                .await
                .unwrap_err()
                .code,
            ErrorCode::PermissionDenied as i32
        );
        let mut events = core.subscribe_events("sub", "com.example.*").await.unwrap();
        core.publish_event(
            "pub",
            "com.example.ready",
            serde_json::json!({"ready":true}),
        )
        .await
        .unwrap();
        assert_eq!(events.recv().await.unwrap().topic, "com.example.ready");
    }

    #[test]
    fn process_child_fixture() {}

    #[tokio::test]
    async fn external_plugin_process_restarts_after_exit() {
        use std::process::Stdio;
        let mut command = Command::new(std::env::current_exe().unwrap());
        command
            .args(["--exact", "tests::process_child_fixture", "--nocapture"])
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let shutdown = CancellationToken::new();
        let task_shutdown = shutdown.clone();
        let (tx, mut rx) = mpsc::unbounded_channel();
        let task = tokio::spawn(async move {
            supervise_process(&mut command, task_shutdown, tx)
                .await
                .unwrap();
        });
        assert_eq!(
            tokio::time::timeout(Duration::from_secs(8), rx.recv())
                .await
                .unwrap()
                .unwrap(),
            1
        );
        assert_eq!(
            tokio::time::timeout(Duration::from_secs(8), rx.recv())
                .await
                .unwrap()
                .unwrap(),
            2
        );
        shutdown.cancel();
        task.await.unwrap();
    }

    #[test]
    fn wildcard_matches_only_topic_prefix_boundaries() {
        assert!(topic_matches("a.*", "a.b"));
        assert!(!topic_matches("a.*", "ab.c"));
        assert!(!topic_matches("a.*", "a"));
        assert!(topic_matches("*", "any.topic"));
    }
    #[test]
    fn restart_backoff_is_bounded() {
        assert_eq!(restart_delay(0), Duration::from_secs(1));
        assert_eq!(restart_delay(20), Duration::from_secs(60));
    }
    #[tokio::test]
    async fn installed_catalog_is_available_without_a_running_provider() {
        let core = HubCore::default();
        core.add_installed_capabilities(vec![spec()]).await;
        assert_eq!(core.catalog_list().await.len(), 1);
        assert_eq!(
            core.catalog_describe("com.example.b.echo").await.unwrap().1,
            serde_json::json!({"type":"object"})
        );
        assert!(core.sessions().await.is_empty());
    }
    #[test]
    fn configured_log_threshold_filters_core_events() {
        let core = HubCore::default();
        let mut events = core.subscribe();
        core.record_log("tool", "debug", "hidden");
        assert!(events.try_recv().is_err());
        core.record_log("tool", "info", "visible");
        assert!(
            matches!(events.try_recv().unwrap(),CoreEvent::Log{message,..} if message=="visible")
        );
        core.set_log_level("off");
        core.record_log("tool", "error", "hidden");
        assert!(events.try_recv().is_err());
    }
    #[test]
    fn engine_log_ring_buffer_respects_threshold_and_bounds() {
        let core = HubCore::default();
        core.log_engine("hubd", "debug", "ignored-below-info");
        assert!(core.engine_logs(10).is_empty());

        for index in 0..520 {
            core.log_engine("hubd", "info", format!("entry-{index}"));
        }
        let all = core.engine_logs(1000);
        assert_eq!(all.len(), MAX_ENGINE_LOGS);
        assert_eq!(all.first().unwrap().message, "entry-8");
        assert_eq!(all.last().unwrap().message, "entry-519");

        let recent = core.engine_logs(3);
        assert_eq!(recent.len(), 3);
        assert_eq!(recent[0].message, "entry-517");
        assert_eq!(recent[2].message, "entry-519");
    }
}
