//! 目录成员由DataProvider确定；原生层只补清单元数据，不造示例数据。
use crate::{BridgeError, DesktopBridge};
use hub_protocol::{AdminStatusResult, ToolManifest};
use serde::Serialize;
use serde_json::{Value, json};
use std::time::Duration;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopSnapshot {
    status: &'static str,
    app_version: &'static str,
    debug_build: bool,
    session_id: String,
    sequence: u64,
    active_calls: Vec<Value>,
    operations: Vec<Value>,
    connected_tools: Vec<String>,
    tools: Vec<ToolView>,
    calls: Vec<Value>,
    engine_logs: Vec<Value>,
    plugins: Vec<Value>,
    ui_contributions: Vec<Value>,
    settings: Value,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ToolStorageView {
    run_source: &'static str,
    has_release: bool,
    has_repo: bool,
    shim_path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    icon: Option<String>,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ToolView {
    id: String,
    name: String,
    description: String,
    category: String,
    version: String,
    #[serde(flatten)]
    storage: ToolStorageView,
    state: &'static str,
    restart_required: bool,
    capabilities: Vec<Value>,
    configuration: Value,
    dependencies: Vec<String>,
    publisher: Option<String>,
    latest_version: Option<String>,
    update_available: Option<bool>,
    update_check: Value,
    source: Value,
    can_upgrade: bool,
    installed_versions: Vec<Value>,
    preference: hub_plugins::data_local::DirectoryPreference,
    resources: Value,
}
impl DesktopBridge {
    /// # Errors
    /// 非本地端点、目录或schema损坏时返回稳定错误；事务中返回真实缓存并标reconciling。
    pub async fn snapshot(&self) -> Result<DesktopSnapshot, BridgeError> {
        // 多个目录读取可并行，不能把另一个snapshot误认为安装事务而回退空cache。
        let Ok(_transaction) = self.transactions.try_read() else {
            return Ok(self.reconciling_snapshot());
        };
        if self.home.join("tools").is_dir() || self.home.join("dev-links").is_dir() {
            hub_plugins::tool_layout::migrate_legacy_home_if_needed(&self.home);
        }
        // 连接观察开始前固定同一台账版本。失败返回期间可能已发布ready事件，
        // 旧offline不能借用新seq，否则初始快照会把唯一ready通知当重复而吞掉。
        self.catalog_summary().await;
        let observed_session = self.session.snapshot();
        eprintln!(
            "desktop.snapshot stage=read-start session={} sequence={}",
            observed_session.0, observed_session.1
        );
        let client = match self.connect().await {
            Ok(client) => {
                drop(observed_session);
                client
            }
            Err(error) if matches!(error.code.as_str(), "offline" | "timeout") => {
                #[cfg(test)]
                self.wait_offline_snapshot_gate().await;
                return Ok(self.offline_snapshot(observed_session, &error.code).await);
            }
            Err(error) => return Err(error),
        };
        let result = async {
            if self.home.is_dir() {
                let _ = hub_plugins::tool_layout::sync_builtin_skills(&self.home);
            }
            let status: AdminStatusResult = serde_json::from_value(client.request("hub.admin.status", json!({}), Duration::from_secs(25)).await?)
                .map_err(|_| BridgeError::new("invalid_response", "hubd状态响应无效"))?;
            let directory = client.data_query(json!({"kind":"directory"})).await?;
            let rows: Vec<hub_plugins::data_local::InstalledVersion> = serde_json::from_value(directory["items"].clone())
                .map_err(|_| BridgeError::new("invalid_response", "DataProvider目录响应无效"))?;
            let provider = hub_plugins::data_local::SqliteDataProvider::open(self.home.join("data/hub.sqlite3"))
                .map_err(|_| BridgeError::new("storage_error", "历史记录数据库不可读"))?;
            let tools = self.collect_tool_views(&rows, &status, &client, &provider).await?;
            let records = provider.call_records(100).await.map_err(|_| BridgeError::new("storage_error", "历史记录查询失败"))?;
            let calls = records.into_iter().map(|record| json!({
                "id": record["id"].to_string(), "tool": record["target"], "caller": record["caller"], "capability":record["capability"],
                "status":if record["outcome"]=="success" { "success" } else { "failed" },
                "durationMs":record["elapsed_ms"], "startedAt":record["created_at"]
            })).collect();
            let mut settings = self.settings("connected", &status.log_level);
            let ui_contributions = status_views(&status, &mut settings);
            let plugins = status.plugins.into_iter().map(|plugin| json!({
                "id":plugin.id,"name":plugin.id,"description":"","version":"","state":if plugin.effective_enabled { "enabled" } else { "disabled" },
                "extension":"", "runtimeState":plugin.runtime_state,"error":plugin.error,
                "settingsContributions":plugin.settings_contributions,"settingsError":plugin.settings_error
            })).collect();
            let engine_logs = crate::engine_logs::read_recent(&self.home);
            let (session_id,sequence,active_calls,operations)=self.session.snapshot();
            Ok(DesktopSnapshot { status:"connected", app_version: env!("CARGO_PKG_VERSION"), debug_build: cfg!(debug_assertions), session_id,sequence,active_calls,operations,connected_tools: status.connected_tools, tools, calls, engine_logs, plugins, ui_contributions, settings })
        }.await;
        client.close().await;
        if let Ok(view) = &result {
            eprintln!(
                "desktop.snapshot stage=return status={} session={} sequence={}",
                view.status, view.session_id, view.sequence
            );
            *self
                .snapshot_cache
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(view.clone());
        }
        result
    }
    fn reconciling_snapshot(&self) -> DesktopSnapshot {
        let cached = self
            .snapshot_cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        let (session_id, _, _, _) = self.session.snapshot();
        let mut view = cached.unwrap_or_else(|| DesktopSnapshot {
            status: "offline",
            app_version: env!("CARGO_PKG_VERSION"),
            debug_build: cfg!(debug_assertions),
            session_id,
            sequence: 0,
            active_calls: Vec::new(),
            operations: Vec::new(),
            connected_tools: Vec::new(),
            tools: Vec::new(),
            calls: Vec::new(),
            engine_logs: crate::engine_logs::read_recent(&self.home),
            plugins: Vec::new(),
            ui_contributions: Vec::new(),
            settings: self.settings("offline", "unknown"),
        });
        // 旧目录与其原会话序号/台账构成同一个版本；不得混入后来的终态。
        // 无缓存时序号0表示未包含任何事件；事件流继续报告实时操作。
        view.settings["reconciling"] = json!(true);
        view
    }
    async fn offline_snapshot(
        &self,
        observed: (String, u64, Vec<Value>, Vec<Value>),
        cause: &str,
    ) -> DesktopSnapshot {
        let (session_id, sequence, active_calls, operations) = observed;
        let tools = self.collect_offline_tool_views().await;
        eprintln!(
            "desktop.snapshot stage=return status=offline session={session_id} sequence={sequence} cause={cause} tools={}",
            tools.len()
        );
        DesktopSnapshot {
            status: "offline",
            app_version: env!("CARGO_PKG_VERSION"),
            debug_build: cfg!(debug_assertions),
            session_id,
            sequence,
            active_calls,
            operations,
            connected_tools: Vec::new(),
            tools,
            calls: Vec::new(),
            engine_logs: crate::engine_logs::read_recent(&self.home),
            plugins: Vec::new(),
            ui_contributions: Vec::new(),
            settings: self.settings("offline", "unknown"),
        }
    }

    #[allow(clippy::too_many_lines)]
    async fn collect_offline_tool_views(&self) -> Vec<ToolView> {
        use hub_plugins::tool_layout::{
            RunSource, release_version_dir, releases_root, repos_root,
            resolve_effective_run_source, scan_repo_manifests, shim_path,
        };
        if !releases_root(&self.home).is_dir() && !repos_root(&self.home).is_dir() {
            return self
                .snapshot_cache
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .as_ref()
                .map(|cached| cached.tools.clone())
                .unwrap_or_default();
        }
        let db_path = self.home.join("data/hub.sqlite3");
        let provider = if db_path.is_file() {
            hub_plugins::data_local::SqliteDataProvider::open(db_path).ok()
        } else {
            None
        };
        let rows = if let Some(ref p) = provider {
            p.directory_query().await.unwrap_or_default()
        } else {
            Vec::new()
        };
        let run_sources = if let Some(ref p) = provider {
            p.tool_run_sources().await.unwrap_or_default()
        } else {
            std::collections::HashMap::new()
        };
        let all_preferences = if let Some(ref p) = provider {
            p.all_directory_preferences().await.unwrap_or_default()
        } else {
            std::collections::HashMap::new()
        };
        let mut release_rows = std::collections::HashMap::new();
        for row in rows.iter().filter(|row| row.current) {
            if crate::validate_id(&row.tool_id).is_ok() && crate::validate_id(&row.version).is_ok()
            {
                let root = release_version_dir(&self.home, &row.tool_id, &row.version);
                if root.join("hub.tool.toml").is_file() {
                    release_rows.insert(row.tool_id.clone(), row);
                }
            }
        }
        let mut repo_map: std::collections::HashMap<String, (std::path::PathBuf, ToolManifest)> =
            scan_repo_manifests(&self.home)
                .into_iter()
                .filter(|(_, manifest)| crate::validate_id(&manifest.tool.id).is_ok())
                .map(|(path, manifest)| (manifest.tool.id.clone(), (path, manifest)))
                .collect();

        let mut ids: std::collections::BTreeSet<String> = release_rows.keys().cloned().collect();
        ids.extend(repo_map.keys().cloned());

        let mut tools = Vec::new();
        for id in ids {
            let rel_row = release_rows.get(&id).copied();
            let repo_entry = repo_map.remove(&id);
            let has_release = rel_row.is_some();
            let has_repo = repo_entry.is_some();
            let Some(effective) =
                resolve_effective_run_source(run_sources.get(&id).copied(), has_release, has_repo)
            else {
                continue;
            };
            let (active_root, active_manifest) = match effective {
                RunSource::Release => {
                    let row = rel_row.expect("release row verified");
                    let root = release_version_dir(&self.home, &row.tool_id, &row.version);
                    let Ok(manifest) = hub_protocol::load_tool_manifest(root.join("hub.tool.toml"))
                    else {
                        continue;
                    };
                    (root, manifest)
                }
                RunSource::Dev => repo_entry.expect("repo entry verified"),
            };
            let active_version = active_manifest.tool.version.clone();
            let icon = read_tool_icon_data_uri(&active_root, active_manifest.tool.icon.as_deref());
            let mut capabilities = Vec::new();
            for cap in &active_manifest.provides {
                let input_schema = read_schema(&active_root, &cap.input)
                    .unwrap_or_else(|_| json!({"type":"object"}));
                let output_schema = read_schema(&active_root, &cap.output)
                    .unwrap_or_else(|_| json!({"type":"object"}));
                capabilities.push(json!({
                    "name": cap.name,
                    "description": cap.description,
                    "inputSchema": input_schema,
                    "outputSchema": output_schema,
                }));
            }
            let mut tool = ToolView {
                id: active_manifest.tool.id,
                name: active_manifest.tool.name,
                description: active_manifest.tool.description,
                category: active_manifest.tool.category.unwrap_or_default(),
                version: active_manifest.tool.version,
                storage: ToolStorageView {
                    run_source: effective.as_str(),
                    has_release,
                    has_repo,
                    shim_path: shim_path(&self.home, &id).to_string_lossy().into_owned(),
                    icon,
                },
                state: "installed",
                restart_required: false,
                capabilities,
                configuration: json!({"schemaAvailable":false,"editable":false,"reason":"tool-settings-schema-not-declared"}),
                dependencies: active_manifest.dependencies.tools,
                publisher: None,
                latest_version: None,
                update_available: None,
                update_check: json!({"status":"not-checked","checkedAt":null,"expiresAt":null,"error":null}),
                source: json!({"kind":"unknown","location":null,"revision":null}),
                can_upgrade: false,
                installed_versions: Vec::new(),
                preference: all_preferences.get(&id).cloned().unwrap_or_default(),
                resources: crate::resources::view(None, &id, &active_version),
            };
            if let Some(row) = rel_row.filter(|_| has_release) {
                tool.installed_versions = rows
                    .iter()
                    .filter(|version| version.tool_id == row.tool_id)
                    .map(|version| {
                        json!({"version":version.version,"current":version.current,"installedAt":null})
                    })
                    .collect();
                let _ = self.prepare_tool_source(&mut tool, row).await;
            } else {
                let repo_location = hub_plugins::tool_layout::repo_dir(&self.home, &id)
                    .to_string_lossy()
                    .into_owned();
                tool.source = json!({"kind":"local","location":repo_location,"revision":null});
            }
            tools.push(tool);
        }
        tools.sort_by(|left, right| {
            right
                .preference
                .pinned
                .cmp(&left.preference.pinned)
                .then_with(|| left.preference.order.cmp(&right.preference.order))
                .then_with(|| left.id.cmp(&right.id))
        });
        tools
    }

    #[cfg(test)]
    async fn wait_offline_snapshot_gate(&self) {
        let gate = self
            .offline_snapshot_gate
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        if let Some(gate) = gate {
            gate.entered.notify_one();
            gate.release.notified().await;
        }
    }

    fn settings(&self, status: &str, log_level: &str) -> Value {
        let mut settings = self.local_settings();
        settings
            .as_object_mut()
            .expect("local settings object")
            .extend(
                self.storage
                    .view()
                    .as_object()
                    .expect("storage object")
                    .clone(),
            );
        settings
            .as_object_mut()
            .expect("local settings object")
            .extend(
                self.language_settings()
                    .as_object()
                    .expect("language settings object")
                    .clone(),
            );
        settings["catalog"] = self
            .catalog_summary
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        settings["customUi"] = json!({"nativeImplemented":true,"enabled":false,"isolation":"pending-webview-verification"});
        settings.as_object_mut().expect("local settings object").extend(
            json!({"status":status,"storagePath":self.home.to_string_lossy(),"logLevel":log_level,
            "capabilities":["catalog.get","catalog.source.add","catalog.source.remove","catalog.refresh","catalog.set-preferences","snapshot.refresh","tool.invoke","call.cancel","call.logs","tool.install","tool.upgrade","tool.check-update","tool.rollback","tool.uninstall","plugin.set-enabled","storage.gc","storage.clear-cache","settings.update","settings.set-language","directory.get","directory.set-preferences","tool.start","tool.open-folder","tool.set-run-source","app.request-exit","app.exit"],
            "installSources":["local","github","catalog"]}).as_object().expect("settings object").clone());
        if !cfg!(any(windows, target_os = "macos")) {
            if let Some(capabilities) = settings["capabilities"].as_array_mut() {
                capabilities.retain(|capability| capability != "tool.open-folder");
            }
        } else if let Some(capabilities) = settings["capabilities"].as_array_mut() {
            capabilities.extend([
                json!("storage.usage"),
                json!("autostart.get"),
                json!("autostart.set"),
                json!("credential.status"),
                json!("credential.save"),
                json!("credential.remove"),
            ]);
        }
        settings
    }
    #[allow(clippy::too_many_lines)]
    async fn collect_tool_views(
        &self,
        rows: &[hub_plugins::data_local::InstalledVersion],
        status: &AdminStatusResult,
        client: &hub_sdk_rust::HubClient,
        provider: &hub_plugins::data_local::SqliteDataProvider,
    ) -> Result<Vec<ToolView>, BridgeError> {
        use hub_plugins::tool_layout::{
            RunSource, release_version_dir, resolve_effective_run_source, scan_repo_manifests,
            shim_path,
        };
        let run_sources = provider
            .tool_run_sources()
            .await
            .map_err(|_| BridgeError::new("storage_error", "运行源偏好查询失败"))?;
        let all_preferences = provider
            .all_directory_preferences()
            .await
            .map_err(|_| BridgeError::new("storage_error", "个人目录偏好查询失败"))?;
        let personal_directory = provider
            .directory_view()
            .await
            .map_err(|_| BridgeError::new("storage_error", "个人目录查询失败"))?;
        let personal_index: std::collections::HashMap<_, _> = personal_directory
            .iter()
            .enumerate()
            .map(|(index, entry)| (entry.tool_id.as_str(), index))
            .collect();

        let mut release_rows = std::collections::HashMap::new();
        for row in rows.iter().filter(|row| row.current) {
            crate::validate_id(&row.tool_id)?;
            crate::validate_id(&row.version)?;
            release_rows.insert(row.tool_id.clone(), row);
        }
        let mut repo_map: std::collections::HashMap<String, (std::path::PathBuf, ToolManifest)> =
            scan_repo_manifests(&self.home)
                .into_iter()
                .filter(|(_, manifest)| crate::validate_id(&manifest.tool.id).is_ok())
                .map(|(path, manifest)| (manifest.tool.id.clone(), (path, manifest)))
                .collect();

        let mut ids: std::collections::BTreeSet<String> = release_rows.keys().cloned().collect();
        ids.extend(repo_map.keys().cloned());

        let mut tools = Vec::new();
        for id in ids {
            let rel_row = release_rows.get(&id).copied();
            let repo_entry = repo_map.remove(&id);
            let rel_manifest = rel_row.and_then(|row| {
                let root = release_version_dir(&self.home, &row.tool_id, &row.version);
                hub_protocol::load_tool_manifest(root.join("hub.tool.toml"))
                    .ok()
                    .map(|manifest| (root, manifest))
            });
            let has_release = rel_manifest.is_some();
            let has_repo = repo_entry.is_some();
            let Some(effective) =
                resolve_effective_run_source(run_sources.get(&id).copied(), has_release, has_repo)
            else {
                continue;
            };
            let (active_root, active_manifest) = match effective {
                RunSource::Release => rel_manifest.expect("release manifest verified"),
                RunSource::Dev => repo_entry.expect("repo entry verified"),
            };
            let active_version = active_manifest.tool.version.clone();
            let mut tool = self
                .tool_view(
                    active_manifest,
                    &active_root,
                    effective,
                    has_release,
                    has_repo,
                    client,
                )
                .await?;
            tool.resources =
                crate::resources::view(status.resource_status.as_ref(), &id, &active_version);
            if let Some(row) = rel_row.filter(|_| has_release) {
                tool.installed_versions = rows
                    .iter()
                    .filter(|version| version.tool_id == row.tool_id)
                    .map(|version| {
                        json!({"version":version.version,"current":version.current,"installedAt":null})
                    })
                    .collect();
                self.prepare_tool_source(&mut tool, row).await?;
            } else {
                let repo_location = hub_plugins::tool_layout::repo_dir(&self.home, &id)
                    .to_string_lossy()
                    .into_owned();
                tool.source = json!({"kind":"local","location":repo_location,"revision":null});
                tool.update_check =
                    json!({"status":"not-checked","checkedAt":null,"expiresAt":null,"error":null});
            }
            if let Some(preference) = all_preferences.get(&id) {
                tool.preference = preference.clone();
            }
            tool.storage.shim_path = shim_path(&self.home, &id).to_string_lossy().into_owned();
            tools.push(tool);
        }

        // 排序优先按个人置顶与自定义排序，再回退 DataProvider 目录顺序与工具 ID。
        tools.sort_by(|left, right| {
            right
                .preference
                .pinned
                .cmp(&left.preference.pinned)
                .then_with(|| left.preference.order.cmp(&right.preference.order))
                .then_with(|| {
                    personal_index
                        .get(left.id.as_str())
                        .copied()
                        .unwrap_or(usize::MAX)
                        .cmp(
                            &personal_index
                                .get(right.id.as_str())
                                .copied()
                                .unwrap_or(usize::MAX),
                        )
                })
                .then_with(|| left.id.cmp(&right.id))
        });
        Ok(tools)
    }

    async fn tool_view(
        &self,
        manifest: ToolManifest,
        manifest_root: &std::path::Path,
        effective_source: hub_plugins::tool_layout::RunSource,
        has_release: bool,
        has_repo: bool,
        client: &hub_sdk_rust::HubClient,
    ) -> Result<ToolView, BridgeError> {
        let mut capabilities = Vec::new();
        let mut restart_required = false;
        for capability in &manifest.provides {
            let full = format!("{}.{}", manifest.tool.id, capability.name);
            let schema = client
                .request(
                    "hub.catalog.describe",
                    json!({"capability":full}),
                    Duration::from_secs(10),
                )
                .await;
            let schema = match schema {
                Ok(schema) => schema,
                Err(hub_sdk_rust::SdkError::Rpc { code: -32002, .. }) => {
                    restart_required =
                        effective_source == hub_plugins::tool_layout::RunSource::Release;
                    json!({"description":capability.description,"input_schema":read_schema(manifest_root,&capability.input)?,"output_schema":read_schema(manifest_root,&capability.output)?})
                }
                Err(error) => return Err(error.into()),
            };
            capabilities.push(json!({"name":capability.name,"description":schema["description"],"inputSchema":schema["input_schema"],"outputSchema":schema["output_schema"]}));
        }
        let shim_path = hub_plugins::tool_layout::shim_path(&self.home, &manifest.tool.id)
            .to_string_lossy()
            .into_owned();
        let icon = read_tool_icon_data_uri(manifest_root, manifest.tool.icon.as_deref());
        Ok(ToolView {
            id: manifest.tool.id,
            name: manifest.tool.name,
            description: manifest.tool.description,
            category: manifest.tool.category.unwrap_or_default(),
            version: manifest.tool.version,
            storage: ToolStorageView {
                run_source: effective_source.as_str(),
                has_release,
                has_repo,
                shim_path,
                icon,
            },
            state: "installed",
            restart_required,
            capabilities,
            configuration: json!({"schemaAvailable":false,"editable":false,"reason":"tool-settings-schema-not-declared"}),
            dependencies: manifest.dependencies.tools,
            publisher: None,
            latest_version: None,
            update_available: None,
            update_check: Value::Null,
            source: Value::Null,
            can_upgrade: false,
            installed_versions: Vec::new(),
            preference: hub_plugins::data_local::DirectoryPreference::default(),
            resources: Value::Null,
        })
    }
    async fn prepare_tool_source(
        &self,
        tool: &mut ToolView,
        row: &hub_plugins::data_local::InstalledVersion,
    ) -> Result<(), BridgeError> {
        tool.source = self.source(&row.tool_id).await?;
        tool.can_upgrade = matches!(tool.source["kind"].as_str(), Some("local" | "github"));
        let identity = crate::updates::UpdateIdentity::new(row, &tool.source);
        let view = self
            .updates
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .view(&tool.id, &identity);
        tool.latest_version = view["latestVersion"].as_str().map(str::to_owned);
        tool.update_available = view["updateAvailable"].as_bool();
        tool.update_check = view["updateCheck"].clone();
        Ok(())
    }
}

fn status_views(status: &AdminStatusResult, settings: &mut Value) -> Vec<Value> {
    settings["resourceMonitoring"] = json!({"supported":status.resource_status.is_some(),"minimumIntervalMs":1000,"maxSamples":128,
        "cpuSource":if cfg!(windows){"windows-job"}else{"unavailable"},"memorySupported":status.resource_status.as_ref().is_some_and(|status|status.memory_supported==Some(true)),"memoryKind":"working-set","memoryPeakField":"peakWorkingSetBytes","memoryScope":"owned-process","osStartTimeSupported":false,
        "truncated":status.resource_status.as_ref().is_some_and(|status|status.truncated),"cpuNormalization":"single-core"});
    if !status
        .management_capabilities
        .iter()
        .any(|capability| capability == hub_protocol::method::ADMIN_TOOL_START)
    {
        if let Some(capabilities) = settings["capabilities"].as_array_mut() {
            capabilities.retain(|capability| capability != "tool.start");
        }
    }
    for (rpc, capability) in [
        (
            hub_protocol::method::ADMIN_PLUGIN_SETTINGS_GET,
            "plugin.settings.get",
        ),
        (
            hub_protocol::method::ADMIN_PLUGIN_SETTINGS_SET,
            "plugin.settings.set",
        ),
    ] {
        if status
            .management_capabilities
            .iter()
            .any(|available| available == rpc)
        {
            if let Some(capabilities) = settings["capabilities"].as_array_mut() {
                capabilities.push(json!(capability));
            }
        }
    }
    crate::ui_contributions::views(status, settings)
}

fn read_tool_icon_data_uri(
    manifest_root: &std::path::Path,
    declared_icon: Option<&str>,
) -> Option<String> {
    let root = manifest_root.canonicalize().ok()?;
    let candidates: Vec<&str> = match declared_icon.map(str::trim).filter(|s| !s.is_empty()) {
        Some(icon) => vec![icon],
        None => vec!["icon.svg", "icon.png", "icon.webp", "icon.ico"],
    };
    for rel in candidates {
        let candidate = root.join(rel);
        if hub_plugins::tool_layout::is_reparse_or_symlink(&candidate) || !candidate.is_file() {
            continue;
        }
        let Ok(resolved) = candidate.canonicalize() else {
            continue;
        };
        if !resolved.starts_with(&root) {
            continue;
        }
        let Ok(meta) = resolved.metadata() else {
            continue;
        };
        if meta.len() == 0 || meta.len() > 256 * 1024 {
            continue;
        }
        let ext = resolved
            .extension()
            .and_then(|s| s.to_str())
            .map(str::to_ascii_lowercase);
        let mime = match ext.as_deref() {
            Some("svg") => "image/svg+xml",
            Some("png") => "image/png",
            Some("webp") => "image/webp",
            Some("ico") => "image/x-icon",
            Some("jpg" | "jpeg") => "image/jpeg",
            _ => continue,
        };
        let Ok(bytes) = std::fs::read(&resolved) else {
            continue;
        };
        return Some(format!("data:{mime};base64,{}", encode_base64(&bytes)));
    }
    None
}

fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0];
        let b1 = chunk.get(1).copied().unwrap_or(0);
        let b2 = chunk.get(2).copied().unwrap_or(0);
        out.push(char::from(TABLE[usize::from(b0 >> 2)]));
        out.push(char::from(
            TABLE[usize::from(((b0 & 0x03) << 4) | (b1 >> 4))],
        ));
        if chunk.len() > 1 {
            out.push(char::from(
                TABLE[usize::from(((b1 & 0x0f) << 2) | (b2 >> 6))],
            ));
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(char::from(TABLE[usize::from(b2 & 0x3f)]));
        } else {
            out.push('=');
        }
    }
    out
}

