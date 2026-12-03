//! 受限 UI 会话的 RPC 边界；授权集合必须由宿主从可信清单计算，不能来自 iframe。
use crate::RpcConnection;
use crate::feedback::serialized_size;
use async_trait::async_trait;
use hub_protocol::{ErrorCode, Message, Request, RequestId, RpcError, method};
use std::sync::Arc;
use std::{
    collections::HashSet,
    time::{Duration, Instant},
};

pub(crate) const UI_CALL_LIMIT: usize = 8;
const UI_MESSAGE_BYTES: usize = 512 * 1024;
const UI_INPUT_BYTES: usize = 256 * 1024;
const UI_REQUEST_LIMIT: usize = 1024;
const UI_RATE_LIMIT: usize = 60;

pub(crate) struct UiConnection(pub(crate) Arc<dyn RpcConnection>);
#[async_trait]
impl RpcConnection for UiConnection {
    async fn receive(&self) -> Result<Option<Message>, String> {
        self.0.receive().await
    }
    async fn send(&self, message: Message) -> Result<(), String> {
        serialized_size(&message, UI_MESSAGE_BYTES)
            .map_err(|_| "UI response exceeds 512 KiB".to_owned())?;
        self.0.send(message).await
    }
    async fn close(&self) {
        self.0.close().await;
    }
}

