//! 普通插件配置显式读/异步写；值不进入snapshot和操作终态。
use crate::{BridgeError, DesktopBridge};
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::Duration;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginSettingsInput {
    pub owner_version: String,
    pub expected_revision: u64,
    pub expected_schema: Value,
    pub value: Value,
}
impl std::fmt::Debug for PluginSettingsInput {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        output
            .debug_struct("PluginSettingsInput")
            .field("value", &"[REDACTED]")
            .finish_non_exhaustive()
    }
}
impl PluginSettingsInput {
    pub(crate) fn validate(&self) -> Result<(), BridgeError> {
        if self.owner_version.is_empty()
            || self.owner_version.len() > 128
            || self.expected_revision > (u64::MAX >> 1)
            || serde_json::to_vec(&self.expected_schema).map_or(true, |bytes| bytes.len() > 65_536)
            || serde_json::to_vec(&self.value).map_or(true, |bytes| bytes.len() > 16_384)
        {
            return Err(BridgeError::new(
                "invalid_input",
                "插件设置字段或大小预算无效",
            ));
        }
        Ok(())
    }
}
impl DesktopBridge {
    pub(crate) async fn plugin_settings_get(
        &self,
        plugin: &str,
        contribution: &str,
    ) -> Result<Value, BridgeError> {
        crate::validate_id(plugin)?;
        crate::validate_id(contribution)?;
        let client = self.connect().await?;
        let response = client
            .request(
                hub_protocol::method::ADMIN_PLUGIN_SETTINGS_GET,
                json!({"id":plugin,"contribution_id":contribution}),
                Duration::from_secs(25),
            )
            .await;
        client.close().await;
        let response: hub_protocol::AdminPluginSettingsResult =
            serde_json::from_value(response?)
                .map_err(|_| BridgeError::new("invalid_response", "插件设置读取响应无效"))?;
        Ok(
            json!({"kind":"plugin-settings","pluginId":response.id,"contributionId":response.contribution_id,
            "ownerVersion":response.owner_version,"revision":response.revision,"savedVersion":response.saved_version,
            "schema":response.schema,"value":response.value,"valid":response.valid,"schemaMatches":response.schema_matches,
            "restartRequired":response.restart_required,"applyState":response.apply_state}),
        )
    }
    pub(crate) async fn plugin_settings_set(
        &self,
        plugin: String,
        contribution: String,
        input: PluginSettingsInput,
    ) -> Result<Value, BridgeError> {
        let client = self.connect().await?;
        let response=client.request(hub_protocol::method::ADMIN_PLUGIN_SETTINGS_SET,
            json!({"id":plugin,"contribution_id":contribution,"owner_version":input.owner_version,
                "expected_revision":input.expected_revision,"expected_schema":input.expected_schema,"value":input.value}),Duration::from_secs(25)).await;
        client.close().await;
        let response = response.map_err(|error| {
            let mut error = BridgeError::from(error);
            if error.rpc_code == Some(-32603) {
                BridgeError::new(
                    "storage_error",
                    "插件设置持久任务失败，请重新读取确认保存状态",
                )
                .rpc(-32603)
            } else {
                if matches!(
                    error.code.as_str(),
                    "offline" | "timeout" | "invalid_response"
                ) {
                    error.message =
                        "插件设置保存状态未确认，请重新读取设置，不要自动重复保存".into();
                }
                error
            }
        })?;
        if response["id"] != plugin
            || response["contribution_id"] != contribution
            || response["owner_version"] != input.owner_version
            || response["revision"].as_u64() != input.expected_revision.checked_add(1)
            || !response["restart_required"].is_boolean()
            || !matches!(
                response["apply_state"].as_str(),
                Some("stopped" | "running-current" | "restart-required")
            )
        {
            return Err(BridgeError::new(
                "invalid_response",
                "插件设置保存回执无效，请重新读取确认保存状态",
            ));
        }
        Ok(
            json!({"kind":"plugin-settings-updated","pluginId":response["id"],"contributionId":response["contribution_id"],
            "ownerVersion":response["owner_version"],"revision":response["revision"],
            "restartRequired":response["restart_required"],"applyState":response["apply_state"]}),
        )
    }
}
