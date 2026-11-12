//! HUB 的共享协议基础类型。

use serde::{Deserialize, Serialize};

/// JSON-RPC 2.0 协议标识。
pub const JSONRPC_VERSION: &str = "2.0";

/// JSON-RPC 请求。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Request<P = serde_json::Value> {
    /// 协议版本，固定为 `2.0`。
    pub jsonrpc: String,
    /// 方法名。
    pub method: String,
    /// 可选参数。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub params: Option<P>,
    /// 请求标识；缺省时按通知处理。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<RequestId>,
}

/// JSON-RPC 请求标识。
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(untagged)]
pub enum RequestId {
    /// 整数标识。
    Number(i64),
    /// 字符串标识。
    String(String),
}

/// JSON-RPC 成功响应。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Response<R = serde_json::Value> {
    /// 协议版本，固定为 `2.0`。
    pub jsonrpc: String,
    /// 方法结果。
    pub result: R,
    /// 对应请求标识。
    pub id: RequestId,
}

/// JSON-RPC 错误对象。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RpcError {
    /// 错误码。
    pub code: i32,
    /// 可读错误消息。
    pub message: String,
    /// 可选结构化详情。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<serde_json::Value>,
}

/// HUB 业务错误码。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum ErrorCode {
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
    /// Schema 校验失败。
    SchemaValidationFailed = -32011,
}

/// 两段式协议版本。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProtocolVersion {
    /// 主版本；不同主版本不兼容。
    pub major: u16,
    /// 次版本。
    pub minor: u16,
}

impl ProtocolVersion {
    /// 创建协议版本。
    #[must_use]
    pub const fn new(major: u16, minor: u16) -> Self {
        Self { major, minor }
    }

    /// 与对端协商，主版本不同则返回 `None`。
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
