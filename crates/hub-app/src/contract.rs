//! 与前端 desktop-contract.ts/model.ts 对应的封闭请求合同。
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BridgeError {
    pub code: String,
    pub message: Box<str>,
    pub operation: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub operation_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub invocation_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rpc_code: Option<i32>,
}
impl BridgeError {
    #[must_use]
    pub fn new(code: &str, message: &str) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            rpc_code: None,
            operation: "native".into(),
            operation_id: None,
            invocation_id: None,
        }
    }
    #[must_use]
    pub fn context(mut self, operation: &str, id: Option<&str>, invocation: bool) -> Self {
        self.operation = operation.into();
        self.operation_id = id.map(str::to_owned);
        self.invocation_id = id.filter(|_| invocation).map(str::to_owned);
        self
    }
    #[must_use]
    pub fn rpc(mut self, code: i32) -> Self {
        self.rpc_code = Some(code);
        self
    }
}
impl std::fmt::Display for BridgeError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.code, self.message)
    }
}
impl std::error::Error for BridgeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ToolFolderKind {
    Release,
    Repo,
    Userdata,
    Cache,
}

impl ToolFolderKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Release => "release",
            Self::Repo => "repo",
            Self::Userdata => "userdata",
            Self::Cache => "cache",
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Operation {
    #[serde(rename = "catalog.get")]
    CatalogGet {},
    #[serde(rename = "catalog.source.add")]
    CatalogSourceAdd {
        #[serde(rename = "operationId")]
        operation_id: String,
        source: hub_plugins::catalog::CatalogSourceConfig,
    },
    #[serde(rename = "catalog.source.remove")]
    CatalogSourceRemove {
        #[serde(rename = "operationId")]
        operation_id: String,
        #[serde(rename = "sourceId")]
        source_id: String,
        revision: String,
    },
    #[serde(rename = "catalog.refresh")]
    CatalogRefresh {
        #[serde(rename = "operationId")]
        operation_id: String,
        #[serde(rename = "sourceId")]
        source_id: String,
    },
    #[serde(rename = "catalog.set-preferences")]
    CatalogSetPreferences {
        #[serde(rename = "operationId")]
        operation_id: String,
        #[serde(rename = "toolId")]
        tool_id: String,
        preference: hub_plugins::data_local::DirectoryPreferencePatch,
    },
    #[serde(rename = "plugin.settings.get")]
    PluginSettingsGet {
        #[serde(rename = "pluginId")]
        plugin_id: String,
        #[serde(rename = "contributionId")]
        contribution_id: String,
    },
    #[serde(rename = "plugin.settings.set")]
    PluginSettingsSet {
        #[serde(rename = "operationId")]
        operation_id: String,
        #[serde(rename = "pluginId")]
        plugin_id: String,
        #[serde(rename = "contributionId")]
        contribution_id: String,
        settings: crate::PluginSettingsInput,
    },
    #[serde(rename = "ui.mount")]
    UiMount(crate::UiMountRequest),
    #[serde(rename = "ui.request")]
    UiRequest(crate::UiRequest),
    #[serde(rename = "ui.unmount")]
    UiUnmount { binding: crate::UiBinding },
    #[serde(rename = "snapshot.refresh")]
    SnapshotRefresh {},
    #[serde(rename = "plugin.set-enabled")]
    PluginSetEnabled {
        #[serde(rename = "operationId")]
        operation_id: String,
        #[serde(rename = "pluginId")]
        plugin_id: String,
        enabled: bool,
    },
    #[serde(rename = "tool.invoke")]
    ToolInvoke {
        #[serde(rename = "invocationId")]
        invocation_id: String,
        capability: String,
        input: Value,
        #[serde(rename = "timeoutMs")]
        timeout_ms: Option<u64>,
    },
    #[serde(rename = "call.cancel")]
    CallCancel {
        #[serde(rename = "invocationId")]
        invocation_id: String,
    },
    #[serde(rename = "tool.upgrade")]
    ToolUpgrade {
        #[serde(rename = "operationId")]
        operation_id: String,
        #[serde(rename = "toolId")]
        tool_id: String,
    },
    #[serde(rename = "tool.check-update")]
    ToolCheckUpdate {
        #[serde(rename = "operationId")]
        operation_id: String,
        #[serde(rename = "toolId")]
        tool_id: String,
    },
    #[serde(rename = "tool.rollback")]
    ToolRollback {
        #[serde(rename = "operationId")]
        operation_id: String,
        #[serde(rename = "toolId")]
        tool_id: String,
    },
    #[serde(rename = "tool.uninstall")]
    ToolUninstall {
        #[serde(rename = "operationId")]
        operation_id: String,
        #[serde(rename = "toolId")]
        tool_id: String,
    },
    #[serde(rename = "tool.install")]
    ToolInstall {
        #[serde(rename = "operationId")]
        operation_id: String,
        source: InstallSource,
    },
    #[serde(rename = "storage.gc")]
    StorageGc {
        #[serde(rename = "operationId")]
        operation_id: String,
    },
    #[serde(rename = "storage.clear-cache")]
    StorageClearCache {
        #[serde(rename = "operationId")]
        operation_id: String,
    },
    #[serde(rename = "storage.usage")]
    StorageUsage {},
    #[serde(rename = "tool.start")]
    ToolStart {
        #[serde(rename = "operationId")]
        operation_id: String,
        #[serde(rename = "toolId")]
        tool_id: String,
    },
    #[serde(rename = "tool.open-folder")]
    ToolOpenFolder {
        #[serde(rename = "toolId")]
        tool_id: String,
        #[serde(default)]
        folder: Option<ToolFolderKind>,
    },
    #[serde(rename = "tool.set-run-source")]
    ToolSetRunSource {
        #[serde(rename = "toolId")]
        tool_id: String,
        #[serde(rename = "runSource")]
        run_source: hub_plugins::tool_layout::RunSource,
    },
    #[serde(rename = "call.logs")]
    CallLogs {
        #[serde(rename = "invocationId")]
        invocation_id: String,
    },
    #[serde(rename = "settings.update")]
    SettingsUpdate {
        settings: crate::settings::LocalSettingsPatch,
    },
    #[serde(rename = "settings.set-language")]
    SettingsSetLanguage { language: String },
    #[serde(rename = "directory.get")]
    DirectoryGet {},
    #[serde(rename = "directory.set-preferences")]
    DirectorySetPreferences {
        #[serde(rename = "toolId")]
        tool_id: String,
        #[serde(default, deserialize_with = "present")]
        pinned: Option<bool>,
        #[serde(default, deserialize_with = "present")]
        order: Option<u32>,
        #[serde(default, deserialize_with = "present")]
        visible: Option<bool>,
    },
    #[serde(rename = "autostart.get")]
    AutostartGet {},
    #[serde(rename = "autostart.set")]
    AutostartSet { enabled: bool },
    #[serde(rename = "credential.status")]
    CredentialStatus { repository: String },
    #[serde(rename = "credential.save")]
    CredentialSave {
        repository: String,
        token: crate::credential::SecretToken,
    },
    #[serde(rename = "credential.remove")]
    CredentialRemove { repository: String },
    #[serde(rename = "app.request-exit")]
    AppRequestExit {},
    #[serde(rename = "app.exit")]
    AppExit {
        #[serde(rename = "stopOwned")]
        stop_owned: bool,
    },
}
fn present<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
) -> Result<Option<T>, D::Error> {
    T::deserialize(deserializer).map(Some)
}
#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum InstallSource {
    Github {
        url: String,
        revision: Option<String>,
        #[serde(default, rename = "authMode")]
        auth_mode: hub_plugins::source_github::GithubAuthMode,
    },
    Local {
        path: String,
    },
    Catalog {
        #[serde(rename = "sourceId")]
        source_id: String,
        #[serde(rename = "observationId")]
        observation_id: String,
        version: String,
        #[serde(rename = "toolId")]
        tool_id: String,
    },
}
impl InstallSource {
    /// # Errors
    /// 地址含凭据、不是GitHub仓库或ref无效时拒绝。
    pub fn github_source(self) -> Result<String, BridgeError> {
        let Self::Github { url, revision, .. } = self else {
            return Err(BridgeError::new(
                "unavailable",
                "本地安装需要原生选择器授权，目录源安装尚未接通",
            ));
        };
        let parsed = url::Url::parse(&url)
            .map_err(|_| BridgeError::new("invalid_input", "GitHub地址无效"))?;
        let raw_path = url
            .split_once("://")
            .and_then(|(_, authority)| authority.find('/').map(|index| &authority[index..]));
        if parsed.scheme() != "https"
            || parsed.host_str() != Some("github.com")
            || !parsed.username().is_empty()
            || parsed.password().is_some()
            || parsed.port().is_some()
            || parsed.query().is_some()
            || parsed.fragment().is_some()
            || raw_path != Some(parsed.path())
            || url.contains(['\\', '%'])
        {
            return Err(BridgeError::new(
                "invalid_input",
                "仅接受不含凭据的https://github.com/owner/repo地址",
            ));
        }
        let repository = parsed.path().trim_matches('/').trim_end_matches(".git");
        let parts: Vec<_> = repository.split('/').collect();
        if parts.len() != 2 || parts.iter().any(|part| validate_id(part).is_err()) {
            return Err(BridgeError::new(
                "invalid_input",
                "GitHub地址必须包含owner/repo",
            ));
        }
        let Some(revision) = revision else {
            return Ok(format!("https://github.com/{repository}"));
        };
        if revision.is_empty()
            || revision.len() > 200
            || revision.contains("..")
            || !revision
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '/'))
        {
            return Err(BridgeError::new("invalid_input", "Git ref无效"));
        }
        Ok(format!("https://github.com/{repository}#{revision}"))
    }
}
/// # Errors
/// ID不能用作安全路径组件时拒绝。
pub fn validate_id(value: &str) -> Result<(), BridgeError> {
    if value.is_empty()
        || value.len() > 200
        || value.starts_with('-')
        || value.contains("..")
        || !value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
    {
        return Err(BridgeError::new(
            "invalid_input",
            "ID只能包含字母数字、点、连字符、下划线",
        ));
    }
    Ok(())
}
/// 原生事件的会话与序号；data 仅由封闭操作产生。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UiEvent {
    #[serde(rename = "type")]
    pub kind: String,
    pub session_id: String,
    pub sequence: u64,
    #[serde(flatten)]
    pub data: Value,
}
/// # Errors
/// 不是规范小写UUID v4时拒绝。
pub fn validate_uuid(value: &str) -> Result<(), BridgeError> {
    let id = uuid::Uuid::parse_str(value)
        .map_err(|_| BridgeError::new("invalid_input", "操作ID必须是规范小写UUID v4"))?;
    if id.get_version_num() != 4 || id.to_string() != value {
        return Err(BridgeError::new(
            "invalid_input",
            "操作ID必须是规范小写UUID v4",
        ));
    }
    Ok(())
}
impl Operation {
    #[must_use]
    pub fn name(&self) -> &'static str {
        match self {
            Self::CatalogGet {} => "catalog.get",
            Self::CatalogSourceAdd { .. } => "catalog.source.add",
            Self::CatalogSourceRemove { .. } => "catalog.source.remove",
            Self::CatalogRefresh { .. } => "catalog.refresh",
            Self::CatalogSetPreferences { .. } => "catalog.set-preferences",
            Self::PluginSettingsGet { .. } => "plugin.settings.get",
            Self::PluginSettingsSet { .. } => "plugin.settings.set",
            Self::UiMount(_) => "ui.mount",
            Self::UiRequest(_) => "ui.request",
            Self::UiUnmount { .. } => "ui.unmount",
            Self::SnapshotRefresh {} => "snapshot.refresh",
            Self::ToolInvoke { .. } => "tool.invoke",
            Self::CallCancel { .. } => "call.cancel",
            Self::CallLogs { .. } => "call.logs",
            Self::PluginSetEnabled { .. } => "plugin.set-enabled",
            Self::ToolInstall { .. } => "tool.install",
            Self::ToolUpgrade { .. } => "tool.upgrade",
            Self::ToolCheckUpdate { .. } => "tool.check-update",
            Self::ToolRollback { .. } => "tool.rollback",
            Self::ToolUninstall { .. } => "tool.uninstall",
            Self::StorageGc { .. } => "storage.gc",
            Self::StorageClearCache { .. } => "storage.clear-cache",
            Self::StorageUsage {} => "storage.usage",
            Self::ToolStart { .. } => "tool.start",
            Self::ToolOpenFolder { .. } => "tool.open-folder",
            Self::ToolSetRunSource { .. } => "tool.set-run-source",
            Self::SettingsUpdate { .. } => "settings.update",
            Self::SettingsSetLanguage { .. } => "settings.set-language",
            Self::DirectoryGet {} => "directory.get",
            Self::DirectorySetPreferences { .. } => "directory.set-preferences",
            Self::AutostartGet {} => "autostart.get",
            Self::AutostartSet { .. } => "autostart.set",
            Self::CredentialStatus { .. } => "credential.status",
            Self::CredentialSave { .. } => "credential.save",
            Self::CredentialRemove { .. } => "credential.remove",
            Self::AppRequestExit {} => "app.request-exit",
            Self::AppExit { .. } => "app.exit",
        }
    }
}
