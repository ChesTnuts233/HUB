//! 公开桌面UI合同；私有management票据不属于这些类型。
use crate::BridgeError;
use hub_protocol::{UiOwner, method};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{fmt, io, time::Duration};

pub const UI_METHODS: [&str; 4] = [
    "catalog.list",
    "catalog.describe",
    "tool.invoke",
    "call.cancel",
];
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UiMountRequest {
    #[serde(default)]
    pub contribution_kind: hub_protocol::UiContributionKind,
    #[serde(default)]
    pub owner_version: Option<String>,
    #[serde(default)]
    pub tool_context: Option<hub_protocol::UiToolContext>,
    pub owner: UiOwner,
    pub contribution_id: String,
    pub frame_id: String,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UiBinding {
    pub context_id: String,
    pub frame_id: String,
    pub nonce: String,
    pub session_id: String,
    pub owner_version: String,
}
impl fmt::Debug for UiBinding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UiBinding")
            .field("context_id", &self.context_id)
            .field("nonce", &"[REDACTED]")
            .finish_non_exhaustive()
    }
}
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UiCall {
    pub id: String,
    pub method: String,
    pub params: Value,
}
/// 使用显式binding分组，避免flatten与拒绝未知字段的组合留下边界缺口。
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UiRequest {
    pub binding: UiBinding,
    pub call: UiCall,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UiMountReceipt {
    pub contribution_kind: hub_protocol::UiContributionKind,
    pub placement: &'static str,
    pub tool_context: Option<hub_protocol::UiToolContext>,
    pub kind: &'static str,
    pub binding: UiBinding,
    pub owner: UiOwner,
    pub contribution_id: String,
    pub entry_url: String,
    pub allowed_methods: Vec<String>,
    pub allowed_capabilities: Vec<String>,
}
impl fmt::Debug for UiMountReceipt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UiMountReceipt")
            .field("binding", &self.binding)
            .finish_non_exhaustive()
    }
}

pub(crate) fn bounded_size(value: &impl Serialize, limit: usize) -> Result<usize, BridgeError> {
    struct Counter {
        bytes: usize,
        limit: usize,
    }
    impl io::Write for Counter {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            if bytes.len() > self.limit.saturating_sub(self.bytes) {
                return Err(io::Error::other("UI message budget exceeded"));
            }
            self.bytes += bytes.len();
            Ok(bytes.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let mut counter = Counter { bytes: 0, limit };
    serde_json::to_writer(&mut counter, value)
        .map_err(|_| BridgeError::new("invalid_input", "工具界面消息超出大小限制"))?;
    Ok(counter.bytes)
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct List {
    category: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Describe {
    capability: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Invoke {
    capability: String,
    input: Value,
    timeout_ms: Option<u64>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Cancel {
    invocation_id: String,
}
fn parse<T: serde::de::DeserializeOwned>(value: Value) -> Result<T, BridgeError> {
    serde_json::from_value(value)
        .map_err(|_| BridgeError::new("invalid_input", "工具界面参数无效或包含未知字段"))
}
impl UiCall {
    pub(crate) fn wire(
        &self,
        scope: &[String],
    ) -> Result<(&'static str, Value, Duration), BridgeError> {
        bounded_size(self, 512 * 1024)?;
        crate::validate_uuid(&self.id)?;
        let allowed = |capability: &str| {
            if scope.iter().any(|allowed| allowed == capability) {
                Ok(())
            } else {
                Err(BridgeError::new("permission", "能力不在本界面授权范围内"))
            }
        };
        let (name, params, milliseconds) = match self.method.as_str() {
            "catalog.list" => {
                let params: List = parse(self.params.clone())?;
                if params
                    .category
                    .as_ref()
                    .is_some_and(|value| value.len() > 128)
                {
                    return Err(BridgeError::new("invalid_input", "分类字段过长"));
                }
                (
                    method::CATALOG_LIST,
                    json!({"category":params.category}),
                    5000,
                )
            }
            "catalog.describe" => {
                let params: Describe = parse(self.params.clone())?;
                allowed(&params.capability)?;
                (
                    method::CATALOG_DESCRIBE,
                    json!({"capability":params.capability}),
                    5000,
                )
            }
            "tool.invoke" => {
                let params: Invoke = parse(self.params.clone())?;
                allowed(&params.capability)?;
                bounded_size(&params.input, 256 * 1024)?;
                let budget = params.timeout_ms.unwrap_or(30_000);
                if !(1..=30_000).contains(&budget) {
                    return Err(BridgeError::new("invalid_input", "timeoutMs须为1–30000"));
                }
                (
                    method::INVOKE,
                    json!({"capability":params.capability,"input":params.input,"timeout_ms":budget}),
                    budget,
                )
            }
            "call.cancel" => {
                let params: Cancel = parse(self.params.clone())?;
                crate::validate_uuid(&params.invocation_id)?;
                (
                    method::CANCEL,
                    json!({"invocation_id":params.invocation_id}),
                    5000,
                )
            }
            _ => return Err(BridgeError::new("permission", "不允许此工具界面方法")),
        };
        Ok((name, params, Duration::from_millis(milliseconds)))
    }
}
