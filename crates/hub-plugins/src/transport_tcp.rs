//! 仅监听 loopback 的 TCP JSON-RPC 传输和握手鉴权。
use async_trait::async_trait;
use hub_core::{Plugin, PluginMetadata, RpcConnection, Transport};
use hub_protocol::{
    ErrorCode, ErrorResponse, HelloParams, HelloResult, Message, ProtocolVersion, RequestId,
    Response, RpcError, read_frame, write_frame,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::Arc,
};
use thiserror::Error;
use tokio::{
    io::{AsyncWriteExt, BufReader},
    net::{
        TcpListener, TcpStream,
        tcp::{OwnedReadHalf, OwnedWriteHalf},
    },
    sync::Mutex,
};
use tokio_util::sync::CancellationToken;

const MAX_FRAME_BYTES: usize = 8 * 1024 * 1024;

#[cfg(windows)]
fn restrict_endpoint_acl(path: &std::path::Path) -> Result<(), std::io::Error> {
    let username = std::env::var("USERNAME").map_err(|error| {
        std::io::Error::new(std::io::ErrorKind::PermissionDenied, error.to_string())
    })?;
    let domain = std::env::var("USERDOMAIN").unwrap_or_default();
    let account = if domain.is_empty() {
        username
    } else {
        format!("{domain}\\{username}")
    };
    let output = std::process::Command::new("icacls")
        .arg(path)
        .args(["/inheritance:r", "/grant:r"])
        .arg(format!("{account}:(F)"))
        .output()?;
    if output.status.success() {
        Ok(())
    } else {
        Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            format!("icacls failed: {}", String::from_utf8_lossy(&output.stderr)),
        ))
    }
}

/// HUB 回环端点发现文件。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EndpointInfo {
    pub host: String,
    pub port: u16,
    pub token: String,
    pub process_id: u32,
    pub version: ProtocolVersion,
}

/// 已鉴权的连接身份。
#[derive(Debug, Clone)]
pub struct AuthenticatedPeer {
    pub tool_id: String,
    pub session_id: String,
    pub version: ProtocolVersion,
    /// 仅用于会话关闭时撤销已启动工具令牌，不应写入日志或外泄。
    pub token: String,
}

/// 由 HUB 按工具进程签发并在连接关闭时撤销的短期令牌。
#[derive(Default)]
pub struct ToolTokenRegistry {
    issued: Mutex<HashMap<String, String>>,
    bootstrap_tools: Mutex<HashSet<String>>,
}
impl ToolTokenRegistry {
    /// 为工具的当前进程签发唯一令牌，覆盖并失效同 ID 的旧令牌。
    pub async fn issue(&self, tool_id: &str) -> String {
        let token = uuid::Uuid::new_v4().to_string();
        self.issued
            .lock()
            .await
            .insert(tool_id.to_owned(), token.clone());
        token
    }

    /// 仅当 token 仍是该工具当前进程令牌时撤销。
    pub async fn revoke(&self, tool_id: &str, token: &str) {
        let mut issued = self.issued.lock().await;
        if issued.get(tool_id).is_some_and(|current| current == token) {
            issued.remove(tool_id);
        }
    }

    /// 允许指定 attached 工具使用 HUB 引导令牌连接。
    pub async fn allow_bootstrap(&self, tool_id: &str) {
        self.bootstrap_tools.lock().await.insert(tool_id.to_owned());
    }

    pub(crate) async fn accepts_tool_token(&self, tool_id: &str, token: &str) -> bool {
        self.issued
            .lock()
            .await
            .get(tool_id)
            .is_some_and(|current| current == token)
    }

    async fn accepts_bootstrap_token(&self, tool_id: &str) -> bool {
        tool_id == "com.hub.cli" || self.bootstrap_tools.lock().await.contains(tool_id)
    }
}