pub(crate) struct UiRequestGuard {
    seen: HashSet<String>,
    window: Instant,
    count: usize,
}
impl UiRequestGuard {
    pub(crate) fn new() -> Self {
        Self {
            seen: HashSet::new(),
            window: Instant::now(),
            count: 0,
        }
    }
    pub(crate) fn validate(&mut self, request: &mut Request) -> Result<(), RpcError> {
        if self.window.elapsed() >= Duration::from_secs(1) {
            self.window = Instant::now();
            self.count = 0;
        }
        self.count += 1;
        if self.count > UI_RATE_LIMIT || self.seen.len() >= UI_REQUEST_LIMIT {
            return Err(RpcError::business(
                ErrorCode::ToolUnavailable,
                "UI session request budget exhausted",
            ));
        }
        serialized_size(request, UI_MESSAGE_BYTES)
            .map_err(|_| invalid("UI message exceeds 512 KiB"))?;
        let Some(RequestId::String(id)) = &request.id else {
            return Err(invalid("UI requests require a UUID v4 string id"));
        };
        if !valid_id(id) {
            return Err(invalid("UI requests require a canonical UUID v4 id"));
        }
        if !self.seen.insert(id.clone()) {
            return Err(invalid(
                "UI request id has already been used in this session",
            ));
        }
        let keys: &[&str] = match request.method.as_str() {
            method::INVOKE => &["capability", "input", "timeout_ms"],
            method::CANCEL => &["invocation_id"],
            method::CATALOG_LIST => &["category"],
            method::CATALOG_DESCRIBE => &["capability"],
            _ => return Err(denied()),
        };
        let params = request.params.get_or_insert_with(|| serde_json::json!({}));
        let object = params
            .as_object_mut()
            .ok_or_else(|| invalid("UI params must be an object"))?;
        if object.keys().any(|key| !keys.contains(&key.as_str())) {
            return Err(invalid("unknown UI request field"));
        }
        if request.method == method::INVOKE {
            serialized_size(
                object
                    .get("input")
                    .ok_or_else(|| invalid("UI invocation requires input"))?,
                UI_INPUT_BYTES,
            )
            .map_err(|_| invalid("UI invocation input exceeds 256 KiB"))?;
            let timeout = object
                .entry("timeout_ms")
                .or_insert(serde_json::json!(30_000));
            if !timeout
                .as_u64()
                .is_some_and(|value| (1..=30_000).contains(&value))
            {
                return Err(invalid("UI invocation timeout must be 1..30000 ms"));
            }
        }
        if request.method == method::CANCEL
            && !object
                .get("invocation_id")
                .and_then(serde_json::Value::as_str)
                .is_some_and(valid_id)
        {
            return Err(invalid(
                "UI cancellation requires a canonical UUID v4 invocation id",
            ));
        }
        Ok(())
    }
}
fn valid_id(value: &str) -> bool {
    uuid::Uuid::parse_str(value)
        .is_ok_and(|id| id.get_version_num() == 4 && id.to_string() == value)
}
fn invalid(message: &str) -> RpcError {
    RpcError::business(ErrorCode::InvalidParams, message)
}
pub(crate) fn denied() -> RpcError {
    RpcError::business(
        ErrorCode::PermissionDenied,
        "method or capability is outside this UI session scope",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::atomic::{AtomicUsize, Ordering};
    #[derive(Default)]
    struct Sink(AtomicUsize);
    #[async_trait]
    impl RpcConnection for Sink {
        async fn receive(&self) -> Result<Option<Message>, String> {
            Ok(None)
        }
        async fn send(&self, _: Message) -> Result<(), String> {
            self.0.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
        async fn close(&self) {}
    }
    #[tokio::test]
    async fn ui_response_limit_is_checked_before_entering_the_transport() {
        let sink = Arc::new(Sink::default());
        let connection = UiConnection(sink.clone());
        let response = |value| {
            Message::Response(hub_protocol::Response {
                jsonrpc: "2.0".into(),
                id: RequestId::String(uuid::Uuid::new_v4().to_string()),
                result: value,
            })
        };
        connection.send(response(json!({"ok":true}))).await.unwrap();
        assert_eq!(sink.0.load(Ordering::SeqCst), 1);
        assert!(
            connection
                .send(response(json!("x".repeat(UI_MESSAGE_BYTES))))
                .await
                .unwrap_err()
                .contains("512 KiB")
        );
        assert_eq!(sink.0.load(Ordering::SeqCst), 1, "超大响应不得进入底层写入");
    }
    fn request(name: &str, params: serde_json::Value) -> Request {
        Request::new(
            name,
            params,
            RequestId::String(uuid::Uuid::new_v4().to_string()),
        )
    }
    #[test]
    fn ui_wire_guard_is_bounded_strict_and_replay_safe() {
        let mut guard = UiRequestGuard::new();
        let mut call = request(
            method::INVOKE,
            json!({"capability":"com.example.tool.echo","input":{}}),
        );
        guard.validate(&mut call).unwrap();
        assert_eq!(call.params.as_ref().unwrap()["timeout_ms"], 30_000);
        assert_eq!(
            guard.validate(&mut call).unwrap_err().code,
            ErrorCode::InvalidParams as i32
        );
        for (name, params) in [
            (method::REGISTER, json!({"provides":[]})),
            (method::ADMIN_STOP, json!({})),
            (method::DATA_GET, json!({"key":"secret"})),
            (method::EVENT_SUBSCRIBE, json!({"topic":"*"})),
            (method::PROGRESS, json!({})),
        ] {
            assert_eq!(
                guard.validate(&mut request(name, params)).unwrap_err().code,
                ErrorCode::PermissionDenied as i32
            );
        }
        for params in [
            json!({"capability":"x","input":{},"caller":"com.hub.cli"}),
            json!({"capability":"x","input":{},"timeout_ms":30_001}),
            json!({"capability":"x","input":"a".repeat(UI_INPUT_BYTES)}),
        ] {
            assert_eq!(
                guard
                    .validate(&mut request(method::INVOKE, params))
                    .unwrap_err()
                    .code,
                ErrorCode::InvalidParams as i32
            );
        }
        let mut bad_id = request(method::CATALOG_LIST, json!({}));
        bad_id.id = Some(RequestId::Number(1));
        assert_eq!(
            guard.validate(&mut bad_id).unwrap_err().code,
            ErrorCode::InvalidParams as i32
        );
        let mut rate = UiRequestGuard::new();
        for _ in 0..UI_RATE_LIMIT {
            rate.validate(&mut request(method::CATALOG_LIST, json!({})))
                .unwrap();
        }
        assert_eq!(
            rate.validate(&mut request(method::CATALOG_LIST, json!({})))
                .unwrap_err()
                .code,
            ErrorCode::ToolUnavailable as i32
        );
        rate.window = Instant::now().checked_sub(Duration::from_secs(2)).unwrap();
        rate.validate(&mut request(method::CATALOG_LIST, json!({})))
            .unwrap();
        rate.seen = (0..UI_REQUEST_LIMIT).map(|n| n.to_string()).collect();
        assert_eq!(
            rate.validate(&mut request(method::CATALOG_LIST, json!({})))
                .unwrap_err()
                .code,
            ErrorCode::ToolUnavailable as i32
        );
    }
}
