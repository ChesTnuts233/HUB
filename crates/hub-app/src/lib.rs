//! 桌面原生桥：封闭操作、原生令牌、异步回执与会话台账。
#![allow(missing_docs)]
mod autostart;
mod catalog;
mod cli_process;
mod contract;
mod credential;
mod daemon;
pub mod desktop_language;
mod directory;
mod engine_logs;
mod language_api;
mod plugin_settings;
mod resources;
mod session;
mod settings;
mod snapshot;
mod storage;
mod system;
mod ui_api;
mod ui_assets;
mod ui_contributions;
pub mod ui_manager;
mod ui_scheme;
mod ui_transport;
mod updates;
pub use autostart::desktop_home;
pub use contract::*;
pub use plugin_settings::PluginSettingsInput;
pub use ui_api::{UiBinding, UiCall, UiMountReceipt, UiMountRequest, UiRequest};

use hub_sdk_rust::{EndpointInfo, HubClient, SdkError};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

pub type EventSink = Arc<dyn Fn(UiEvent) + Send + Sync>;
#[derive(Clone)]
pub struct DesktopBridge {
    home: PathBuf,
    cli: PathBuf,
    session: Arc<session::Session>,
    tasks: Arc<Mutex<HashMap<String, tokio::task::JoinHandle<()>>>>,
    transactions: Arc<tokio::sync::RwLock<()>>,
    daemon: Arc<tokio::sync::Mutex<Option<daemon::OwnedDaemon>>>,
    runtime_gate: Arc<tokio::sync::RwLock<()>>,
    snapshot_cache: Arc<Mutex<Option<snapshot::DesktopSnapshot>>>,
    call_client: Arc<tokio::sync::Mutex<Option<HubClient>>>,
    folder_opener: Arc<dyn system::FolderOpener>,
    autostart_provider: Arc<dyn autostart::AutostartProvider>,
    credential_store: Arc<dyn hub_plugins::credentials::CredentialStore>,
    closing: Arc<std::sync::atomic::AtomicBool>,
    ui_manager: Arc<ui_manager::UiManager>,
    updates: Arc<Mutex<updates::UpdateCache>>,
    storage: Arc<storage::StorageState>,
    catalog_summary: Arc<Mutex<Value>>,
    #[cfg(test)]
    storage_test_gate: Option<Arc<storage::TestGate>>,
    #[cfg(test)]
    update_result_gate: Option<Arc<daemon::TestGate>>,
    #[cfg(test)]
    settings_gate: Option<Arc<settings::SettingsGate>>,
    #[cfg(test)]
    startup_gate: Arc<Mutex<Option<Arc<daemon::TestGate>>>>,
    #[cfg(test)]
    offline_snapshot_gate: Arc<Mutex<Option<Arc<daemon::TestGate>>>>,
    #[cfg(test)]
    ready_probe_gate: Option<Arc<daemon::TestGate>>,
    #[cfg(test)]
    startup_ready_budget: Option<Duration>,
    #[cfg(test)]
    system_operation_budget: Option<Duration>,
}
impl DesktopBridge {
    #[must_use]
    pub fn new(home: PathBuf, cli: PathBuf, events: EventSink) -> Self {
        let session = Arc::new(session::Session::new(events));
        let ui_session = session.clone();
        let ui_manager = ui_manager::UiManager::new(
            home.clone(),
            session.snapshot().0,
            Arc::new(move |kind, data| ui_session.notify(kind, data)),
        );
        Self {
            home,
            cli,
            session,
            ui_manager,
            updates: Arc::default(),
            storage: Arc::default(),
            catalog_summary: Arc::new(Mutex::new(
                json!({"state":"not-loaded","sourceCount":null,"itemCount":null,"explicitRefreshOnly":true}),
            )),
            #[cfg(test)]
            storage_test_gate: None,
            #[cfg(test)]
            update_result_gate: None,
            tasks: Arc::default(),
            transactions: Arc::default(),
            daemon: Arc::default(),
            runtime_gate: Arc::default(),
            snapshot_cache: Arc::default(),
            call_client: Arc::default(),
            folder_opener: Arc::new(system::NativeFolderOpener),
            autostart_provider: Arc::new(autostart::NativeAutostart),
            credential_store: Arc::new(hub_plugins::credentials::SystemCredentialStore),
            closing: Arc::default(),
            #[cfg(test)]
            settings_gate: None,
            #[cfg(test)]
            startup_gate: Arc::default(),
            #[cfg(test)]
            offline_snapshot_gate: Arc::default(),
            #[cfg(test)]
            ready_probe_gate: None,
            #[cfg(test)]
            startup_ready_budget: None,
            #[cfg(test)]
            system_operation_budget: None,
        }
    }
    #[must_use]
    pub fn home(&self) -> &Path {
        &self.home
    }
    async fn connect(&self) -> Result<HubClient, BridgeError> {
        let endpoint: EndpointInfo = self.endpoint().await?;
        let address: std::net::IpAddr = endpoint
            .host
            .parse()
            .map_err(|_| BridgeError::new("permission", "发现地址必须是回环IP"))?;
        if !address.is_loopback() {
            return Err(BridgeError::new("permission", "拒绝向远程地址发送管理凭据"));
        }
        tokio::time::timeout(
            Duration::from_secs(10),
            HubClient::connect(
                &std::net::SocketAddr::new(address, endpoint.port).to_string(),
                &endpoint.token,
                "com.hub.cli",
                endpoint.version,
            ),
        )
        .await
        .map_err(|_| BridgeError::new("timeout", "连接hubd超时"))?
        .map_err(BridgeError::from)
    }
    async fn cli(&self, args: &[String], source: Option<&str>) -> Result<Value, BridgeError> {
        cli_process::run(&self.cli, &self.home, args, source, false).await
    }
    /// # Errors
    /// 未知操作、额外字段或不符合封闭合同的输入被拒绝。
    pub async fn execute_request(&self, request: Value) -> Result<Value, BridgeError> {
        let name = request["type"]
            .as_str()
            .filter(|name| name.len() <= 64)
            .unwrap_or("unknown");
        if !matches!(
            name,
            "catalog.get"
                | "catalog.source.add"
                | "catalog.source.remove"
                | "catalog.refresh"
                | "catalog.set-preferences"
                | "snapshot.refresh"
                | "ui.mount"
                | "ui.request"
                | "ui.unmount"
                | "tool.invoke"
                | "call.cancel"
                | "call.logs"
                | "plugin.set-enabled"
                | "plugin.settings.get"
                | "plugin.settings.set"
                | "tool.install"
                | "tool.upgrade"
                | "tool.check-update"
                | "tool.rollback"
                | "tool.uninstall"
                | "storage.gc"
                | "storage.clear-cache"
                | "storage.usage"
                | "tool.start"
                | "tool.open-folder"
                | "tool.set-run-source"
                | "settings.update"
                | "settings.set-language"
                | "directory.get"
                | "directory.set-preferences"
                | "autostart.get"
                | "autostart.set"
                | "credential.status"
                | "credential.save"
                | "credential.remove"
                | "app.request-exit"
                | "app.exit"
        ) {
            return Err(
                BridgeError::new("unavailable", "未知桌面操作，未执行任何请求")
                    .context(name, None, false),
            );
        }
        let operation = serde_json::from_value(request.clone()).map_err(|_| {
            BridgeError::new("invalid_input", "桌面请求字段无效或包含未知字段")
                .context(name, None, false)
        })?;
        self.execute(operation).await
    }
    /// # Errors
    /// 输入、会话去重或预算校验失败时不启动任务。
    pub async fn execute(&self, operation: Operation) -> Result<Value, BridgeError> {
        let name = operation.name();
        let result = match operation {
            Operation::UiMount(request) => {
                Self::require_ui_isolation()?;
                serde_json::to_value(
                    self.ui_manager
                        .mount(self.connect().await?, request)
                        .await?,
                )
                .map_err(|_| BridgeError::new("invalid_response", "界面挂载回执无效"))
            }
            Operation::UiRequest(request) => {
                Self::require_ui_isolation()?;
                self.ui_manager.request(request).await
            }
            Operation::UiUnmount { binding } => self.ui_manager.unmount(&binding).await,
            Operation::SettingsUpdate { settings } => self.update_settings(settings).await,
            Operation::StorageUsage {} => self.storage_usage().await,
            Operation::CatalogGet {} => self.catalog_get().await,
            Operation::SettingsSetLanguage { language } => self.set_language(&language).await,
            Operation::DirectoryGet {} => self.directory(None).await,
            Operation::DirectorySetPreferences {
                tool_id,
                pinned,
                order,
                visible,
            } => {
                self.directory(Some((
                    tool_id,
                    hub_plugins::data_local::DirectoryPreferencePatch {
                        pinned,
                        order,
                        visible,
                    },
                )))
                .await
            }
            Operation::AutostartGet {} => self.autostart(None).await,
            Operation::AutostartSet { enabled } => self.autostart(Some(enabled)).await,
            Operation::CredentialStatus { repository } => {
                self.credential(repository, credential::CredentialAction::Status)
                    .await
            }
            Operation::CredentialSave { repository, token } => {
                self.credential(repository, credential::CredentialAction::Save(token))
                    .await
            }
            Operation::CredentialRemove { repository } => {
                self.credential(repository, credential::CredentialAction::Remove)
                    .await
            }
            Operation::ToolOpenFolder { tool_id, folder } => {
                self.open_tool_folder(&tool_id, folder).await
            }
            Operation::ToolSetRunSource {
                tool_id,
                run_source,
            } => self.set_tool_run_source(&tool_id, run_source).await,
            Operation::PluginSettingsGet {
                plugin_id,
                contribution_id,
            } => self.plugin_settings_get(&plugin_id, &contribution_id).await,
            Operation::AppRequestExit {} => Ok(self.request_exit().await),
            Operation::AppExit { stop_owned } => self.prepare_exit(stop_owned).await,
            operation => self.submit(operation),
        };
        result.map_err(|error| {
            if error.operation == "native" {
                error.context(name, None, false)
            } else {
                error
            }
        })
    }
    fn require_ui_isolation() -> Result<(), BridgeError> {
        // Headless路径可验证，但未有真实WebView负例证据前不向普通用户开放；没有env旁路。
        Err(BridgeError::new(
            "unavailable",
            "工具自定义界面尚未通过真实WebView隔离验收，当前未启用",
        ))
    }
    /// # Errors
    /// 未挂载/失效资源或不符合受控scheme要求时拒绝，不透传本机路径。
    pub async fn ui_resource(
        &self,
        method: &str,
        uri: &str,
    ) -> Result<hub_plugins::ui_resource::UiResource, BridgeError> {
        self.ui_manager.resource(method, uri).await
    }
    #[allow(clippy::too_many_lines)] // 封闭请求的验证与登记保持同一匹配表。
    fn submit(&self, operation: Operation) -> Result<Value, BridgeError> {
        let name = operation.name();
        let (id, capability, tool) = match &operation {
            Operation::SnapshotRefresh {} => {
                self.session.changed();
                return Ok(json!({"kind":"refreshed"}));
            }
            Operation::CallCancel { invocation_id } => {
                validate_uuid(invocation_id)?;
                return self
                    .session
                    .cancel(invocation_id)
                    .map_err(|e| e.context(name, Some(invocation_id), true));
            }
            Operation::CallLogs { invocation_id } => {
                validate_uuid(invocation_id)?;
                return self
                    .session
                    .logs(invocation_id)
                    .map_err(|e| e.context(name, Some(invocation_id), true));
            }
            Operation::ToolInvoke {
                invocation_id,
                capability,
                input,
                timeout_ms,
            } => {
                validate_uuid(invocation_id)?;
                validate_id(capability)?;
                if !input.is_object()
                    || serde_json::to_vec(input).map_or(true, |bytes| bytes.len() > 1024 * 1024)
                    || timeout_ms.is_some_and(|value| !(1..=300_000).contains(&value))
                {
                    return Err(BridgeError::new(
                        "invalid_input",
                        "输入必须是至多1MiB的JSON对象，timeoutMs须为1–300000",
                    ));
                }
                (
                    invocation_id.clone(),
                    Some(capability.clone()),
                    capability.rsplit_once('.').map(|(tool, _)| tool.to_owned()),
                )
            }
            Operation::PluginSetEnabled {
                operation_id,
                plugin_id,
                ..
            } => {
                validate_id(plugin_id)?;
                (operation_id.clone(), None, None)
            }
            Operation::PluginSettingsSet {
                operation_id,
                plugin_id,
                contribution_id,
                settings,
            } => {
                validate_id(plugin_id)?;
                validate_id(contribution_id)?;
                settings.validate()?;
                (operation_id.clone(), None, None)
            }
            Operation::ToolUpgrade {
                operation_id,
                tool_id,
            }
            | Operation::ToolCheckUpdate {
                operation_id,
                tool_id,
            }
            | Operation::ToolRollback {
                operation_id,
                tool_id,
            }
            | Operation::ToolUninstall {
                operation_id,
                tool_id,
            }
            | Operation::ToolStart {
                operation_id,
                tool_id,
            } => {
                validate_id(tool_id)?;
                (operation_id.clone(), None, Some(tool_id.clone()))
            }
            Operation::ToolInstall {
                operation_id,
                source,
            } => {
                validate_source(source)?;
                (operation_id.clone(), None, None)
            }
            Operation::CatalogSourceAdd {
                operation_id,
                source,
            } => {
                source
                    .validate()
                    .map_err(|_| BridgeError::new("invalid_input", "目录来源字段无效"))?;
                (operation_id.clone(), None, None)
            }
            Operation::CatalogSourceRemove {
                operation_id,
                source_id,
                revision,
            } => {
                validate_uuid(source_id)?;
                validate_uuid(revision)?;
                (operation_id.clone(), None, None)
            }
            Operation::CatalogRefresh {
                operation_id,
                source_id,
            } => {
                validate_uuid(source_id)?;
                (operation_id.clone(), None, None)
            }
            Operation::CatalogSetPreferences {
                operation_id,
                tool_id,
                preference,
            } => {
                validate_id(tool_id)?;
                preference
                    .validate()
                    .map_err(|_| BridgeError::new("invalid_input", "目录偏好字段无效"))?;
                (operation_id.clone(), None, None)
            }
            Operation::StorageGc { operation_id }
            | Operation::StorageClearCache { operation_id } => (operation_id.clone(), None, None),
            _ => {
                return Err(BridgeError::new(
                    "unavailable",
                    "此桌面操作尚未接通，未执行模拟操作",
                ));
            }
        };
        validate_uuid(&id)?;
        let mut tasks = self
            .tasks
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        self.check_closing()?;
        let receipt = self
            .session
            .accept(&id, name, capability.as_deref(), tool.as_deref())
            .map_err(|e| e.context(name, Some(&id), name == "tool.invoke"))?;
        let worker = self.clone();
        let task_id = id.clone();
        // 插入和完成清退用同一锁，避免快任务先完成后留下失效句柄。
        let task = tokio::spawn(async move {
            worker.session.running(&task_id);
            let transaction = if name == "tool.invoke" {
                None
            } else {
                Some(worker.transactions.write().await)
            };
            let changes_runtime = matches!(
                &operation,
                Operation::ToolInstall { .. }
                    | Operation::ToolUpgrade { .. }
                    | Operation::ToolRollback { .. }
                    | Operation::ToolUninstall { .. }
            );
            let preparation = if name == "tool.uninstall" {
                worker.prepare_uninstall().await
            } else {
                Ok(false)
            };
            let (restart_owned, result) = match preparation {
                Ok(stopped) => (stopped, worker.run_operation(operation, &task_id).await),
                Err(error) => (false, Err(error)),
            };
            let mut result =
                result.map_err(|error| error.context(name, Some(&task_id), name == "tool.invoke"));
            if restart_owned {
                // 即使CLI失败也重新装配本壳daemon，由既有锁/journal完成真实恢复。
                let refreshed = worker.ensure_daemon().await.is_ok();
                if let Ok(output) = &mut result {
                    output["restartRequired"] = json!(!refreshed);
                }
            } else if changes_runtime {
                if let Ok(output) = &mut result {
                    output["restartRequired"] = json!(!worker.refresh_owned_runtime().await);
                }
            }
            if changes_runtime {
                worker.invalidate_updates();
            }
            if name != "tool.invoke" {
                worker.storage.invalidate();
            }
            // 终态会触发前端立即重取snapshot；先释放事务锁，避免终态附带旧目录缓存且不再刷新。
            drop(transaction);
            worker.session.finish(&task_id, result);
            worker
                .tasks
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .remove(&task_id);
        });
        tasks.insert(id, task);
        Ok(receipt)
    }
    async fn run_operation(&self, operation: Operation, id: &str) -> Result<Value, BridgeError> {
        if let Operation::ToolInvoke {
            capability,
            input,
            timeout_ms,
            ..
        } = operation
        {
            return self
                .invoke(id, capability, input, timeout_ms.unwrap_or(30_000))
                .await;
        }
        match operation {
            Operation::CatalogSourceAdd { source, .. } => self.catalog_add(source).await,
            Operation::CatalogSourceRemove {
                source_id,
                revision,
                ..
            } => self.catalog_remove(source_id, revision).await,
            Operation::CatalogRefresh { source_id, .. } => self.catalog_refresh(&source_id).await,
            Operation::CatalogSetPreferences {
                tool_id,
                preference,
                ..
            } => self.catalog_preference(tool_id, preference).await,
            Operation::PluginSettingsSet {
                plugin_id,
                contribution_id,
                settings,
                ..
            } => {
                self.plugin_settings_set(plugin_id, contribution_id, settings)
                    .await
            }
            Operation::ToolCheckUpdate { tool_id, .. } => self.check_update(&tool_id).await,
            Operation::ToolStart { tool_id, .. } => {
                let _runtime = self.runtime_gate.read().await;
                // DataProvider当前版本或托管开发仓库清单必须先一致，不接受任意tool路径。
                self.active_tool_root(&tool_id).await?;
                let client = self.connect().await?;
                let result = client
                    .request(
                        hub_protocol::method::ADMIN_TOOL_START,
                        json!({"id":tool_id}),
                        Duration::from_secs(20),
                    )
                    .await;
                client.close().await;
                result.map_err(BridgeError::from)
            }
            Operation::PluginSetEnabled {
                plugin_id, enabled, ..
            } => {
                let client = self.connect().await?;
                let result = client
                    .request(
                        "hub.admin.plugin.set",
                        json!({"id":plugin_id,"enabled":enabled}),
                        Duration::from_secs(25),
                    )
                    .await;
                client.close().await;
                result.map_err(BridgeError::from)
            }
            Operation::ToolInstall { source, .. } => self.install_source(source).await,
            Operation::ToolUpgrade { tool_id, .. } => {
                let source = self.source(&tool_id).await?;
                let location = source["location"].as_str().ok_or_else(|| {
                    BridgeError::new("unavailable", "此工具没有可升级来源，请重新从明确来源安装")
                })?;
                cli_process::run(
                    &self.cli,
                    &self.home,
                    &["upgrade".into(), tool_id],
                    Some(location),
                    source["authMode"] == "anonymous",
                )
                .await
            }
            Operation::ToolRollback { tool_id, .. } => {
                self.cli(&["rollback".into(), tool_id], None).await
            }
            Operation::ToolUninstall { tool_id, .. } => {
                self.cli(&["uninstall".into(), tool_id], None).await
            }
            Operation::StorageGc { .. } => self.cli(&["store".into(), "gc".into()], None).await,
            Operation::StorageClearCache { .. } => {
                self.cli(&["store".into(), "clear-cache".into()], None)
                    .await
            }
            _ => Err(BridgeError::new("unavailable", "此操作没有异步执行路径")),
        }
    }
    // 调用复用一个原生会话；SDK取消发送为异步清退，不能收到Cancelled后立即close而丢掉hub.cancel。
    async fn call_connection(&self) -> Result<HubClient, BridgeError> {
        let mut client = self.call_client.lock().await;
        if let Some(existing) = client.as_ref() {
            if existing.is_connected() {
                return Ok(existing.clone());
            }
            existing.close().await;
        }
        let connected = self.connect().await?;
        *client = Some(connected.clone());
        Ok(connected)
    }
    async fn invoke(
        &self,
        id: &str,
        capability: String,
        input: Value,
        timeout_ms: u64,
    ) -> Result<Value, BridgeError> {
        let _runtime = self.runtime_gate.read().await;
        let client = self.call_connection().await?;
        let cancellation = self
            .session
            .cancellation(id)
            .ok_or_else(|| BridgeError::new("cancelled", "调用已结束"))?;
        let progress = self.session.clone();
        let progress_id = id.to_owned();
        let logs = self.session.clone();
        let log_id = id.to_owned();
        let result = client
            .call_with_options(
                &capability,
                input,
                Duration::from_millis(timeout_ms),
                cancellation,
                Some(Arc::new(move |event| {
                    progress.feedback(
                        &progress_id,
                        "operation.progress",
                        json!({"progress":event.progress,"message":event.message}),
                    );
                })),
                Some(Arc::new(move |event| {
                    logs.feedback(
                        &log_id,
                        "operation.log",
                        json!({"level":event.level,"message":event.message}),
                    );
                })),
            )
            .await
            .map_err(BridgeError::from);
        let result = result?;
        let output = result
            .get("output")
            .ok_or_else(|| BridgeError::new("invalid_response", "能力结果缺少output"))?;
        if serde_json::to_vec(output).map_or(true, |bytes| bytes.len() > 256 * 1024) {
            return Err(BridgeError::new(
                "invalid_response",
                "能力结果超过桌面256KiB保留上限",
            ));
        }
        Ok(output.clone())
    }
    fn provider(&self) -> Result<hub_plugins::data_local::SqliteDataProvider, BridgeError> {
        hub_plugins::data_local::SqliteDataProvider::open(self.home.join("data/hub.sqlite3"))
            .map_err(|_| BridgeError::new("storage_error", "桌面来源数据库不可读"))
    }
    async fn save_source(
        &self,
        tool: &str,
        source: &InstallSource,
        location: String,
    ) -> Result<(), BridgeError> {
        let (kind, revision, auth_mode) = match source {
            InstallSource::Local { .. } => (
                "local",
                None,
                hub_plugins::source_github::GithubAuthMode::Auto,
            ),
            InstallSource::Github {
                revision,
                auth_mode,
                ..
            } => ("github", revision.clone(), *auth_mode),
            InstallSource::Catalog { .. } => (
                "unknown",
                None,
                hub_plugins::source_github::GithubAuthMode::Auto,
            ),
        };
        self.provider()?
            .set_config(
                "com.hub.desktop",
                tool,
                &json!({"kind":kind,"location":location,"revision":revision,"authMode":auth_mode}),
            )
            .await
            .map_err(|_| {
                BridgeError::new(
                    "storage_error",
                    "工具事务已完成，但来源登记失败；请重查已安装目录",
                )
            })
    }
    async fn source(&self, tool: &str) -> Result<Value, BridgeError> {
        Ok(self
            .provider()?
            .get_config("com.hub.desktop", tool)
            .await
            .map_err(|_| BridgeError::new("storage_error", "来源查询失败"))?
            .unwrap_or_else(|| json!({"kind":"unknown","location":null,"revision":null})))
    }
    /// 界面显式退出时等待本会话任务；不停止复用的daemon。
    /// # Errors
    /// 95秒后仍有操作则拒绝宣称已清退。
    pub async fn drain(&self) -> Result<(), BridgeError> {
        tokio::time::timeout(Duration::from_secs(95), async {
            loop {
                if self
                    .tasks
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .is_empty()
                    && self
                        .updates
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .children_drained()
                {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .map_err(|_| BridgeError::new("timeout", "本桌面仍有未结束的操作"))
    }
}
fn validate_source(source: &InstallSource) -> Result<String, BridgeError> {
    match source {
        InstallSource::Github {
            url,
            revision,
            auth_mode,
        } => InstallSource::Github {
            url: url.clone(),
            revision: revision.clone(),
            auth_mode: *auth_mode,
        }
        .github_source(),
        InstallSource::Local { path } => {
            let path = Path::new(path);
            if !path.is_absolute() || !path.is_dir() {
                return Err(BridgeError::new(
                    "invalid_input",
                    "本地来源必须是用户明确提交的绝对目录",
                ));
            }
            path.canonicalize()
                .map(|p| p.to_string_lossy().into_owned())
                .map_err(|_| BridgeError::new("invalid_input", "本地来源目录不可读"))
        }
        InstallSource::Catalog {
            source_id,
            observation_id,
            tool_id,
            version,
        } => {
            validate_uuid(source_id)?;
            validate_uuid(observation_id)?;
            validate_id(tool_id)?;
            if hub_plugins::catalog::validate_selection(tool_id, version).is_err() {
                return Err(BridgeError::new("invalid_input", "目录版本必须是SemVer"));
            }
            Ok(String::new())
        }
    }
}
impl From<SdkError> for BridgeError {
    fn from(error: SdkError) -> Self {
        match error {
            SdkError::Rpc { code, .. } => Self::new(
                match code {
                    -32003 => "permission",
                    -32001 | -32002 => "not_found",
                    -32602 | -32011 => "invalid_input",
                    -32004 => "timeout",
                    -32005 => "cancelled",
                    -32008..=-32006 => "unavailable",
                    -32010 => "offline",
                    _ => "operation_failed",
                },
                "hubd操作失败，请检查工具状态和参数",
            )
            .rpc(code),
            SdkError::Timeout => Self::new("timeout", "hubd请求超时"),
            SdkError::Cancelled => Self::new("cancelled", "调用已取消"),
            SdkError::Protocol(_) => Self::new("invalid_response", "hubd响应无效"),
            _ => Self::new("offline", "hubd连接不可用，请重试"),
        }
    }
}