fn read_schema(root: &std::path::Path, name: &str) -> Result<Value, BridgeError> {
    let root = root
        .canonicalize()
        .map_err(|_| BridgeError::new("storage_error", "工具目录不可读"))?;
    let path = root
        .join(name)
        .canonicalize()
        .map_err(|_| BridgeError::new("storage_error", "工具schema不可读"))?;
    if !path.starts_with(&root)
        || path
            .metadata()
            .map_or(true, |info| info.len() > 1024 * 1024)
    {
        return Err(BridgeError::new("invalid_response", "工具schema越界或过大"));
    }
    serde_json::from_slice(
        &std::fs::read(path).map_err(|_| BridgeError::new("storage_error", "工具schema不可读"))?,
    )
    .map_err(|_| BridgeError::new("invalid_response", "工具schema不是合法JSON"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[tokio::test]
    async fn cached_snapshot_must_not_borrow_a_new_terminal_sequence() {
        for operation in [
            "tool.install",
            "tool.upgrade",
            "tool.rollback",
            "tool.uninstall",
        ] {
            let bridge = DesktopBridge::new(
                std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("../../target/test-tmp/nb2-no-io"),
                std::path::PathBuf::new(),
                Arc::new(|_| {}),
            );
            let (session_id, sequence, _, _) = bridge.session.snapshot();
            *bridge.snapshot_cache.lock().unwrap() = Some(DesktopSnapshot {
                status: "connected",
                app_version: env!("CARGO_PKG_VERSION"),
                debug_build: cfg!(debug_assertions),
                session_id,
                sequence,
                active_calls: vec![],
                operations: vec![],
                connected_tools: vec![],
                tools: vec![],
                calls: vec![],
                engine_logs: vec![],
                plugins: vec![],
                ui_contributions: vec![],
                settings: bridge.settings("connected", "info"),
            });
            // 显式占住写锁，构造缓存落后于已发布终态的状态。
            // 直接控制锁/台账次序；真实并发目录读取由bridge_real覆盖。
            let _busy = bridge.transactions.write().await;
            let id = uuid::Uuid::new_v4().to_string();
            bridge
                .session
                .accept(&id, operation, None, Some("com.example.nb2"))
                .unwrap();
            bridge.session.finish(&id, Ok(json!({"committed":true})));
            let view = bridge.snapshot().await.unwrap();
            assert_eq!(view.settings["reconciling"], true);
            assert_eq!(
                view.sequence, sequence,
                "{operation}: 旧目录不能套用新completed操作的序号"
            );
            assert!(view.operations.is_empty(), "旧缓存不能混入新终态");
        }
    }
}
