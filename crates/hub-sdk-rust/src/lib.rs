//! HUB Rust SDK：共享协议、并发调用、能力处理、TCP/stdio 与端点重连。
mod discovery;
mod feedback;
mod writer;

pub use discovery::{EndpointInfo, endpoint_file_from_env};
pub use hub_protocol;
use hub_protocol::{
    CapabilityDescriptor, ErrorCode, ErrorResponse, EventParams, HelloParams, HelloResult,
    InvokeParams, InvokeResult, LogParams, Message, ProgressParams, ProtocolVersion,
    RegisterParams, Request, RequestId, Response, RpcError, ToolInvokeParams, read_frame,
    write_frame,
};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    future::Future,
    pin::Pin,
    sync::{
        Arc, Mutex as StdMutex, Weak,
        atomic::{AtomicI64, Ordering},
    },
    time::Duration,
};
use thiserror::Error;
use tokio::{
    io::{AsyncRead, AsyncWrite, BufReader},
    sync::{Mutex, oneshot, watch},
};

/// 默认最大 JSON 帧字节数。
pub const DEFAULT_MAX_FRAME_BYTES: usize = 8 * 1024 * 1024;
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);
type Reader = BufReader<Box<dyn AsyncRead + Send + Unpin>>;
use writer::{Writer, make_writer};
type HandlerFuture = Pin<Box<dyn Future<Output = Result<Value, RpcError>> + Send>>;
type Handler = Arc<dyn Fn(Value, InvocationContext) -> HandlerFuture + Send + Sync>;
/// 调用方接收的进度回调；与同调用日志/结果保持线序，回调应快速返回。
pub type ProgressCallback = Arc<dyn Fn(ProgressParams) + Send + Sync>;
/// 调用方接收的日志回调；与同调用进度共享有界顺序队列，不在共享读循环执行。
pub type LogCallback = Arc<dyn Fn(LogParams) + Send + Sync>;
type EventCallback = Arc<dyn Fn(EventParams) + Send + Sync>;

/// SDK 错误；远端错误完整保留原始代码和详情。
#[derive(Debug, Error)]
pub enum SdkError {
    /// 底层 I/O 失败。
    #[error("HUB IO error: {0}")]
    Io(#[from] std::io::Error),
    /// 远端业务错误。
    #[error("HUB RPC error {code}: {message}")]
    Rpc {
        /// 原始错误码。
        code: i32,
        /// 错误说明。
        message: String,
        /// 可选详情。
        data: Option<Value>,
    },
    /// 协议格式错误。
    #[error("invalid HUB protocol message: {0}")]
    Protocol(String),
    /// 本地超时。
    #[error("HUB operation timed out")]
    Timeout,
    /// 调用已取消。
    #[error("HUB operation cancelled")]
    Cancelled,
    /// 连接关闭或正在重连。
    #[error("HUB connection is unavailable")]
    Disconnected,
}
impl From<RpcError> for SdkError {
    fn from(error: RpcError) -> Self {
        Self::Rpc {
            code: error.code,
            message: error.message,
            data: error.data,
        }
    }
}

/// 可克隆的协作式取消信号。
#[derive(Clone, Debug)]
pub struct Cancellation(watch::Sender<bool>);
impl Default for Cancellation {
    fn default() -> Self {
        Self(watch::channel(false).0)
    }
}
impl Cancellation {
    /// 取消等待或能力处理任务。
    pub fn cancel(&self) {
        self.0.send_replace(true);
    }
    /// 是否已取消。
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        *self.0.borrow()
    }
    /// 等待取消。
    pub async fn cancelled(&self) {
        let mut receiver = self.0.subscribe();
        while !*receiver.borrow_and_update() {
            if receiver.changed().await.is_err() {
                break;
            }
        }
    }
}

