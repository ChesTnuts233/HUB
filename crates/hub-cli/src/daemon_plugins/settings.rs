//! 可信插件设置：包内Schema、独立普通值存储、真实启动配置身份。
use super::PluginSupervisor;
use hub_plugins::plugin_settings::{SettingsOwner, SettingsSchema, SettingsStore};
use hub_protocol::{
    AdminPluginSettingsGetParams, AdminPluginSettingsResult, AdminPluginSettingsSetParams,
    ErrorCode, PluginManifest, RpcError,
};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

pub(super) struct LaunchSettings {
    pub values: Value,
    pub identity: Value,
    pub descriptor: Value,
}
fn fail(code: ErrorCode, message: &str) -> RpcError {
    RpcError::business(code, message)
}
fn schema(root: &Path, manifest: &PluginManifest, id: &str) -> Result<SettingsSchema, RpcError> {
    let declaration = manifest
        .settings
        .iter()
        .find(|entry| entry.id == id)
        .ok_or_else(|| fail(ErrorCode::PermissionDenied, "设置贡献未在可信插件清单声明"))?;
    let bytes = hub_plugins::ui_resource::read_package_file(root, &declaration.schema, 65_536)
        .map_err(|_| fail(ErrorCode::ToolUnavailable, "插件设置Schema无法安全读取"))?;
    let value = serde_json::from_slice(&bytes)
        .map_err(|_| fail(ErrorCode::InvalidParams, "插件设置Schema不是合法JSON"))?;
    SettingsSchema::new(value).map_err(|message| fail(ErrorCode::InvalidParams, message))
}
fn store(home: &Path) -> Result<SettingsStore, RpcError> {
    SettingsStore::open(&home.join("data/plugin-settings.sqlite3"))
        .map_err(|message| fail(ErrorCode::InternalError, message))
}
pub(super) fn load_launch(
    home: &Path,
    root: &Path,
    manifest: &PluginManifest,
) -> Result<LaunchSettings, RpcError> {
    let mut values = json!({});
    let mut identity = json!({});
    if !manifest.settings.is_empty() {
        let store = store(home)?;
        for declaration in &manifest.settings {
            let schema = schema(root, manifest, &declaration.id)?;
            let saved = store
                .get(&manifest.plugin.id, &declaration.id, &schema)
                .map_err(|message| fail(ErrorCode::InternalError, message))?;
            if !saved.valid {
                return Err(fail(
                    ErrorCode::InvalidParams,
                    "插件设置未满足当前Schema，请显式保存后再启用",
                ));
            }
            values[&declaration.id] = saved.value.clone();
            identity[&declaration.id] = json!({"schema":schema.json(),"value":saved.value,"version":manifest.plugin.version});
        }
        if serde_json::to_vec(&values).map_or(true, |bytes| bytes.len() > 16_384) {
            return Err(fail(
                ErrorCode::InvalidParams,
                "插件合计启动设置超过16KiB预算",
            ));
        }
    }
    Ok(LaunchSettings {
        values,
        identity,
        descriptor: serde_json::to_value(manifest)
            .map_err(|_| fail(ErrorCode::InternalError, "插件清单编码失败"))?,
    })
}
impl PluginSupervisor {
    pub(super) async fn settings_descriptors(
        &self,
        id: &str,
    ) -> Result<Vec<hub_protocol::PluginSettingsDescriptor>, RpcError> {
        let (_, manifest) = self.settings_owner(id).await?;
        Ok(manifest
            .settings
            .into_iter()
            .map(|settings| hub_protocol::PluginSettingsDescriptor {
                id: settings.id,
                title: settings.title,
            })
            .collect())
    }
    async fn settings_owner(&self, id: &str) -> Result<(PathBuf, PluginManifest), RpcError> {
        let records = self
            .records()
            .await
            .map_err(|_| fail(ErrorCode::InternalError, "插件登记不可读"))?;
        let record = records
            .iter()
            .find(|record| record["id"] == id)
            .ok_or_else(|| fail(ErrorCode::PermissionDenied, "插件未登记"))?;
        let root = record["path"]
            .as_str()
            .map(PathBuf::from)
            .ok_or_else(|| fail(ErrorCode::PermissionDenied, "插件登记目录无效"))?;
        let root = std::fs::canonicalize(root)
            .map_err(|_| fail(ErrorCode::ToolUnavailable, "插件目录不可读"))?;
        let manifest = hub_protocol::load_plugin_manifest(root.join("hub.plugin.toml"))
            .map_err(|_| fail(ErrorCode::InvalidParams, "插件清单无效"))?;
        if manifest.plugin.id != id || record["version"] != manifest.plugin.version {
            return Err(fail(
                ErrorCode::PermissionDenied,
                "插件目录/登记版本与清单不一致",
            ));
        }
        if let Some(process) = self
            .plugins
            .get(id)
            .and_then(|plugin| plugin.process.as_ref())
        {
            if process.package_root != root
                || serde_json::to_value(&process.manifest).ok()
                    != serde_json::to_value(&manifest).ok()
            {
                return Err(fail(
                    ErrorCode::PermissionDenied,
                    "磁盘清单与实际运行插件不一致，请正式重新加载",
                ));
            }
        }
        Ok((root, manifest))
    }
    /// 显式读取可信贡献的普通设置及真实运行应用状态。
    ///
    /// # Errors
    /// 未登记、运行身份不符、贡献未声明、Schema或存储不可用时返回安全错误。
    pub async fn get_settings(
        &self,
        params: AdminPluginSettingsGetParams,
    ) -> Result<AdminPluginSettingsResult, RpcError> {
        let (root, manifest) = self.settings_owner(&params.id).await?;
        let home = self.home.clone();
        let id = params.id.clone();
        let contribution = params.contribution_id.clone();
        let version = manifest.plugin.version.clone();
        let (schema, saved) = tokio::task::spawn_blocking(move || {
            let schema = schema(&root, &manifest, &contribution)?;
            let saved = store(&home)?
                .get(&id, &contribution, &schema)
                .map_err(|message| fail(ErrorCode::InternalError, message))?;
            Ok::<_, RpcError>((schema, saved))
        })
        .await
        .map_err(|_| fail(ErrorCode::InternalError, "插件设置读取任务失败"))??;
        let running = self
            .plugins
            .get(&params.id)
            .filter(|plugin| plugin.process.is_some());
        let identity = json!({"schema":schema.json(),"value":saved.value,"version":version});
        let restart_required = running.is_some_and(|plugin| {
            plugin
                .applied_settings
                .as_ref()
                .and_then(|applied| applied.get(&params.contribution_id))
                != Some(&identity)
        });
        Ok(AdminPluginSettingsResult {
            id: params.id,
            contribution_id: params.contribution_id,
            owner_version: version,
            revision: saved.revision,
            saved_version: saved.saved_version,
            schema: schema.json().clone(),
            value: saved.value,
            valid: saved.valid,
            schema_matches: saved.schema_matches,
            restart_required,
            apply_state: if running.is_none() {
                "stopped"
            } else if restart_required {
                "restart-required"
            } else {
                "running-current"
            }
            .into(),
        })
    }
    /// 在持久事务中替换普通设置；不自动重启或热改正在运行的插件。
    ///
    /// # Errors
    /// 可信身份、Schema、修订、值或预算不符以及真实提交失败时返回安全错误。
    pub async fn set_settings(
        &mut self,
        params: AdminPluginSettingsSetParams,
    ) -> Result<Value, RpcError> {
        if serde_json::to_vec(&params.expected_schema).map_or(true, |bytes| bytes.len() > 65_536)
            || serde_json::to_vec(&params.value).map_or(true, |bytes| bytes.len() > 16_384)
        {
            return Err(fail(ErrorCode::InvalidParams, "插件设置请求超过预算"));
        }
        let (root, manifest) = self.settings_owner(&params.id).await?;
        if manifest.plugin.version != params.owner_version {
            return Err(fail(
                ErrorCode::InvalidParams,
                "插件版本已变化，请重新读取设置",
            ));
        }
        let home = self.home.clone();
        let request = params.clone();
        // 主循环等待真实blocking写入完成，不因RPC接收者断开而中断/丢弃commit。
        let (revision, identity) = tokio::task::spawn_blocking(move || {
            let schema = schema(&root, &manifest, &request.contribution_id)?;
            if schema.json() != &request.expected_schema {
                return Err(fail(
                    ErrorCode::InvalidParams,
                    "设置Schema已变化，请重新读取",
                ));
            }
            let mut store = store(&home)?;
            let mut combined = json!({});
            for entry in &manifest.settings {
                let current_schema = super::settings::schema(&root, &manifest, &entry.id)?;
                let value = if entry.id == request.contribution_id {
                    request.value.clone()
                } else {
                    store
                        .get(&request.id, &entry.id, &current_schema)
                        .map_err(|message| fail(ErrorCode::InternalError, message))?
                        .value
                };
                combined[&entry.id] = value;
            }
            if serde_json::to_vec(&combined).map_or(true, |bytes| bytes.len() > 16_384) {
                return Err(fail(
                    ErrorCode::InvalidParams,
                    "插件合计启动设置超过16KiB预算",
                ));
            }
            store
                .set(
                    SettingsOwner {
                        plugin: &request.id,
                        contribution: &request.contribution_id,
                        version: &request.owner_version,
                    },
                    &schema,
                    &request.value,
                    request.expected_revision,
                )
                .map(|saved| (saved.revision, json!({"schema":schema.json(),"value":saved.value,"version":request.owner_version})))
                .map_err(|message| {
                    let code = if matches!(
                        message,
                        "插件设置写入失败" | "插件设置读取失败" | "插件设置提交失败"
                    ) {
                        ErrorCode::InternalError
                    } else {
                        ErrorCode::InvalidParams
                    };
                    fail(code, message)
                })
        })
        .await
        .map_err(|_| fail(ErrorCode::InternalError, "插件设置保存任务失败"))??;
        // 提交后不再做可能失败的磁盘读取，避免已保存却因后读失败报成未保存。
        // 应用状态对比本次实际提交身份；外部清单的后续变化由下次get明确呈现。
        let running = self
            .plugins
            .get(&params.id)
            .filter(|plugin| plugin.process.is_some());
        let restart_required = running.is_some_and(|plugin| {
            plugin
                .applied_settings
                .as_ref()
                .and_then(|applied| applied.get(&params.contribution_id))
                != Some(&identity)
        });
        let apply_state = if running.is_none() {
            "stopped"
        } else if restart_required {
            "restart-required"
        } else {
            "running-current"
        };
        // 终态只有元数据，不把schema/普通值写入台账/日志/snapshot。
        Ok(
            json!({"id":params.id,"contribution_id":params.contribution_id,"owner_version":params.owner_version,
            "revision":revision,"restart_required":restart_required,"apply_state":apply_state}),
        )
    }
}
