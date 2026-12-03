//! 可信本地管理通道发行UI调用会话；这些凭证不能返回iframe或进入普通快照。
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
/// 界面贡献的安装归属类型，工具与插件命名空间不混用。
pub enum UiOwnerKind {
    /// 当前安装工具版本。
    Tool,
    /// 已登记且实际启用的插件。
    Plugin,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
/// 宿主从安装目录解析的owner标识，不携带包路径或权限。
pub struct UiOwner {
    /// 安装类型。
    pub kind: UiOwnerKind,
    /// 工具或插件ID。
    pub id: String,
}
/// 可信宿主所装配当前版本的只读面板声明，不携带入口/路径/调用凭据或授权。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UiPanelDescriptor {
    /// 可信安装归属；插件还必须实际启用/运行且完整descriptor一致。
    pub owner: UiOwner,
    /// 实际装配并与当前登记一致的版本。
    pub owner_version: String,
    /// 来自该版本清单的唯一贡献点标识。
    pub contribution_id: String,
    /// 清单标题，仅可作文本呈现，不是 HTML。
    pub title: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
/// 可信management会话申请单frame受限caller。
pub struct AdminUiMountParams {
    /// 缺省 panel 保持旧请求，不给旧请求隐式 menu/`tool_action` 语义。
    #[serde(default, skip_serializing_if = "crate::UiContributionKind::is_panel")]
    pub contribution_kind: crate::UiContributionKind,
    /// 新kind必须提交当前描述的owner版本；旧panel可省略。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_version: Option<String>,
    /// 仅 `tool_action` 必须存在，绑定真实工具 current 版本，不增加权限。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_context: Option<crate::UiToolContext>,
    /// 安装归属。
    pub owner: UiOwner,
    /// 必须存在于当前可信清单的贡献ID。
    pub contribution_id: String,
    /// 本次frame标识，小写UUID v4。
    pub frame_id: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
/// 撤销必须匹配发行management会话与frame的上下文。
pub struct AdminUiUnmountParams {
    /// 宿主发行的上下文ID。
    pub context_id: String,
    /// 发行时绑定的frame标识。
    pub frame_id: String,
}
#[derive(Clone, Serialize, Deserialize, JsonSchema)]
/// 仅送达native的发行结果，不能透传iframe或公开快照。
pub struct AdminUiMountResult {
    /// 实际清单种类；旧daemon缺省panel，不得当menu成功。
    #[serde(default, skip_serializing_if = "crate::UiContributionKind::is_panel")]
    pub contribution_kind: crate::UiContributionKind,
    /// 发行时绑定的工具上下文。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_context: Option<crate::UiToolContext>,
    /// 宿主随机上下文ID。
    pub context_id: String,
    /// 绑定的frame标识。
    pub frame_id: String,
    /// 独立审计身份，不是工具provider或管理身份。
    pub caller_id: String,
    /// 仅发往可信native的独立单次握手凭据，不是daemon或tool token。
    pub token: String,
    /// 单次握手的回环地址。
    pub host: String,
    /// 本次临时监听端口。
    pub port: u16,
    /// 可信当前安装版本。
    pub owner_version: String,
    /// 包内相对入口，不是本机绝对路径。
    pub entry: String,
    /// 清单与已安装版本匹配的能力；实际调用还受core策略与Schema约束。
    pub allowed_capabilities: Vec<String>,
}
impl std::fmt::Debug for AdminUiMountResult {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AdminUiMountResult")
            .field("context_id", &self.context_id)
            .field("token", &"[REDACTED]")
            .finish_non_exhaustive()
    }
}
