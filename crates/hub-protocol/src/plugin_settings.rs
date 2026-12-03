//! 可信本地管理通道的插件普通设置；不供受限UI caller调用。
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
/// 不含Schema/路径/值的普通设置入口。
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct PluginSettingsDescriptor {
    /// 可信贡献ID。
    pub id: String,
    /// 可信显示标题。
    pub title: String,
}

/// 读取一个可信清单声明的设置贡献。
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AdminPluginSettingsGetParams {
    /// 插件ID。
    pub id: String,
    /// 设置贡献ID。
    pub contribution_id: String,
}
/// 替换一个普通配置；不派生Debug，以免日志输出用户值。
#[derive(Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AdminPluginSettingsSetParams {
    /// 插件ID。
    pub id: String,
    /// 设置贡献ID。
    pub contribution_id: String,
    /// get时观察到的可信owner版本。
    pub owner_version: String,
    /// get时观察到的修订号，0表示尚无保存记录。
    pub expected_revision: u64,
    /// get返回的原Schema，以完整JSON等值防同版本Schema变化；不是权限授予。
    pub expected_schema: Value,
    /// 完整替换的普通设置值；不允许凭据字段。
    pub value: Value,
}
/// 显式get结果，不进入普通status/snapshot或操作终态日志。
#[derive(Clone, Serialize, Deserialize, JsonSchema)]
pub struct AdminPluginSettingsResult {
    /// 插件ID。
    pub id: String,
    /// 设置贡献ID。
    pub contribution_id: String,
    /// 当前可信清单版本。
    pub owner_version: String,
    /// 实际普通值与Schema整体原子记录的修订号。
    pub revision: u64,
    /// 先前保存时的版本；未保存时为空。
    pub saved_version: Option<String>,
    /// 当前包内Schema。
    pub schema: Value,
    /// 当前保存值，不自动填default或丢弃未知旧字段。
    pub value: Value,
    /// 保存值是否满足当前Schema。
    pub valid: bool,
    /// 保存时的 JSON Schema 是否等于当前定义。
    pub schema_matches: bool,
    /// 插件正在运行且其实际启动配置/Schema与当前期望不同。
    pub restart_required: bool,
    /// running-current/restart-required/stopped三种实际应用状态。
    pub apply_state: String,
}