/// 一次能力调用的上下文，绑定原始连接以隔离重连前后的任务。
#[derive(Clone)]
pub struct InvocationContext {
    /// HUB 分配的调用标识。
    pub invocation_id: String,
    /// 对端取消或断线时置位。
    pub cancellation: Cancellation,
    writer: Writer,
    limit: usize,
}
impl InvocationContext {
    /// 上报进度。
    /// # Errors
    /// 连接关闭或帧无效时失败。
    pub async fn progress(&self, progress: f64, message: Option<String>) -> Result<(), SdkError> {
        self.notify(
            "$/progress",
            value(ProgressParams {
                invocation_id: self.invocation_id.clone(),
                progress,
                message,
            })?,
        )
        .await
    }
    /// 上报日志；stdio 协议使用 stdout，业务打印应写 stderr。
    /// # Errors
    /// 连接关闭时失败。
    pub async fn log(&self, level: &str, message: &str) -> Result<(), SdkError> {
        self.notify(
            "$/log",
            value(LogParams {
                invocation_id: self.invocation_id.clone(),
                level: level.into(),
                message: message.into(),
            })?,
        )
        .await
    }
    /// 已取消时返回协议取消错误。
    /// # Errors
    /// 调用已取消时失败。
    pub fn check_cancelled(&self) -> Result<(), RpcError> {
        if self.cancellation.is_cancelled() {
            Err(RpcError::business(ErrorCode::Cancelled, "调用已取消"))
        } else {
            Ok(())
        }
    }
    async fn notify(&self, method: &str, params: Value) -> Result<(), SdkError> {
        send(
            &self.writer,
            Message::Request(Request::notification(method, params)),
            self.limit,
        )
        .await
    }
}

use feedback::Pending;
struct Inner {
    writer: Mutex<Option<Writer>>,
    pending: StdMutex<HashMap<i64, Pending>>,
    handlers: StdMutex<HashMap<String, (CapabilityDescriptor, Handler)>>,
    registered: StdMutex<Vec<CapabilityDescriptor>>,
    subscriptions: StdMutex<HashMap<String, Vec<EventCallback>>>,
    active: StdMutex<HashMap<String, Cancellation>>,
    hello: StdMutex<HelloResult>,
    state: watch::Sender<bool>,
    shutdown: watch::Sender<bool>,
    next_id: AtomicI64,
    tool_id: String,
    limit: usize,
}