/// TCP 传输初始化错误。
#[derive(Debug, Error)]
pub enum TcpTransportError {
    #[error("TCP 监听失败：{0}")]
    Io(#[from] std::io::Error),
    #[error("endpoint.json 读写失败：{0}")]
    Endpoint(String),
    #[error("当前 HUB 已有端点正在监听")]
    AlreadyRunning,
}

/// 回环 TCP transport；只绑定 127.0.0.1，端口由系统分配。
pub struct TcpTransport {
    endpoint_path: PathBuf,
    token: String,
    listener: Mutex<Option<Arc<TcpListener>>>,
    shutdown: Mutex<CancellationToken>,
    max_frame_bytes: usize,
    version: ProtocolVersion,
    tool_tokens: Arc<ToolTokenRegistry>,
}

impl TcpTransport {
    /// 创建传输实例。
    #[must_use]
    pub fn new(endpoint_path: impl Into<PathBuf>, version: ProtocolVersion) -> Self {
        Self {
            endpoint_path: endpoint_path.into(),
            token: uuid::Uuid::new_v4().to_string(),
            listener: Mutex::new(None),
            shutdown: Mutex::new(CancellationToken::new()),
            max_frame_bytes: MAX_FRAME_BYTES,
            version,
            tool_tokens: Arc::new(ToolTokenRegistry::default()),
        }
    }
    /// 创建指定帧大小上限的传输实例。
    #[must_use]
    pub fn with_max_frame_bytes(mut self, max_frame_bytes: usize) -> Self {
        self.max_frame_bytes = max_frame_bytes;
        self
    }
    /// 读取当前引导令牌。
    #[must_use]
    pub fn bootstrap_token(&self) -> &str {
        &self.token
    }

    /// 取得与该 TCP transport 共享的工具进程令牌注册表。
    #[must_use]
    pub fn tool_token_registry(&self) -> Arc<ToolTokenRegistry> {
        self.tool_tokens.clone()
    }
    async fn start_listener(&self) -> Result<(), TcpTransportError> {
        if let Some(parent) = self.endpoint_path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        if let Ok(text) = tokio::fs::read_to_string(&self.endpoint_path).await {
            if let Ok(old) = serde_json::from_str::<EndpointInfo>(&text) {
                if TcpStream::connect((old.host.as_str(), old.port))
                    .await
                    .is_ok()
                {
                    return Err(TcpTransportError::AlreadyRunning);
                }
            }
        }
        let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
        let port = listener.local_addr()?.port();
        let info = EndpointInfo {
            host: "127.0.0.1".into(),
            port,
            token: self.token.clone(),
            process_id: std::process::id(),
            version: self.version,
        };
        let bytes = serde_json::to_vec_pretty(&info)
            .map_err(|e| TcpTransportError::Endpoint(e.to_string()))?;
        tokio::fs::write(&self.endpoint_path, bytes).await?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&self.endpoint_path, std::fs::Permissions::from_mode(0o600))?;
        }
        #[cfg(windows)]
        restrict_endpoint_acl(&self.endpoint_path)
            .map_err(|error| TcpTransportError::Endpoint(error.to_string()))?;
        *self.shutdown.lock().await = CancellationToken::new();
        *self.listener.lock().await = Some(Arc::new(listener));
        Ok(())
    }
}

#[async_trait]
impl Plugin for TcpTransport {
    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            id: "transport-tcp".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            dependencies: vec![],
        }
    }
    async fn start(&self) -> Result<(), String> {
        self.start_listener().await.map_err(|e| e.to_string())
    }
    async fn stop(&self) -> Result<(), String> {
        self.shutdown.lock().await.cancel();
        self.listener.lock().await.take();
        if let Ok(text) = tokio::fs::read_to_string(&self.endpoint_path).await {
            if serde_json::from_str::<EndpointInfo>(&text)
                .is_ok_and(|info| info.token == self.token)
            {
                let _ = tokio::fs::remove_file(&self.endpoint_path).await;
            }
        }
        Ok(())
    }
}

#[async_trait]
impl Transport for TcpTransport {
    async fn accept(&self) -> Result<Box<dyn RpcConnection>, String> {
        let listener = self
            .listener
            .lock()
            .await
            .clone()
            .ok_or_else(|| "TCP transport 尚未启动".to_owned())?;
        let shutdown = self.shutdown.lock().await.clone();
        let accepted = tokio::select! { () = shutdown.cancelled() => return Err("TCP transport 已停止".into()), result = listener.accept() => result };
        let (stream, _) = accepted.map_err(|e| e.to_string())?;
        Ok(Box::new(TcpConnection::new(stream, self.max_frame_bytes)))
    }
}

