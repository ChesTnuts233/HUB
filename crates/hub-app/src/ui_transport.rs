//! 单frame原生RPC客户端：UUID请求、受限方法和断线时有界终结，不复用管理连接。
use crate::BridgeError;
use hub_core::{BoundedConnection, RpcConnection};
use hub_plugins::transport_tcp::TcpConnection;
use hub_protocol::{AdminUiMountResult, Message, Request, RequestId, method};
use hub_sdk_rust::Cancellation;
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use tokio::sync::oneshot;

type Reply = Result<Value, BridgeError>;
pub(crate) type Feedback = Arc<dyn Fn(&str, &str, Value) + Send + Sync>;
struct Pending {
    reply: oneshot::Sender<Reply>,
    invocation: bool,
    feedback_count: usize,
    feedback_bytes: usize,
}
struct State {
    pending: HashMap<String, Pending>,
    seen: HashSet<String>,
    window: Instant,
    requests: usize,
}
pub(crate) struct FrameClient {
    connection: Arc<BoundedConnection>,
    state: Mutex<State>,
    stopped: Cancellation,
    closed: Cancellation,
    revoking: AtomicBool,
    remote_eof: AtomicBool,
    feedback: Feedback,
}
fn lost() -> BridgeError {
    BridgeError::new("offline", "工具界面连接已关闭；请求未自动重试")
}
pub(crate) fn canonical_uuid(value: &str) -> bool {
    uuid::Uuid::parse_str(value)
        .is_ok_and(|id| id.get_version_num() == 4 && id.to_string() == value)
}
impl FrameClient {
    pub(crate) async fn connect(
        grant: &AdminUiMountResult,
        feedback: Feedback,
    ) -> Result<Arc<Self>, BridgeError> {
        if grant.host != "127.0.0.1" || grant.port == 0 {
            return Err(BridgeError::new("permission", "拒绝非本地工具界面端点"));
        }
        let handshake = async {
            let stream = tokio::net::TcpStream::connect((grant.host.as_str(), grant.port))
                .await
                .map_err(|_| lost())?;
            let connection = Arc::new(BoundedConnection::new(Arc::new(TcpConnection::new(
                stream,
                512 * 1024,
            ))));
            let id = RequestId::String(uuid::Uuid::new_v4().to_string());
            connection
                .send(Message::Request(Request::new(
                    method::HELLO,
                    json!({"token":grant.token,"tool_id":grant.caller_id,"version":{"major":1,"minor":0}}),
                    id.clone(),
                )))
                .await
                .map_err(|_| lost())?;
            match connection.receive().await {
                Ok(Some(Message::Response(response))) if response.id == id => {
                    let hello =
                        serde_json::from_value::<hub_protocol::HelloResult>(response.result)
                            .map_err(|_| {
                                BridgeError::new("invalid_response", "工具界面握手无效")
                            })?;
                    if hello.version.major != 1 || hello.session_id.is_empty() {
                        connection.close().await;
                        return Err(BridgeError::new(
                            "invalid_response",
                            "工具界面协议不兼容或会话无效",
                        ));
                    }
                    Ok(connection)
                }
                _ => {
                    connection.close().await;
                    Err(BridgeError::new("permission", "工具界面握手被拒绝"))
                }
            }
        };
        let connection = tokio::time::timeout(Duration::from_secs(5), handshake)
            .await
            .map_err(|_| BridgeError::new("timeout", "工具界面握手超时"))??;
        let client = Arc::new(Self {
            connection,
            state: Mutex::new(State {
                pending: HashMap::new(),
                seen: HashSet::new(),
                window: Instant::now(),
                requests: 0,
            }),
            stopped: Cancellation::default(),
            closed: Cancellation::default(),
            revoking: AtomicBool::new(false),
            remote_eof: AtomicBool::new(false),
            feedback,
        });
        let weak = Arc::downgrade(&client);
        let connection = client.connection.clone();
        let stop = client.stopped.clone();
        tokio::spawn(async move {
            loop {
                let message = tokio::select! {
                    biased;
                    () = stop.cancelled() => break,
                    message = connection.receive() => message,
                };
                let Some(client) = weak.upgrade() else { break };
                match message {
                    Ok(None) => {
                        client.remote_eof.store(true, Ordering::Release);
                        break;
                    }
                    Ok(Some(message)) => {
                        if !client.deliver(message) {
                            break;
                        }
                    }
                    _ => break,
                }
            }
            if let Some(client) = weak.upgrade() {
                client.fail_all(&lost());
            }
            connection.close().await;
            if let Some(client) = weak.upgrade() {
                client.closed.cancel();
            }
        });
        Ok(client)
    }
    fn deliver(&self, message: Message) -> bool {
        match message {
            Message::Response(response) => self.finish(response.id, Ok(response.result)),
            Message::Error(response) => response.id.is_some_and(|id| {
                self.finish(
                    id,
                    Err(BridgeError::new("rpc_error", "工具界面请求被HUB拒绝")
                        .rpc(response.error.code)),
                )
            }),
            Message::Request(request)
                if request.id.is_none()
                    && matches!(request.method.as_str(), method::PROGRESS | method::LOG) =>
            {
                let data = request.params.unwrap_or(Value::Null);
                let Some(id) = data["invocation_id"].as_str() else {
                    return false;
                };
                let length = serde_json::to_vec(&data).map_or(usize::MAX, |bytes| bytes.len());
                let mut state = self
                    .state
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                let Some(pending) = state
                    .pending
                    .get_mut(id)
                    .filter(|pending| pending.invocation)
                else {
                    return self.revoking.load(Ordering::Acquire);
                };
                pending.feedback_count += 1;
                pending.feedback_bytes = pending.feedback_bytes.saturating_add(length);
                if pending.feedback_count > 200 || pending.feedback_bytes > 256 * 1024 {
                    return false;
                }
                drop(state);
                (self.feedback)(id, &request.method, data.clone());
                true
            }
            Message::Request(_) => false,
        }
    }
    fn finish(&self, id: RequestId, result: Reply) -> bool {
        let RequestId::String(id) = id else {
            return false;
        };
        let pending = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .pending
            .remove(&id);
        if let Some(pending) = pending {
            let _ = pending.reply.send(result);
            true
        } else {
            self.revoking.load(Ordering::Acquire)
        }
    }
    pub(crate) fn is_closed(&self) -> bool {
        self.stopped.is_cancelled() || self.connection.is_closed()
    }
    pub(crate) async fn disconnected(&self) {
        self.stopped.cancelled().await;
    }
    pub(crate) fn begin_revoke(&self, error: &BridgeError) {
        self.revoking.store(true, Ordering::Release);
        self.fail_pending(error);
    }
    pub(crate) fn fail_all(&self, error: &BridgeError) {
        self.stopped.cancel();
        self.fail_pending(error);
    }
    fn fail_pending(&self, error: &BridgeError) {
        let pending = std::mem::take(
            &mut self
                .state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .pending,
        );
        for pending in pending.into_values() {
            let _ = pending.reply.send(Err(error.clone()));
        }
    }
    pub(crate) async fn close(&self) {
        self.fail_all(&lost());
        self.connection.close().await;
    }
    pub(crate) async fn wait_closed(&self, budget: Duration) -> Result<bool, BridgeError> {
        tokio::time::timeout(budget, self.closed.cancelled())
            .await
            .map_err(|_| BridgeError::new("timeout", "工具界面连接尚未闭合"))?;
        Ok(self.remote_eof.load(Ordering::Acquire))
    }
    pub(crate) async fn request(
        self: &Arc<Self>,
        id: String,
        method: &str,
        params: Value,
        budget: Duration,
    ) -> Reply {
        let deadline = tokio::time::Instant::now() + budget;
        let (sender, receiver) = oneshot::channel();
        self.register(&id, method, &params, sender)?;
        // IPC future被丢弃时关闭本frame，禁止发送后的副作用请求静默重试或无限留pending。
        let mut guard = RequestGuard {
            client: self.clone(),
            complete: false,
        };
        let exchange = async {
            self.connection
                .send(Message::Request(Request::new(
                    method,
                    params,
                    RequestId::String(id),
                )))
                .await
                .map_err(|_| lost())?;
            receiver.await.map_err(|_| lost())?
        };
        let result = tokio::time::timeout_at(deadline, exchange).await;
        if let Ok(result) = result {
            guard.complete = true;
            if self.connection.is_closed() {
                self.fail_all(&lost());
            }
            result
        } else {
            let error = BridgeError::new(
                "timeout",
                "工具界面请求超过总期限，已关闭本界面连接；未自动重试",
            );
            self.fail_all(&error);
            Err(error)
        }
    }
    fn register(
        &self,
        id: &str,
        method: &str,
        params: &Value,
        reply: oneshot::Sender<Reply>,
    ) -> Result<(), BridgeError> {
        if self.is_closed() || self.revoking.load(Ordering::Acquire) {
            return Err(lost());
        }
        if !canonical_uuid(id) {
            return Err(BridgeError::new(
                "invalid_input",
                "界面请求ID须为小写UUID v4",
            ));
        }
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if self.is_closed() || self.revoking.load(Ordering::Acquire) {
            return Err(lost());
        }
        if state.window.elapsed() >= Duration::from_secs(1) {
            state.window = Instant::now();
            state.requests = 0;
        }
        state.requests += 1;
        if state.seen.len() >= 1024
            || state.requests > 60
            || state.pending.len() >= if method == method::CANCEL { 10 } else { 8 }
        {
            return Err(BridgeError::new("unavailable", "工具界面请求预算已满"));
        }
        if !state.seen.insert(id.into()) {
            return Err(BridgeError::new("conflict", "本界面请求ID已使用"));
        }
        if method == method::CANCEL
            && !params["invocation_id"].as_str().is_some_and(|id| {
                state
                    .pending
                    .get(id)
                    .is_some_and(|pending| pending.invocation)
            })
        {
            return Err(BridgeError::new(
                "permission",
                "只能取消本界面尚未结束的调用",
            ));
        }
        state.pending.insert(
            id.into(),
            Pending {
                reply,
                invocation: method == method::INVOKE,
                feedback_count: 0,
                feedback_bytes: 0,
            },
        );
        Ok(())
    }
}
struct RequestGuard {
    client: Arc<FrameClient>,
    complete: bool,
}
impl Drop for RequestGuard {
    fn drop(&mut self) {
        if !self.complete {
            self.client.fail_all(&lost());
        }
    }
}
impl Drop for FrameClient {
    fn drop(&mut self) {
        self.stopped.cancel();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hub_protocol::{JSONRPC_VERSION, Response};
    use tokio::io::AsyncWriteExt;

    async fn peer() -> (AdminUiMountResult, tokio::task::JoinHandle<TcpConnection>) {
        peer_with_hello(json!({"version":{"major":1,"minor":0},"session_id":"fixture"})).await
    }
    async fn peer_with_hello(
        result: Value,
    ) -> (AdminUiMountResult, tokio::task::JoinHandle<TcpConnection>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let task = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let server = TcpConnection::new(stream, 1024 * 1024);
            let Some(Message::Request(hello)) = server.receive().await.unwrap() else {
                panic!("hello");
            };
            assert_eq!(hello.method, method::HELLO);
            server
                .send(Message::Response(Response {
                    jsonrpc: JSONRPC_VERSION.into(),
                    id: hello.id.unwrap(),
                    result,
                }))
                .await
                .unwrap();
            server
        });
        (
            AdminUiMountResult {
                contribution_kind: hub_protocol::UiContributionKind::Panel,
                tool_context: None,
                context_id: uuid::Uuid::new_v4().to_string(),
                frame_id: uuid::Uuid::new_v4().to_string(),
                caller_id: "ui:test:fixture".into(),
                token: "fixture-only".into(),
                host: "127.0.0.1".into(),
                port,
                owner_version: "1.0.0".into(),
                entry: "ui/index.html".into(),
                allowed_capabilities: vec![],
            },
            task,
        )
    }
    #[tokio::test]
    async fn incompatible_or_empty_session_hello_is_rejected() {
        for hello in [
            json!({"version":{"major":2,"minor":0},"session_id":"fixture"}),
            json!({"version":{"major":1,"minor":0},"session_id":""}),
        ] {
            let (grant, server) = peer_with_hello(hello).await;
            assert!(
                FrameClient::connect(&grant, Arc::new(|_, _, _| {}))
                    .await
                    .is_err()
            );
            let server = server.await.unwrap();
            assert!(
                tokio::time::timeout(Duration::from_secs(2), server.receive())
                    .await
                    .unwrap()
                    .unwrap()
                    .is_none()
            );
        }
    }
    #[tokio::test]
    async fn raw_uuid_timeout_closes_pending_and_never_resends() {
        let (grant, server) = peer().await;
        let client = FrameClient::connect(&grant, Arc::new(|_, _, _| {}))
            .await
            .unwrap();
        let server = server.await.unwrap();
        let id = uuid::Uuid::new_v4().to_string();
        let worker = client.clone();
        let task = tokio::spawn(async move {
            worker
                .request(
                    id.clone(),
                    method::INVOKE,
                    json!({}),
                    Duration::from_millis(50),
                )
                .await
        });
        assert!(matches!(
            server.receive().await.unwrap(),
            Some(Message::Request(_))
        ));
        assert_eq!(task.await.unwrap().unwrap_err().code, "timeout");
        client.wait_closed(Duration::from_secs(2)).await.unwrap();
        assert!(client.state.lock().unwrap().pending.is_empty());
        assert_eq!(
            client
                .request(
                    uuid::Uuid::new_v4().to_string(),
                    method::CATALOG_LIST,
                    json!({}),
                    Duration::from_secs(1)
                )
                .await
                .unwrap_err()
                .code,
            "offline"
        );
        assert!(
            tokio::time::timeout(Duration::from_secs(2), server.receive())
                .await
                .unwrap()
                .unwrap()
                .is_none()
        );
    }
    #[tokio::test]
    async fn oversize_result_disconnects_all_pending_but_other_frame_stays_live() {
        let (grant, server) = peer().await;
        let client = FrameClient::connect(&grant, Arc::new(|_, _, _| {}))
            .await
            .unwrap();
        let server = server.await.unwrap();
        let (other_grant, other_server) = peer().await;
        let other = FrameClient::connect(&other_grant, Arc::new(|_, _, _| {}))
            .await
            .unwrap();
        let other_server = other_server.await.unwrap();
        let mut tasks = Vec::new();
        let mut ids = Vec::new();
        for _ in 0..2 {
            let worker = client.clone();
            tasks.push(tokio::spawn(async move {
                worker
                    .request(
                        uuid::Uuid::new_v4().to_string(),
                        method::CATALOG_LIST,
                        json!({}),
                        Duration::from_secs(5),
                    )
                    .await
            }));
            let Some(Message::Request(request)) = server.receive().await.unwrap() else {
                panic!("request");
            };
            ids.push(request.id.unwrap());
        }
        // 真实TCP帧超过native读取预算，而非直接调用deliver的替身分支。
        server
            .send(Message::Response(Response {
                jsonrpc: JSONRPC_VERSION.into(),
                id: ids.remove(0),
                result: json!({"output":"x".repeat(512*1024)}),
            }))
            .await
            .unwrap();
        for task in tasks {
            assert_eq!(
                tokio::time::timeout(Duration::from_secs(2), task)
                    .await
                    .unwrap()
                    .unwrap()
                    .unwrap_err()
                    .code,
                "offline"
            );
        }
        client.wait_closed(Duration::from_secs(2)).await.unwrap();
        assert!(client.state.lock().unwrap().pending.is_empty());
        let worker = other.clone();
        let task = tokio::spawn(async move {
            worker
                .request(
                    uuid::Uuid::new_v4().to_string(),
                    method::CATALOG_LIST,
                    json!({}),
                    Duration::from_secs(2),
                )
                .await
        });
        let Some(Message::Request(call)) = other_server.receive().await.unwrap() else {
            panic!("call");
        };
        other_server
            .send(Message::Response(Response {
                jsonrpc: JSONRPC_VERSION.into(),
                id: call.id.unwrap(),
                result: json!({"items":[]}),
            }))
            .await
            .unwrap();
        assert!(task.await.unwrap().is_ok());
        other.close().await;
        other.wait_closed(Duration::from_secs(2)).await.unwrap();
        server.close().await;
        other_server.close().await;
    }
    #[tokio::test]
    async fn malformed_handshake_is_rejected_without_a_live_context() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let task = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            stream.write_all(b"not-json\n").await.unwrap();
        });
        let grant = AdminUiMountResult {
            contribution_kind: hub_protocol::UiContributionKind::Panel,
            tool_context: None,
            context_id: "unused".into(),
            frame_id: "unused".into(),
            caller_id: "fixture".into(),
            token: "fixture".into(),
            host: "127.0.0.1".into(),
            port,
            owner_version: "1".into(),
            entry: "index.html".into(),
            allowed_capabilities: vec![],
        };
        assert!(
            FrameClient::connect(&grant, Arc::new(|_, _, _| {}))
                .await
                .is_err()
        );
        task.await.unwrap();
    }
}
