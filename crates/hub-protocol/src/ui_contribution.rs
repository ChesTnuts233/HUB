//! 三类页面贡献共用同一sandbox/caller；类型只决定可信父页的入口位置。
use crate::UiOwner;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// 已有清单支持的页面入口种类，不代表OS命令或额外权限。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum UiContributionKind {
    /// 兼容旧面板挂载请求。
    #[default]
    Panel,
    /// 可信主界面的扩展菜单入口，点击后仍挂载受限页面。
    Menu,
    /// 工具上下文菜单入口，绑定一个实际安装版本。
    ToolAction,
}
impl UiContributionKind {
    /// 旧panel请求省略新字段，保持原序列化形状。
    #[must_use]
    pub fn is_panel(&self) -> bool {
        *self == Self::Panel
    }

    /// 父页入口位置，不用于发行权限或执行系统命令。
    #[must_use]
    pub fn placement(self) -> &'static str {
        match self {
            Self::Panel => "panel",
            Self::Menu => "main-menu",
            Self::ToolAction => "tool-context",
        }
    }
}
impl TryFrom<&str> for UiContributionKind {
    type Error = &'static str;
    fn try_from(value: &str) -> Result<Self, Self::Error> {
        match value {
            "panel" => Ok(Self::Panel),
            "menu" => Ok(Self::Menu),
            "tool_action" => Ok(Self::ToolAction),
            _ => Err("unsupported UI contribution kind"),
        }
    }
}

/// 显式选中的已安装工具上下文；不是caller身份或新增授权。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UiToolContext {
    /// 实际工具ID，工具owner只可绑定自身；插件还须有明确requires目标。
    pub tool_id: String,
    /// 必须与 `DataProvider` current 及 daemon 装配版本一致。
    pub version: String,
}

/// 来自实际运行/安装清单的只读入口；不携带资源/路径/凭据或权限授权。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UiContributionDescriptor {
    /// 安装归属，插件必须绑定实际启用的完整运行身份。
    pub owner: UiOwner,
    /// 实际装配并与当前安装一致的版本。
    pub owner_version: String,
    /// 清单贡献ID；同owner内必须唯一。
    pub contribution_id: String,
    /// 可信清单种类，不由iframe自报。
    pub kind: UiContributionKind,
    /// 仅普通文本呈现的标题。
    pub title: String,
    /// 仅 `tool_action` 使用：工具 owner 自身，或插件明确 requires 且实际装配的目标。
    /// 此列表只允许选择挂载上下文，调用仍经core实际策略/Schema。
    pub eligible_tool_ids: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn kinds_only_select_parent_placement_and_context_rejects_extra_authority() {
        assert_eq!(
            UiContributionKind::try_from("panel").unwrap().placement(),
            "panel"
        );
        assert_eq!(
            UiContributionKind::try_from("menu").unwrap().placement(),
            "main-menu"
        );
        assert_eq!(
            UiContributionKind::try_from("tool_action")
                .unwrap()
                .placement(),
            "tool-context"
        );
        assert!(UiContributionKind::try_from("shell").is_err());
        assert!(serde_json::from_value::<UiToolContext>(serde_json::json!({"toolId":"com.example.tool","version":"1.0.0","caller":"com.hub.cli"})).is_err());
    }
    #[test]
    fn legacy_panel_mount_shape_is_unchanged_and_all_kind_status_is_distinguishable() {
        let legacy = serde_json::json!({"owner":{"kind":"tool","id":"com.example.tool"},"contribution_id":"main","frame_id":"old-frame"});
        let parsed: crate::AdminUiMountParams = serde_json::from_value(legacy.clone()).unwrap();
        assert_eq!(parsed.contribution_kind, UiContributionKind::Panel);
        assert!(parsed.owner_version.is_none());
        assert!(parsed.tool_context.is_none());
        assert_eq!(serde_json::to_value(parsed).unwrap(), legacy);
        let legacy = serde_json::json!({"connected_tools":[],"plugins":[],"idle_timeout_ms":100,"log_level":"info"});
        let mut status: crate::AdminStatusResult = serde_json::from_value(legacy.clone()).unwrap();
        assert!(status.ui_contribution_descriptors.is_none());
        status.ui_contribution_descriptors = Some(Vec::new());
        let value = serde_json::to_value(status).unwrap();
        assert_eq!(value["ui_contribution_descriptors"], serde_json::json!([]));
        assert!(legacy.get("ui_contribution_descriptors").is_none());
    }
}