/// 双向 TCP 连接。
pub struct TcpConnection {
    reader: Mutex<BufReader<OwnedReadHalf>>,
    writer: Mutex<OwnedWriteHalf>,
    max_frame_bytes: usize,
}
impl TcpConnection {
    /// 从已连接 TCP stream 创建 RPC 连接。
    #[must_use]
    pub fn new(stream: TcpStream, max_frame_bytes: usize) -> Self {
        let (reader, writer) = stream.into_split();
        Self {
            reader: Mutex::new(BufReader::new(reader)),
            writer: Mutex::new(writer),
            max_frame_bytes,
        }
    }
}
#[async_trait]
impl RpcConnection for TcpConnection {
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

/// 验证连接的第一帧握手；无效握手会返回相应 JSON-RPC 错误响应。
///
/// # Errors
/// 消息不是 hub.hello、令牌无效、工具未安装或协议主版本不兼容时拒绝连接。
pub async fn authenticate<S: std::hash::BuildHasher>(
    connection: &dyn RpcConnection,
    expected_token: &str,
    installed_tools: &HashSet<String, S>,
    supported: ProtocolVersion,
) -> Result<AuthenticatedPeer, RpcError> {
    authenticate_inner(connection, expected_token, installed_tools, supported, None).await
}

/// 使用 per-tool token registry 鉴权；引导令牌仅用于 CLI 和显式 attached 工具。
///
/// # Errors
/// 握手格式、令牌绑定、工具安装或协议版本不符时拒绝连接。
pub async fn authenticate_with_tool_tokens<S: std::hash::BuildHasher>(
    connection: &dyn RpcConnection,
    expected_token: &str,
    installed_tools: &HashSet<String, S>,
    supported: ProtocolVersion,
    tokens: &ToolTokenRegistry,
) -> Result<AuthenticatedPeer, RpcError> {
    authenticate_inner(
        connection,
        expected_token,
        installed_tools,
        supported,
        Some(tokens),
    )
    .await
}

async fn authenticate_inner<S: std::hash::BuildHasher>(
    connection: &dyn RpcConnection,
    expected_token: &str,
    installed_tools: &HashSet<String, S>,
    supported: ProtocolVersion,
    tokens: Option<&ToolTokenRegistry>,
) -> Result<AuthenticatedPeer, RpcError> {
    let message = connection
        .receive()
        .await
        .map_err(|e| RpcError::business(ErrorCode::ParseError, e))?
        .ok_or_else(|| {
            RpcError::business(ErrorCode::InvalidRequest, "connection closed before hello")
        })?;
    let request = match message {
        Message::Request(request) if request.jsonrpc == "2.0" && request.method == "hub.hello" => {
            request
        }
        _ => {
            return Err(RpcError::business(
                ErrorCode::InvalidRequest,
                "first RPC message must be hub.hello",
            ));
        }
    };
    let id = request.id.clone();
    if id.is_none() {
        let error = RpcError::business(
            ErrorCode::InvalidRequest,
            "hub.hello must be a request, not a notification",
        );
        send_error(connection, id, error.clone()).await;
        return Err(error);
    }
    let params: HelloParams = serde_json::from_value(request.params.unwrap_or_default())
        .map_err(|e| RpcError::business(ErrorCode::InvalidParams, e.to_string()))?;
    let authorized_token = if let Some(tokens) = tokens {
        tokens
            .accepts_tool_token(&params.tool_id, &params.token)
            .await
            || (params.token == expected_token
                && tokens.accepts_bootstrap_token(&params.tool_id).await)
    } else {
        params.token == expected_token
    };
    let rejection = if !authorized_token {
        Some(RpcError::business(
            ErrorCode::PermissionDenied,
            "invalid connection token",
        ))
    } else if !installed_tools.contains(&params.tool_id) {
        Some(RpcError::business(
            ErrorCode::ToolNotFound,
            "tool is not installed",
        ))
    } else {
        None
    };
    if let Some(error) = rejection {
        send_error(connection, id, error.clone()).await;
        return Err(error);
    }
    let Some(version) = supported.negotiate(params.version) else {
        let error = RpcError::business(
            ErrorCode::ProtocolVersionMismatch,
            "protocol major version mismatch",
        );
        send_error(connection, id, error.clone()).await;
        return Err(error);
    };
    let session_id = uuid::Uuid::new_v4().to_string();
    let result = HelloResult {
        version,
        session_id: session_id.clone(),
    };
    let response = Message::Response(Response {
        jsonrpc: "2.0".into(),
        result: serde_json::to_value(result)
            .map_err(|e| RpcError::business(ErrorCode::InternalError, e.to_string()))?,
        id: id.unwrap_or(hub_protocol::RequestId::String(String::new())),
    });
    connection
        .send(response)
        .await
        .map_err(|e| RpcError::business(ErrorCode::InternalError, e))?;
    Ok(AuthenticatedPeer {
        tool_id: params.tool_id,
        session_id,
        version,
        token: params.token,
    })
}
async fn send_error(connection: &dyn RpcConnection, id: Option<RequestId>, error: RpcError) {
    let _ = connection
        .send(Message::Error(ErrorResponse {
            jsonrpc: "2.0".into(),
            error,
            id,
        }))
        .await;
}

/// 连接 HUB 端点并完成行帧通信。
///
/// # Errors
/// 无法连接到端点时返回网络 IO 错误。
pub async fn connect_endpoint(info: &EndpointInfo) -> Result<TcpConnection, std::io::Error> {
    Ok(TcpConnection::new(
        TcpStream::connect((info.host.as_str(), info.port)).await?,
        MAX_FRAME_BYTES,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use hub_protocol::{Request, RequestId};

    #[tokio::test]
    async fn live_tcp_slow_reader_times_out_and_cannot_reuse_connection() {
        use hub_core::BoundedConnection;
        use tokio::{io::AsyncReadExt, net::TcpSocket};
        let listener = TcpSocket::new_v4().unwrap();
        listener.set_send_buffer_size(1024).unwrap();
        listener.bind("127.0.0.1:0".parse().unwrap()).unwrap();
        let listener = listener.listen(1).unwrap();
        let socket = TcpSocket::new_v4().unwrap();
        socket.set_recv_buffer_size(1024).unwrap();
        let mut slow_reader = socket
            .connect(listener.local_addr().unwrap())
            .await
            .unwrap();
        let (stream, _) = listener.accept().await.unwrap();
        let connection =
            BoundedConnection::new(Arc::new(TcpConnection::new(stream, MAX_FRAME_BYTES)));
        let message = Message::Request(Request::notification(
            "test.partial",
            serde_json::json!({
                "bounded_payload":"x".repeat(512 * 1024)
            }),
        ));
        // 客户端活着但不读；小SO_SNDBUF/SO_RCVBUF强制有限负载形成背压。
        // Windows可先缓存整条512KiB；有限次尝试，以真实Pending而非首帧假设为准。
        let mut error = None;
        let mut completed = 0;
        for _ in 0..32 {
            match tokio::time::timeout(
                std::time::Duration::from_secs(4),
                connection.send(message.clone()),
            )
            .await
            .unwrap()
            {
                Ok(()) => completed += 1,
                Err(failure) => {
                    error = Some(failure);
                    break;
                }
            }
        }
        let error = error.expect("bounded 16MiB probe did not reach OS write backpressure");
        println!("REAL_TCP_LIVE_UNREAD completed_frames={completed} frame_payload=524288 {error}");
        assert!(error.contains("timed out"), "{error}");
        assert!(connection.is_closed());
        assert!(
            connection
                .send(Message::Request(Request::notification(
                    "must.not.follow.partial",
                    serde_json::json!({})
                )))
                .await
                .is_err()
        );
        assert!(connection.receive().await.unwrap().is_none());
        // 仅证明底层确实写出数据；不把OS缓存的完整前帧误称为当前半帧。
        let mut prefix = [0_u8; 1024];
        assert!(
            tokio::time::timeout(
                std::time::Duration::from_secs(1),
                slow_reader.read(&mut prefix)
            )
            .await
            .unwrap()
            .unwrap()
                > 0
        );
        connection.close().await;
    }
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT: AtomicUsize = AtomicUsize::new(0);
    fn endpoint_file() -> PathBuf {
        std::env::temp_dir().join(format!(
            "hub-tcp-{}-{}.json",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ))
    }
    async fn handshake(
        token: &str,
        tool_id: &str,
        version: ProtocolVersion,
    ) -> Result<AuthenticatedPeer, RpcError> {
        let path = endpoint_file();
        let transport = Arc::new(TcpTransport::new(&path, ProtocolVersion::new(1, 2)));
        transport.start().await.unwrap();
        let info: EndpointInfo =
            serde_json::from_slice(&tokio::fs::read(&path).await.unwrap()).unwrap();
        let transport_for_accept = transport.clone();
        let accept = tokio::spawn(async move {
            let connection = transport_for_accept.accept().await.unwrap();
            authenticate(
                connection.as_ref(),
                "secret",
                &HashSet::from(["com.example.tool".into()]),
                ProtocolVersion::new(1, 2),
            )
            .await
        });
        let client = connect_endpoint(&info).await.unwrap();
        let request = Message::Request(Request::new(
            "hub.hello",
            serde_json::json!({"token":token,"tool_id":tool_id,"version":version}),
            RequestId::Number(7),
        ));
        client.send(request).await.unwrap();
        let result = accept.await.unwrap();
        let _ = tokio::fs::remove_file(path).await;
        result
    }

    async fn scoped_handshake(
        token: &str,
        tool_id: &str,
        tokens: Arc<ToolTokenRegistry>,
    ) -> Result<AuthenticatedPeer, RpcError> {
        let path = endpoint_file();
        let transport = Arc::new(TcpTransport::new(&path, ProtocolVersion::new(1, 2)));
        transport.start().await.unwrap();
        let info: EndpointInfo =
            serde_json::from_slice(&tokio::fs::read(&path).await.unwrap()).unwrap();
        let transport_for_accept = transport.clone();
        let installed = HashSet::from(["com.example.one".to_owned(), "com.example.two".to_owned()]);
        let accept = tokio::spawn(async move {
            let connection = transport_for_accept.accept().await.unwrap();
            authenticate_with_tool_tokens(
                connection.as_ref(),
                "secret",
                &installed,
                ProtocolVersion::new(1, 2),
                &tokens,
            )
            .await
        });
        let client = connect_endpoint(&info).await.unwrap();
        client
            .send(Message::Request(Request::new(
                "hub.hello",
                serde_json::json!({
                    "token":token,
                    "tool_id":tool_id,
                    "version":ProtocolVersion::new(1, 0)
                }),
                RequestId::Number(7),
            )))
            .await
            .unwrap();
        let result = accept.await.unwrap();
        transport.stop().await.unwrap();
        let _ = tokio::fs::remove_file(path).await;
        result
    }

    #[tokio::test]
    async fn tcp_handshake_accepts_token_and_negotiates_minor_version() {
        let peer = handshake("secret", "com.example.tool", ProtocolVersion::new(1, 5))
            .await
            .unwrap();
        assert_eq!(peer.version, ProtocolVersion::new(1, 2));
        assert!(!peer.session_id.is_empty());
    }
    #[tokio::test]
    async fn wrong_token_and_uninstalled_tool_are_rejected() {
        assert_eq!(
            handshake("wrong", "com.example.tool", ProtocolVersion::new(1, 0))
                .await
                .unwrap_err()
                .code,
            ErrorCode::PermissionDenied as i32
        );
        assert_eq!(
            handshake("secret", "com.example.other", ProtocolVersion::new(1, 0))
                .await
                .unwrap_err()
                .code,
            ErrorCode::ToolNotFound as i32
        );
    }
    #[tokio::test]
    async fn different_major_version_is_rejected() {
        assert_eq!(
            handshake("secret", "com.example.tool", ProtocolVersion::new(2, 0))
                .await
                .unwrap_err()
                .code,
            ErrorCode::ProtocolVersionMismatch as i32
        );
    }

    #[tokio::test]
    async fn process_token_is_bound_to_one_tool_and_revoked_when_its_session_closes() {
        let tokens = Arc::new(ToolTokenRegistry::default());
        let token = tokens.issue("com.example.one").await;
        assert!(
            scoped_handshake(&token, "com.example.two", tokens.clone())
                .await
                .is_err()
        );
        let peer = scoped_handshake(&token, "com.example.one", tokens.clone())
            .await
            .unwrap();
        assert_eq!(peer.token, token);
        tokens.revoke(&peer.tool_id, &peer.token).await;
        assert_eq!(
            scoped_handshake(&token, "com.example.one", tokens)
                .await
                .unwrap_err()
                .code,
            ErrorCode::PermissionDenied as i32
        );
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn endpoint_acl_grants_only_the_current_user_explicit_access() {
        let path = endpoint_file();
        let transport = TcpTransport::new(&path, ProtocolVersion::new(1, 0));
        transport.start().await.unwrap();
        let output = std::process::Command::new("icacls")
            .arg(&path)
            .output()
            .unwrap();
        assert!(output.status.success());
        let text = String::from_utf8_lossy(&output.stdout);
        assert!(text.contains(&std::env::var("USERNAME").unwrap()));
        transport.stop().await.unwrap();
    }
}