/// 可克隆、支持同时提供能力和并发调用的异步客户端。
#[derive(Clone)]
pub struct HubClient {
    inner: Arc<Inner>,
}
impl HubClient {
    /// 连接固定 TCP 地址（不自动重连）。
    /// # Errors
    /// 连接、握手失败或超时时返回错误。
    pub async fn connect(
        address: &str,
        token: &str,
        tool_id: &str,
        version: ProtocolVersion,
    ) -> Result<Self, SdkError> {
        Self::connect_with_limit(address, token, tool_id, version, DEFAULT_MAX_FRAME_BYTES).await
    }
    /// 连接 TCP 并设置帧大小。
    /// # Errors
    /// 地址、握手、认证或协议无效时失败。
    pub async fn connect_with_limit(
        address: &str,
        token: &str,
        tool_id: &str,
        version: ProtocolVersion,
        limit: usize,
    ) -> Result<Self, SdkError> {
        let stream = tokio::time::timeout(
            Duration::from_secs(10),
            tokio::net::TcpStream::connect(address),
        )
        .await
        .map_err(|_| SdkError::Timeout)??;
        let (reader, writer) = stream.into_split();
        Self::from_io(reader, writer, token, tool_id, version, limit).await
    }
    /// 从任意异步字节流握手；可用于 stdio 或嵌入式传输。
    /// # Errors
    /// 握手无效或十秒内未完成时失败。
    pub async fn from_io<R, W>(
        reader: R,
        writer: W,
        token: &str,
        tool_id: &str,
        version: ProtocolVersion,
        limit: usize,
    ) -> Result<Self, SdkError>
    where
        R: AsyncRead + Send + Unpin + 'static,
        W: AsyncWrite + Send + Unpin + 'static,
    {
        let mut reader: Reader = BufReader::new(Box::new(reader));
        let writer = make_writer(writer);
        let hello = handshake(&mut reader, &writer, token, tool_id, version, limit).await?;
        let inner = Arc::new(Inner {
            writer: Mutex::new(Some(writer.clone())),
            pending: StdMutex::default(),
            handlers: StdMutex::default(),
            registered: StdMutex::default(),
            subscriptions: StdMutex::default(),
            active: StdMutex::default(),
            hello: StdMutex::new(hello),
            state: watch::channel(true).0,
            shutdown: watch::channel(false).0,
            next_id: AtomicI64::new(1),
            tool_id: tool_id.into(),
            limit,
        });
        tokio::spawn(supervise(
            Arc::downgrade(&inner),
            reader,
            writer,
            None,
            inner.shutdown.subscribe(),
        ));
        Ok(Self { inner })
    }
    /// 使用进程 stdin/stdout 连接。
    /// # Errors
    /// 握手失败时返回错误。
    pub async fn connect_stdio(token: &str, tool_id: &str) -> Result<Self, SdkError> {
        Self::from_io(
            tokio::io::stdin(),
            tokio::io::stdout(),
            token,
            tool_id,
            ProtocolVersion::new(1, 0),
            DEFAULT_MAX_FRAME_BYTES,
        )
        .await
    }
    /// 从环境或 endpoint.json 发现 HUB；TCP 断线后重新发现并恢复注册和订阅。
    /// # Errors
    /// 环境缺失、端点读取或初次握手失败时返回错误。
    pub async fn connect_from_env() -> Result<Self, SdkError> {
        Self::connect_discovered(discovery::Discovery::Environment).await
    }
    /// 通过 endpoint.json 连接；重连时重新读取文件中的地址与令牌。
    /// # Errors
    /// 文件、认证或连接失败时返回错误。
    pub async fn connect_from_endpoint_file(
        path: impl Into<std::path::PathBuf>,
        tool_id: &str,
    ) -> Result<Self, SdkError> {
        Self::connect_discovered(discovery::Discovery::File(path.into(), tool_id.into())).await
    }
    async fn connect_discovered(discover: discovery::Discovery) -> Result<Self, SdkError> {
        let options = discover.discover()?;
        if options.address == "stdio" {
            return Self::connect_stdio(&options.token, &options.tool_id).await;
        }
        let (reader, writer, hello) = options.open().await?;
        let inner = Arc::new(Inner {
            writer: Mutex::new(Some(writer.clone())),
            pending: StdMutex::default(),
            handlers: StdMutex::default(),
            registered: StdMutex::default(),
            subscriptions: StdMutex::default(),
            active: StdMutex::default(),
            hello: StdMutex::new(hello),
            state: watch::channel(true).0,
            shutdown: watch::channel(false).0,
            next_id: AtomicI64::new(1),
            tool_id: options.tool_id,
            limit: DEFAULT_MAX_FRAME_BYTES,
        });
        tokio::spawn(supervise(
            Arc::downgrade(&inner),
            reader,
            writer,
            Some(discover),
            inner.shutdown.subscribe(),
        ));
        Ok(Self { inner })
    }
    /// 当前会话标识；重连后更新。
    #[must_use]
    pub fn session_id(&self) -> String {
        self.inner
            .hello
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .session_id
            .clone()
    }
    /// 当前协商的协议版本。
    #[must_use]
    pub fn version(&self) -> ProtocolVersion {
        self.inner
            .hello
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .version
    }
    /// 本工具标识。
    #[must_use]
    pub fn tool_id(&self) -> &str {
        &self.inner.tool_id
    }
    /// 当前是否可发送调用。
    #[must_use]
    pub fn is_connected(&self) -> bool {
        *self.inner.state.borrow()
    }
    /// 等待连接恢复。
    /// # Errors
    /// 客户端关闭或超时时失败。
    pub async fn wait_connected(&self, timeout: Duration) -> Result<(), SdkError> {
        let mut state = self.inner.state.subscribe();
        let mut shutdown = self.inner.shutdown.subscribe();
        tokio::time::timeout(timeout, async {
            while !*state.borrow_and_update() {
                if *shutdown.borrow() {
                    return Err(SdkError::Disconnected);
                }
                tokio::select! {
                    result = state.changed() => result.map_err(|_| SdkError::Disconnected)?,
                    _ = shutdown.changed() => return Err(SdkError::Disconnected),
                }
            }
            Ok(())
        })
        .await
        .map_err(|_| SdkError::Timeout)?
    }
    /// 添加处理器；名称对应工具清单中的局部能力名。
    pub fn capability<F, Fut>(&self, descriptor: CapabilityDescriptor, handler: F)
    where
        F: Fn(Value, InvocationContext) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<Value, RpcError>> + Send + 'static,
    {
        self.inner
            .handlers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(
                descriptor.name.clone(),
                (
                    descriptor,
                    Arc::new(move |input, context| Box::pin(handler(input, context))),
                ),
            );
    }
    /// 将所有处理器声明注册到 HUB。
    /// # Errors
    /// 注册与清单不符或连接失败时返回错误。
    pub async fn register_capabilities(&self) -> Result<Value, SdkError> {
        let provides = self
            .inner
            .handlers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .values()
            .map(|(descriptor, _)| descriptor.clone())
            .collect();
        self.register_typed(provides).await
    }
    /// 兼容原有 JSON 描述符注册 API。
    /// # Errors
    /// 描述符无效或注册失败时返回错误。
    pub async fn register(&self, provides: Vec<Value>) -> Result<Value, SdkError> {
        let provides = provides
            .into_iter()
            .map(serde_json::from_value)
            .collect::<Result<Vec<_>, _>>()
            .map_err(protocol)?;
        self.register_typed(provides).await
    }
    async fn register_typed(&self, provides: Vec<CapabilityDescriptor>) -> Result<Value, SdkError> {
        let result = self
            .request(
                "hub.register",
                value(RegisterParams {
                    provides: provides.clone(),
                })?,
                DEFAULT_TIMEOUT,
            )
            .await?;
        *self
            .inner
            .registered
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = provides;
        Ok(result)
    }
    /// 调用能力，返回协议的 `{output: ...}` 结果。
    /// # Errors
    /// 断线、超时、取消或远端业务失败时返回错误。
    pub async fn call(
        &self,
        capability: &str,
        input: Value,
        timeout: Duration,
    ) -> Result<Value, SdkError> {
        self.call_with_options(
            capability,
            input,
            timeout,
            Cancellation::default(),
            None,
            None,
        )
        .await
    }
    /// 调用并接收进度/日志；超时或取消会发送 hub.cancel。
    /// # Errors
    /// 断线、超时、取消或远端错误时失败。
    pub async fn call_with_options(
        &self,
        capability: &str,
        input: Value,
        timeout: Duration,
        cancellation: Cancellation,
        progress: Option<ProgressCallback>,
        log: Option<LogCallback>,
    ) -> Result<Value, SdkError> {
        let params = value(InvokeParams {
            capability: capability.into(),
            input,
            timeout_ms: Some(
                u64::try_from(timeout.as_millis())
                    .unwrap_or(u64::MAX)
                    .max(1),
            ),
        })?;
        self.exchange("hub.invoke", params, timeout, cancellation, progress, log)
            .await
    }
    /// 执行有时间上限的 RPC。
    /// # Errors
    /// 远端错误、连接失败或超时时返回错误。
    pub async fn request(
        &self,
        method: &str,
        params: Value,
        timeout: Duration,
    ) -> Result<Value, SdkError> {
        self.exchange(method, params, timeout, Cancellation::default(), None, None)
            .await
    }
    async fn exchange(
        &self,
        method: &str,
        params: Value,
        timeout: Duration,
        cancellation: Cancellation,
        progress: Option<ProgressCallback>,
        log: Option<LogCallback>,
    ) -> Result<Value, SdkError> {
        if !self.is_connected() {
            return Err(SdkError::Disconnected);
        }
        let writer = self
            .inner
            .writer
            .lock()
            .await
            .clone()
            .ok_or(SdkError::Disconnected)?;
        let id = self.inner.next_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = oneshot::channel();
        let delivery = Pending::new(tx, progress, log);
        let feedback_stopped = delivery.stopped.clone();
        {
            let mut pending = self
                .inner
                .pending
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if !self.is_connected() {
                return Err(SdkError::Disconnected);
            }
            pending.insert(id, delivery);
        }
        let mut guard = PendingGuard {
            inner: self.inner.clone(),
            writer: writer.clone(),
            id,
            cancel: method == "hub.invoke",
            feedback_stopped,
        };
        let result = tokio::time::timeout(timeout, async {
            let exchange = async {
                send(
                    &writer,
                    Message::Request(Request::new(method, params, RequestId::Number(id))),
                    self.inner.limit,
                )
                .await?;
                rx.await.map_err(|_| SdkError::Disconnected)?
            };
            tokio::select! {
                response = exchange => response,
                () = cancellation.cancelled() => Err(SdkError::Cancelled),
            }
        })
        .await
        .map_err(|_| SdkError::Timeout)?;
        if !matches!(result, Err(SdkError::Cancelled | SdkError::Protocol(_))) {
            guard.cancel = false;
        }
        result
    }
    /// 发送通知。
    /// # Errors
    /// 连接关闭或序列化失败时返回错误。
    pub async fn notify(&self, method: &str, params: Value) -> Result<(), SdkError> {
        if !self.is_connected() {
            return Err(SdkError::Disconnected);
        }
        let writer = self
            .inner
            .writer
            .lock()
            .await
            .clone()
            .ok_or(SdkError::Disconnected)?;
        send(
            &writer,
            Message::Request(Request::notification(method, params)),
            self.inner.limit,
        )
        .await
    }
    /// 发布事件。
    /// # Errors
    /// RPC 失败时返回错误。
    pub async fn publish_event(&self, topic: &str, data: Value) -> Result<Value, SdkError> {
        self.request(
            "hub.event.publish",
            json!({"topic":topic,"data":data}),
            DEFAULT_TIMEOUT,
        )
        .await
    }
    /// 订阅主题（无回调）。
    /// # Errors
    /// RPC 失败时返回错误。
    pub async fn subscribe_event(&self, topic: &str) -> Result<Value, SdkError> {
        self.on_event(topic, |_| {}).await
    }
    /// 订阅事件并注册回调，重连后恢复订阅。
    /// # Errors
    /// 权限或连接错误时返回错误。
    pub async fn on_event<F>(&self, topic: &str, callback: F) -> Result<Value, SdkError>
    where
        F: Fn(EventParams) + Send + Sync + 'static,
    {
        let callback: EventCallback = Arc::new(callback);
        self.inner
            .subscriptions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .entry(topic.into())
            .or_default()
            .push(callback.clone());
        let result = self
            .request(
                "hub.event.subscribe",
                json!({"topic":topic}),
                DEFAULT_TIMEOUT,
            )
            .await;
        if result.is_err() {
            let mut subscriptions = self
                .inner
                .subscriptions
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(callbacks) = subscriptions.get_mut(topic) {
                callbacks.retain(|item| !Arc::ptr_eq(item, &callback));
                if callbacks.is_empty() {
                    subscriptions.remove(topic);
                }
            }
        }
        result
    }
    /// 读取隔离的数据。
    /// # Errors
    /// RPC 失败时返回错误。
    pub async fn data_get(&self, key: &str) -> Result<Value, SdkError> {
        self.request("hub.data.get", json!({"key":key}), DEFAULT_TIMEOUT)
            .await
    }
    /// 写入隔离的数据。
    /// # Errors
    /// RPC 失败时返回错误。
    pub async fn data_set(&self, key: &str, data: Value) -> Result<Value, SdkError> {
        self.request(
            "hub.data.set",
            json!({"key":key,"value":data}),
            DEFAULT_TIMEOUT,
        )
        .await
    }
    /// 查询数据。
    /// # Errors
    /// RPC 失败时返回错误。
    pub async fn data_query(&self, query: Value) -> Result<Value, SdkError> {
        self.request("hub.data.query", json!({"query":query}), DEFAULT_TIMEOUT)
            .await
    }
    /// 等待当前连接断开（不自动关闭客户端）。
    pub async fn disconnected(&self) {
        let mut state = self.inner.state.subscribe();
        while *state.borrow_and_update() {
            if state.changed().await.is_err() {
                break;
            }
        }
    }
    /// 关闭连接并停止重连，唤醒等待调用。
    pub async fn close(&self) {
        self.inner.shutdown.send_replace(true);
        self.inner.state.send_replace(false);
        fail_pending(&self.inner);
        if let Some(writer) = self.inner.writer.lock().await.take() {
            writer.close();
        }
    }
}

