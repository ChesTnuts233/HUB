//! HUB 的唯一共享协议、清单与 Schema 校验实现。

mod manifest;
mod methods;
mod plugin_settings;
mod process_resources;
mod schema;
mod ui;
mod ui_contribution;
mod wire;

pub use manifest::*;
pub use methods::*;
pub use plugin_settings::*;
pub use process_resources::*;
pub use schema::*;
pub use ui::*;
pub use ui_contribution::*;
pub use wire::*;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// JSON-RPC 2.0 协议标识。
pub const JSONRPC_VERSION: &str = "2.0";

/// 请求 ID。
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum RequestId {
    /// 整数标识。
    Number(i64),
    /// 字符串标识。
    String(String),
}

/// JSON-RPC 请求。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Request<P = serde_json::Value> {
    /// 固定为 2.0。
    pub jsonrpc: String,
    /// 方法名。
    pub method: String,
    /// 方法参数。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub params: Option<P>,
    /// 请求 ID；通知必须省略。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<RequestId>,
}

impl<P> Request<P> {
    /// 创建有 ID 的请求。
    pub fn new(method: impl Into<String>, params: P, id: RequestId) -> Self {
        Self {
            jsonrpc: JSONRPC_VERSION.into(),
            method: method.into(),
            params: Some(params),
            id: Some(id),
        }
    }
    /// 创建通知。
    pub fn notification(method: impl Into<String>, params: P) -> Self {
        Self {
            jsonrpc: JSONRPC_VERSION.into(),
            method: method.into(),
            params: Some(params),
            id: None,
        }
    }
}

/// 成功响应。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Response<R = serde_json::Value> {
    /// 固定为 2.0。
    pub jsonrpc: String,
    /// 方法结果。
    pub result: R,
    /// 请求 ID。
    pub id: RequestId,
}

/// JSON-RPC 错误对象。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct RpcError {
    /// 错误码。
    pub code: i32,
    /// 可读消息。
    pub message: String,
    /// 可选结构化错误详情。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<serde_json::Value>,
}

impl RpcError {
    /// 由 HUB 业务码构造错误。
    pub fn business(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code: code as i32,
            message: message.into(),
            data: None,
        }
    }
    /// 附带结构化详情。
    #[must_use]
    pub fn with_data(mut self, data: serde_json::Value) -> Self {
        self.data = Some(data);
        self
    }
}

/// JSON-RPC 错误响应。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ErrorResponse {
    /// 固定为 2.0。
    pub jsonrpc: String,
    /// 错误详情。
    pub error: RpcError,
    /// 请求 ID；无法解析请求时为空。
    pub id: Option<RequestId>,
}

/// JSON-RPC 请求、通知、成功响应或错误响应。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Message {
    /// 方法调用或通知。
    Request(Request),
    /// 成功结果。
    Response(Response),
    /// 错误结果。
    Error(ErrorResponse),
}

/// JSON-RPC 标准错误码及 HUB 业务错误码。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[repr(i32)]
pub enum ErrorCode {
    /// JSON 解析错误。
    ParseError = -32700,
    /// 无效请求。
    InvalidRequest = -32600,
    /// 方法不存在。
    MethodNotFound = -32601,
    /// 参数无效。
    InvalidParams = -32602,
    /// 内部错误。
    InternalError = -32603,
    /// 工具不存在。
    ToolNotFound = -32001,
    /// 能力不存在。
    CapabilityNotFound = -32002,
    /// 权限不足。
    PermissionDenied = -32003,
    /// 调用超时。
    Timeout = -32004,
    /// 调用已取消。
    Cancelled = -32005,
    /// 工具启动失败。
    ToolStartFailed = -32006,
    /// 工具异常退出。
    ToolCrashed = -32007,
    /// 工具当前不可用。
    ToolUnavailable = -32008,
    /// 协议主版本不兼容。
    ProtocolVersionMismatch = -32009,
    /// 离线时无法完成操作。
    OfflineUnavailable = -32010,
    /// JSON Schema 校验失败。
    SchemaValidationFailed = -32011,
}

impl ErrorCode {
    /// 返回数值码。
    #[must_use]
    pub const fn code(self) -> i32 {
        self as i32
    }
}

/// 两段式协议版本。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ProtocolVersion {
    /// 主版本。
    pub major: u16,
    /// 次版本。
    pub minor: u16,
}

impl ProtocolVersion {
    /// 创建版本。
    #[must_use]
    pub const fn new(major: u16, minor: u16) -> Self {
        Self { major, minor }
    }
    /// 同主版本时取双方较小次版本；主版本不同则拒绝。
    #[must_use]
    pub const fn negotiate(self, peer: Self) -> Option<Self> {
        if self.major != peer.major {
            None
        } else if self.minor < peer.minor {
            Some(self)
        } else {
            Some(peer)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn json_rpc_messages_round_trip() {
        let messages = [
            serde_json::to_value(Request::new(
                "hub.invoke",
                serde_json::json!({"capability":"x"}),
                RequestId::Number(1),
            ))
            .unwrap(),
            serde_json::to_value(Request::notification(
                "$/progress",
                serde_json::json!({"value":0.5}),
            ))
            .unwrap(),
            serde_json::to_value(Response {
                jsonrpc: JSONRPC_VERSION.into(),
                result: serde_json::json!({"ok":true}),
                id: RequestId::String("a".into()),
            })
            .unwrap(),
            serde_json::to_value(ErrorResponse {
                jsonrpc: JSONRPC_VERSION.into(),
                error: RpcError::business(ErrorCode::ToolNotFound, "missing"),
                id: Some(RequestId::Number(2)),
            })
            .unwrap(),
        ];
        for value in messages {
            let decoded: Message = serde_json::from_value(value.clone()).unwrap();
            assert_eq!(serde_json::to_value(decoded).unwrap(), value);
        }
    }
    #[test]
    fn version_negotiation_has_three_outcomes() {
        let local = ProtocolVersion::new(1, 4);
        assert_eq!(
            local.negotiate(ProtocolVersion::new(1, 2)),
            Some(ProtocolVersion::new(1, 2))
        );
        assert_eq!(local.negotiate(ProtocolVersion::new(1, 7)), Some(local));
        assert_eq!(local.negotiate(ProtocolVersion::new(2, 0)), None);
    }
}