struct PendingGuard {
    inner: Arc<Inner>,
    writer: Writer,
    id: i64,
    cancel: bool,
    feedback_stopped: Cancellation,
}
impl Drop for PendingGuard {
    fn drop(&mut self) {
        self.feedback_stopped.cancel();
        self.inner
            .pending
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&self.id);
        if self.cancel {
            let writer = self.writer.clone();
            let id = self.id;
            let limit = self.inner.limit;
            tokio::spawn(async move {
                let _ = tokio::time::timeout(
                    Duration::from_secs(1),
                    send(
                        &writer,
                        Message::Request(Request::notification(
                            "hub.cancel",
                            json!({"invocation_id":id.to_string()}),
                        )),
                        limit,
                    ),
                )
                .await;
            });
        }
    }
}
#[allow(clippy::needless_pass_by_value)] // 作为 map_err 的转换函数消费错误。
fn protocol(error: impl ToString) -> SdkError {
    SdkError::Protocol(error.to_string())
}
fn value(input: impl serde::Serialize) -> Result<Value, SdkError> {
    serde_json::to_value(input).map_err(protocol)
}
async fn send(writer: &Writer, message: Message, limit: usize) -> Result<(), SdkError> {
    writer.send(message, limit).await
}
async fn handshake(
    reader: &mut Reader,
    writer: &Writer,
    token: &str,
    tool_id: &str,
    version: ProtocolVersion,
    limit: usize,
) -> Result<HelloResult, SdkError> {
    tokio::time::timeout(Duration::from_secs(10), async {
        let response = direct(
            reader,
            writer,
            "hub.hello",
            value(HelloParams {
                token: token.into(),
                tool_id: tool_id.into(),
                version,
            })?,
            0,
            limit,
            &mut Vec::new(),
        )
        .await?;
        let hello: HelloResult = serde_json::from_value(response).map_err(protocol)?;
        if hello.version.major != version.major || hello.session_id.is_empty() {
            return Err(protocol("incompatible handshake"));
        }
        Ok(hello)
    })
    .await
    .map_err(|_| SdkError::Timeout)?
}
async fn direct(
    reader: &mut Reader,
    writer: &Writer,
    method: &str,
    params: Value,
    id: i64,
    limit: usize,
    deferred: &mut Vec<Message>,
) -> Result<Value, SdkError> {
    send(
        writer,
        Message::Request(Request::new(method, params, RequestId::Number(id))),
        limit,
    )
    .await?;
    loop {
        match read_frame(reader, limit)
            .await
            .map_err(protocol)?
            .ok_or(SdkError::Disconnected)?
        {
            Message::Response(response) if response.id == RequestId::Number(id) => {
                return Ok(response.result);
            }
            Message::Error(error) if error.id == Some(RequestId::Number(id)) => {
                return Err(error.error.into());
            }
            message @ Message::Request(_) => {
                if deferred.len() >= 1024 {
                    return Err(protocol("too many messages during registration"));
                }
                deferred.push(message);
            }
            _ => return Err(protocol("unexpected response id")),
        }
    }
}
fn fail_pending(inner: &Inner) {
    for (_, pending) in inner
        .pending
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .drain()
    {
        pending.fail(SdkError::Disconnected);
    }
    for (_, cancellation) in inner
        .active
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .drain()
    {
        cancellation.cancel();
    }
}

type Discover = discovery::Discovery;
async fn detach(inner: &Inner, writer: &Writer) {
    inner.state.send_replace(false);
    writer.close();
    *inner.writer.lock().await = None;
    fail_pending(inner);
}
async fn supervise(
    weak: Weak<Inner>,
    mut reader: Reader,
    mut writer: Writer,
    discover: Option<Discover>,
    mut shutdown: watch::Receiver<bool>,
) {
    loop {
        let Some(limit) = weak.upgrade().map(|inner| inner.limit) else {
            break;
        };
        let message = tokio::select! {
            result = read_frame(&mut reader, limit) => result.ok().flatten(),
            () = writer.closed() => None,
            _ = shutdown.changed() => break,
        };
        let Some(inner) = weak.upgrade() else {
            break;
        };
        if *inner.shutdown.borrow() {
            break;
        }
        if let Some(message) = message {
            dispatch(&inner, &writer, message);
            continue;
        }
        detach(&inner, &writer).await;
        let Some(discover) = &discover else {
            break;
        };
        drop(inner);
        loop {
            tokio::select! { () = tokio::time::sleep(Duration::from_millis(100)) => {}, _ = shutdown.changed() => return }
            let Some(inner) = weak.upgrade() else {
                return;
            };
            let attempt = async {
                let options = discover.discover()?;
                if options.tool_id != inner.tool_id {
                    return Err(protocol("tool identity changed during reconnect"));
                }
                let (mut next_reader, next_writer, hello) = options.open().await?;
                let mut deferred = Vec::new();
                let provides = inner
                    .registered
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .clone();
                let topics: Vec<_> = inner
                    .subscriptions
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .keys()
                    .cloned()
                    .collect();
                let id = inner.next_id.fetch_add(1, Ordering::Relaxed);
                direct(
                    &mut next_reader,
                    &next_writer,
                    "hub.register",
                    value(RegisterParams { provides })?,
                    id,
                    inner.limit,
                    &mut deferred,
                )
                .await?;
                for topic in topics {
                    let id = inner.next_id.fetch_add(1, Ordering::Relaxed);
                    direct(
                        &mut next_reader,
                        &next_writer,
                        "hub.event.subscribe",
                        json!({"topic":topic}),
                        id,
                        inner.limit,
                        &mut deferred,
                    )
                    .await?;
                }
                Ok::<_, SdkError>((next_reader, next_writer, hello, deferred))
            };
            let result = tokio::select! {
                result = tokio::time::timeout(Duration::from_secs(10), attempt) => result,
                _ = shutdown.changed() => return,
            };
            if let Ok(Ok((next_reader, next_writer, hello, deferred))) = result {
                reader = next_reader;
                writer = next_writer;
                *inner
                    .hello
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner) = hello;
                *inner.writer.lock().await = Some(writer.clone());
                inner.state.send_replace(true);
                for message in deferred {
                    dispatch(&inner, &writer, message);
                }
                break;
            }
        }
    }
    if let Some(inner) = weak.upgrade() {
        detach(&inner, &writer).await;
    }
}

#[allow(clippy::too_many_lines)] // 协议分派集中在同一张匹配表。
fn dispatch(inner: &Arc<Inner>, writer: &Writer, message: Message) {
    match message {
        Message::Response(response) => complete(inner, &response.id, Ok(response.result)),
        Message::Error(error) => {
            if let Some(id) = error.id {
                complete(inner, &id, Err(error.error.into()));
            }
        }
        Message::Request(request) => {
            let params = request.params.unwrap_or(Value::Null);
            match request.method.as_str() {
                "tool.invoke" => {
                    if let Some(id) = request.id {
                        invoke_handler(inner.clone(), writer.clone(), id, params);
                    }
                }
                "tool.cancel" => {
                    if let Some(id) = params["invocation_id"].as_str() {
                        if let Some(cancellation) = inner
                            .active
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner)
                            .get(id)
                        {
                            cancellation.cancel();
                        }
                    }
                }
                "tool.shutdown" => {
                    inner.shutdown.send_replace(true);
                }
                "$/progress" => {
                    if let Ok(progress) = serde_json::from_value::<ProgressParams>(params) {
                        if let Ok(id) = progress.invocation_id.parse::<i64>() {
                            feedback(inner, id, |pending| pending.progress(progress));
                        }
                    }
                }
                "$/log" => {
                    if let Ok(log) = serde_json::from_value::<LogParams>(params) {
                        if let Ok(id) = log.invocation_id.parse::<i64>() {
                            feedback(inner, id, |pending| pending.log(log));
                        }
                    }
                }
                "$/event" => {
                    if let Ok(event) = serde_json::from_value::<EventParams>(params) {
                        let callbacks: Vec<_> = inner
                            .subscriptions
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner)
                            .iter()
                            .filter(|(topic, _)| {
                                topic.as_str() == "*"
                                    || **topic == event.topic
                                    || (topic.ends_with(".*")
                                        && event.topic.starts_with(&topic[..topic.len() - 1]))
                            })
                            .flat_map(|(_, callbacks)| callbacks.clone())
                            .collect();
                        for callback in callbacks {
                            let event = event.clone();
                            tokio::spawn(async move {
                                callback(event);
                            });
                        }
                    }
                }
                _ => {
                    if let Some(id) = request.id {
                        let writer = writer.clone();
                        let limit = inner.limit;
                        tokio::spawn(async move {
                            let _ = send(
                                &writer,
                                Message::Error(ErrorResponse {
                                    jsonrpc: "2.0".into(),
                                    id: Some(id),
                                    error: RpcError::business(
                                        ErrorCode::MethodNotFound,
                                        "Method not found",
                                    ),
                                }),
                                limit,
                            )
                            .await;
                        });
                    }
                }
            }
        }
    }
}
fn complete(inner: &Inner, id: &RequestId, result: Result<Value, SdkError>) {
    if let RequestId::Number(id) = id {
        if let Some(pending) = inner
            .pending
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(id)
        {
            pending.finish(result);
        }
    }
}
fn feedback(inner: &Inner, id: i64, enqueue: impl FnOnce(&Pending) -> Result<(), SdkError>) {
    let mut pending = inner
        .pending
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(Err(error)) = pending.get(&id).map(enqueue) {
        if let Some(pending) = pending.remove(&id) {
            // 超预算明确失败，exchange的guard负责向provider发送取消，不静默丢日志。
            pending.fail(error);
        }
    }
}
fn invoke_handler(inner: Arc<Inner>, writer: Writer, id: RequestId, params: Value) {
    let decoded = serde_json::from_value::<ToolInvokeParams>(params);
    let cancellation = Cancellation::default();
    if let Ok(params) = &decoded {
        inner
            .active
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(params.invocation_id.clone(), cancellation.clone());
    }
    tokio::spawn(async move {
        let mut active_key = None;
        let result = match decoded {
            Err(error) => Err(RpcError::business(
                ErrorCode::InvalidParams,
                error.to_string(),
            )),
            Ok(params) => {
                active_key = Some(params.invocation_id.clone());
                let name = params
                    .capability
                    .strip_prefix(&format!("{}.", inner.tool_id))
                    .unwrap_or(&params.capability);
                let handler = inner
                    .handlers
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .get(name)
                    .map(|(_, handler)| handler.clone());
                if let Some(handler) = handler {
                    let context = InvocationContext {
                        invocation_id: params.invocation_id,
                        cancellation: cancellation.clone(),
                        writer: writer.clone(),
                        limit: inner.limit,
                    };
                    let task_context = context.clone();
                    // 隔离业务 panic；取消不会阻塞协议读取。
                    let task =
                        tokio::spawn(async move { handler(params.input, task_context).await });
                    let result = task.await.unwrap_or_else(|error| {
                        Err(RpcError::business(
                            ErrorCode::InternalError,
                            error.to_string(),
                        ))
                    });
                    context.check_cancelled().and(result)
                } else {
                    Err(RpcError::business(
                        ErrorCode::CapabilityNotFound,
                        "Capability not found",
                    ))
                }
            }
        };
        if let Some(key) = active_key {
            let mut active = inner
                .active
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if active
                .get(&key)
                .is_some_and(|item| item.0.same_channel(&cancellation.0))
            {
                active.remove(&key);
            }
        }
        let message = match result {
            Ok(output) => Message::Response(Response {
                jsonrpc: "2.0".into(),
                id,
                result: value(InvokeResult { output }).unwrap_or(Value::Null),
            }),
            Err(error) => Message::Error(ErrorResponse {
                jsonrpc: "2.0".into(),
                id: Some(id),
                error,
            }),
        };
        let _ =
            tokio::time::timeout(Duration::from_secs(5), send(&writer, message, inner.limit)).await;
    });
}
