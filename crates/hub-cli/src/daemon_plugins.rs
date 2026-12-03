//! 外部插件的在线管理；所有 desired 变更串行通过 hubd 主循环执行。
mod settings;
use crate::config::DaemonConfig;
use anyhow::{Context, Result, bail};
use hub_core::{DataProvider, HubCore, RpcConnection, Runtime};
use hub_plugins::{
    data_local::SqliteDataProvider,
    external_extensions::ExternalExtensionRegistries,
    external_host::{ExternalPluginProcess, restart_delay, start_external_plugin_with_settings},
};
use hub_protocol::{AdminPluginSetParams, AdminPluginStatus, AdminStatusResult, PluginManifest};
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::{Path, PathBuf},
    sync::Arc,
};
use tokio::{
    sync::{RwLock, mpsc},
    task::JoinHandle,
    time::Instant,
};
use tokio_util::sync::CancellationToken;

struct ManagedPlugin {
    root: PathBuf,
    manifest: PluginManifest,
    process: Option<ExternalPluginProcess>,
    attempt: u32,
    retry_at: Instant,
    error: Option<String>,
    applied_settings: Option<Value>,
}
/// 仅由成功完成握手/start的真实宿主进程生成；UI发行不能用磁盘新清单替代它。
#[derive(Clone, PartialEq, Eq)]
pub struct RunningPluginIdentity {
    pub root: PathBuf,
    pub version: String,
    pub descriptor: Vec<u8>,
    pub session_id: String,
}
pub type RunningPluginIdentities = Arc<RwLock<HashMap<String, RunningPluginIdentity>>>;
pub struct PluginSupervisor {
    pub registries: Arc<ExternalExtensionRegistries>,
    provider: Arc<SqliteDataProvider>,
    config: DaemonConfig,
    home: PathBuf,
    plugins: BTreeMap<String, ManagedPlugin>,
    invalid: BTreeMap<String, String>,
    tasks: HashMap<String, (CancellationToken, JoinHandle<()>)>,
    running_identities: RunningPluginIdentities,
}
impl PluginSupervisor {
    pub fn new(
        home: &Path,
        provider: Arc<SqliteDataProvider>,
        registries: Arc<ExternalExtensionRegistries>,
        config: DaemonConfig,
    ) -> Self {
        Self {
            home: home.to_owned(),
            provider,
            registries,
            config,
            plugins: BTreeMap::new(),
            invalid: BTreeMap::new(),
            tasks: HashMap::new(),
            running_identities: Arc::default(),
        }
    }
    #[must_use]
    pub fn running_identities(&self) -> RunningPluginIdentities {
        self.running_identities.clone()
    }
    async fn records(&self) -> Result<Vec<Value>> {
        crate::plugin_records(&self.home, &self.provider).await
    }
    #[allow(clippy::too_many_lines)]
    /// 协调 desired、进程退出及依赖拓扑，返回是否改变活动适配器。
    /// # Errors
    /// 数据库读写或兼容导入失败时返回错误。
    pub async fn reconcile(&mut self) -> Result<bool> {
        let records = self.records().await?;
        for id in self.config.plugins.keys() {
            if !records.iter().any(|record| record["id"] == *id) {
                bail!(
                    "config.toml plugins.{id}：尚未登记的外部插件；请先 hub dev link（内置 TCP/process/SQLite 不受此表管理）"
                );
            }
        }
        let effective: HashSet<String> = records
            .iter()
            .filter(|record| {
                self.config.effective(
                    record["id"].as_str().unwrap_or(""),
                    record["enabled"] == true,
                )
            })
            .filter_map(|r| r["id"].as_str().map(str::to_owned))
            .collect();
        let mut changed = false;
        for record in &records {
            let id = record["id"].as_str().context("插件缺少 ID")?;
            if self.plugins.contains_key(id) {
                continue;
            }
            let loaded = (|| -> Result<ManagedPlugin> {
                let root = PathBuf::from(record["path"].as_str().context("插件缺少开发链接 path")?);
                let manifest = hub_protocol::load_plugin_manifest(root.join("hub.plugin.toml"))?;
                if manifest.plugin.id != id {
                    bail!("插件链接 ID 与清单不一致");
                }
                Ok(ManagedPlugin {
                    root,
                    manifest,
                    process: None,
                    attempt: 0,
                    retry_at: Instant::now(),
                    error: None,
                    applied_settings: None,
                })
            })();
            match loaded {
                Ok(plugin) => {
                    self.invalid.remove(id);
                    self.plugins.insert(id.into(), plugin);
                }
                Err(error) => {
                    self.invalid.insert(id.into(), format!("{error:#}"));
                }
            }
        }
        // 先检测进程退出，再停掉失去依赖的消费者。每次迭代最多停掉一层，直至稳定。
        let ids = self.plugins.keys().cloned().collect::<Vec<_>>();
        let mut exited = Vec::new();
        for id in &ids {
            let Some(plugin) = self.plugins.get_mut(id) else {
                continue;
            };
            if let Some(process) = &mut plugin.process {
                match process.try_wait() {
                    Ok(None) => {}
                    outcome => {
                        self.running_identities.write().await.remove(id);
                        plugin.error = Some(format!("插件进程退出：{outcome:?}"));
                        if let Some(mut process) = plugin.process.take() {
                            let _ = process.stop().await;
                        }
                        self.registries.unregister(id).await;
                        plugin.retry_at = Instant::now() + restart_delay(plugin.attempt);
                        plugin.attempt = plugin.attempt.saturating_add(1);
                        changed = true;
                        exited.push(id.clone());
                    }
                }
            }
        }
        // 旧 transport/gateway 任务仍引用旧会话；重启前必须移除，不能按相同实现 ID 复用。
        for id in exited {
            self.stop_tasks(Some(&id)).await;
        }
        for _ in 0..ids.len().max(1) {
            let running = self
                .plugins
                .iter()
                .filter(|(_, p)| p.process.is_some())
                .map(|(id, _)| id.clone())
                .collect::<HashSet<_>>();
            let mut stopped = false;
            for id in &ids {
                let needs_stop = self.plugins.get(id).is_some_and(|plugin| {
                    plugin.process.is_some()
                        && (!effective.contains(id)
                            || !plugin
                                .manifest
                                .plugin
                                .dependencies
                                .iter()
                                .all(|dep| running.contains(dep)))
                });
                if needs_stop {
                    // 在等待生命周期stop前撤掉运行身份，不能让旧lease在清退期间继续获权。
                    self.running_identities.write().await.remove(id);
                    self.stop_tasks(Some(id)).await;
                }
                let Some(plugin) = self.plugins.get_mut(id) else {
                    continue;
                };
                let deps_ok = plugin
                    .manifest
                    .plugin
                    .dependencies
                    .iter()
                    .all(|dep| running.contains(dep));
                if plugin.process.is_some() && (!effective.contains(id) || !deps_ok) {
                    if let Some(mut process) = plugin.process.take() {
                        if let Err(error) = process.stop().await {
                            plugin.error = Some(error);
                        }
                    }
                    plugin.error = if effective.contains(id) {
                        Some("依赖未运行".into())
                    } else {
                        None
                    };
                    self.registries.unregister(id).await;
                    stopped = true;
                    changed = true;
                }
            }
            if !stopped {
                break;
            }
        }
        // 拓扑启动；失败保留对象和错误，后续使用有界退避重试，禁用不会进入此分支。
        for _ in 0..ids.len().max(1) {
            let running = self
                .plugins
                .iter()
                .filter(|(_, p)| p.process.is_some())
                .map(|(id, _)| id.clone())
                .collect::<HashSet<_>>();
            let mut started = false;
            for id in &ids {
                let Some(plugin) = self.plugins.get_mut(id) else {
                    continue;
                };
                if !effective.contains(id) || plugin.process.is_some() {
                    continue;
                }
                if !plugin
                    .manifest
                    .plugin
                    .dependencies
                    .iter()
                    .all(|dep| running.contains(dep))
                {
                    plugin.error = Some("依赖未启用、失败或存在依赖环".into());
                    continue;
                }
                if Instant::now() < plugin.retry_at {
                    continue;
                }
                let configured = settings::load_launch(&self.home, &plugin.root, &plugin.manifest);
                let result = match &configured {
                    Ok(configured) => {
                        start_external_plugin_with_settings(&plugin.root, &configured.values).await
                    }
                    Err(_) => Err("插件普通设置无效或未完成，请读取并保存设置后重新启用".into()),
                };
                match result {
                    Ok(mut process)
                        if configured.as_ref().is_ok_and(|configured| {
                            serde_json::to_value(&process.manifest).ok().as_ref()
                                != Some(&configured.descriptor)
                        }) =>
                    {
                        let _ = process.stop().await;
                        plugin.error =
                            Some("插件在设置核验与启动之间发生变化，请正式重新加载".into());
                    }
                    Ok(mut process) => match self
                        .registries
                        .register(&process.manifest, process.session.clone())
                        .await
                    {
                        Ok(()) => {
                            let identity = RunningPluginIdentity {
                                root: process.package_root.clone(),
                                version: process.manifest.plugin.version.clone(),
                                descriptor: serde_json::to_vec(&process.manifest)?,
                                session_id: process.session.session_id.clone(),
                            };
                            // 使用真正交给握手/扩展注册的完整descriptor，绝不再次从磁盘更新运行身份。
                            plugin.manifest = process.manifest.clone();
                            self.running_identities
                                .write()
                                .await
                                .insert(id.clone(), identity);
                            plugin.process = Some(process);
                            plugin.applied_settings =
                                configured.ok().map(|configured| configured.identity);
                            plugin.error = None;
                            started = true;
                            changed = true;
                        }
                        Err(error) => {
                            let _ = process.stop().await;
                            self.registries.unregister(id).await;
                            plugin.error = Some(error);
                        }
                    },
                    Err(error) => plugin.error = Some(error),
                }
                if plugin.process.is_none() {
                    plugin.retry_at = Instant::now() + restart_delay(plugin.attempt);
                    plugin.attempt = plugin.attempt.saturating_add(1);
                }
            }
            if !started {
                break;
            }
        }
        for status in self.status().await?.plugins {
            self.provider
                .plugin_runtime_details(&status.id, &status.runtime_state, status.error.as_deref())
                .await
                .map_err(anyhow::Error::msg)?;
        }
        Ok(changed)
    }
    /// 返回本次进程的实际配置、期望状态和运行错误。
    /// # Errors
    /// 数据库记录无法读取时返回错误。
    pub async fn status(&self) -> Result<AdminStatusResult> {
        let mut plugins = Vec::new();
        for record in self.records().await? {
            let id = record["id"].as_str().context("插件缺少 ID")?.to_owned();
            let desired_enabled = record["enabled"] == true;
            let effective_enabled = self.config.effective(&id, desired_enabled);
            let plugin = self.plugins.get(&id);
            let running = plugin.is_some_and(|p| p.process.is_some());
            let error = if effective_enabled {
                self.invalid
                    .get(&id)
                    .cloned()
                    .or_else(|| plugin.and_then(|p| p.error.clone()))
            } else {
                None
            };
            let (settings_contributions, settings_error) =
                match self.settings_descriptors(&id).await {
                    Ok(descriptors) => (descriptors, None),
                    Err(_) => (Vec::new(), Some("unavailable".into())),
                };
            plugins.push(AdminPluginStatus {
                settings_contributions,
                settings_error,
                config_override: self.config.plugins.get(&id).copied(),
                id,
                desired_enabled,
                effective_enabled,
                runtime_state: if !effective_enabled {
                    "disabled"
                } else if running {
                    "running"
                } else if error.is_some() {
                    "failed"
                } else {
                    "starting"
                }
                .into(),
                error,
            });
        }
        let mut management_capabilities = vec![hub_protocol::method::ADMIN_TOOL_START.into()];
        if cfg!(any(windows, target_os = "macos")) {
            management_capabilities.extend([
                hub_protocol::method::ADMIN_PLUGIN_SETTINGS_GET.into(),
                hub_protocol::method::ADMIN_PLUGIN_SETTINGS_SET.into(),
            ]);
        }
        if cfg!(any(windows, target_os = "macos")) {
            management_capabilities.extend([
                hub_protocol::method::ADMIN_UI_MOUNT.into(),
                hub_protocol::method::ADMIN_UI_UNMOUNT.into(),
            ]);
        }
        Ok(AdminStatusResult {
            resource_status: None,
            ui_contribution_descriptors: None,
            ui_contribution_descriptors_error: None,
            ui_panel_descriptors: Vec::new(),
            ui_panel_descriptors_error: None,
            management_capabilities,
            connected_tools: Vec::new(),
            plugins,
            idle_timeout_ms: self.config.idle_timeout_ms,
            log_level: self.config.log_level.as_str().into(),
        })
    }
    /// 持久化开关并等待本次启停结果。
    /// # Errors
    /// 配置、依赖约束、数据库或协调失败时返回错误。
    pub async fn set_enabled(
        &mut self,
        params: AdminPluginSetParams,
    ) -> Result<AdminPluginStatus, hub_protocol::RpcError> {
        let internal = |error: anyhow::Error| {
            hub_protocol::RpcError::business(
                hub_protocol::ErrorCode::InternalError,
                format!("{error:#}"),
            )
        };
        let records = self.records().await.map_err(internal)?;
        validate_change(&self.config, &records, &params.id, params.enabled).map_err(|error| {
            hub_protocol::RpcError::business(
                hub_protocol::ErrorCode::InvalidParams,
                format!("{error:#}"),
            )
        })?;
        self.provider
            .plugin_desired(&params.id, params.enabled)
            .await
            .map_err(|error| {
                hub_protocol::RpcError::business(hub_protocol::ErrorCode::InternalError, error)
            })?;
        if params.enabled
            && self
                .plugins
                .get(&params.id)
                .is_some_and(|plugin| plugin.process.is_none())
        {
            // 显式停用后重新启用重新读取登记路径/清单；运行中的对象绝不因磁盘变化热授新权。
            self.plugins.remove(&params.id);
            self.invalid.remove(&params.id);
        }
        if let Some(plugin) = self.plugins.get_mut(&params.id) {
            plugin.retry_at = Instant::now();
        }
        self.reconcile().await.map_err(internal)?;
        self.status()
            .await
            .map_err(internal)?
            .plugins
            .into_iter()
            .find(|p| p.id == params.id)
            .context("插件状态消失")
            .map_err(internal)
    }
    pub async fn refresh(
        &mut self,
        core: &HubCore,
        fallback_runtime: Arc<dyn Runtime>,
        fallback_data: Arc<dyn DataProvider>,
        connections: mpsc::UnboundedSender<Box<dyn RpcConnection>>,
    ) {
        core.set_runtime(
            self.registries
                .runtimes
                .ordered()
                .await
                .into_iter()
                .next()
                .map_or(fallback_runtime, |(_, r)| r),
        )
        .await;
        core.set_data_provider(
            self.registries
                .data_providers
                .ordered()
                .await
                .into_iter()
                .next()
                .map_or(fallback_data, |(_, r)| r),
        )
        .await;
        core.set_middlewares(
            self.registries
                .middlewares
                .ordered()
                .await
                .into_iter()
                .map(|(_, m)| m)
                .collect(),
        )
        .await;
        let transports = self.registries.transports.ordered().await;
        let gateways = self.registries.gateways.ordered().await;
        let active = transports
            .iter()
            .map(|(id, _)| id.clone())
            .collect::<HashSet<_>>();
        let mut active = active;
        active.extend(gateways.iter().map(|(id, _)| id.clone()));
        let stale = self
            .tasks
            .keys()
            .filter(|id| !active.contains(*id))
            .cloned()
            .collect::<Vec<_>>();
        for id in stale {
            if let Some((stop, task)) = self.tasks.remove(&id) {
                stop.cancel();
                task.abort();
                let _ = task.await;
            }
        }
        for (id, transport) in transports {
            if self.tasks.contains_key(&id) {
                continue;
            }
            let sender = connections.clone();
            let stop = CancellationToken::new();
            let shutdown = stop.clone();
            let task = tokio::spawn(async move {
                loop {
                    tokio::select! {
                        ()=shutdown.cancelled()=>break,
                        result=transport.accept()=>match result { Ok(connection)=> { if sender.send(connection).is_err() {break;} }, Err(_)=>tokio::time::sleep(std::time::Duration::from_millis(100)).await }
                    }
                }
            });
            self.tasks.insert(id, (stop, task));
        }
        for (id, gateway) in gateways {
            if self.tasks.contains_key(&id) {
                continue;
            }
            let stop = CancellationToken::new();
            let shutdown = stop.clone();
            let task = tokio::spawn(async move {
                if let Err(error) = gateway.serve(shutdown).await {
                    eprintln!("external gateway failed: {error}");
                }
            });
            self.tasks.insert(id, (stop, task));
        }
    }
    async fn stop_tasks(&mut self, plugin: Option<&str>) {
        let ids = self
            .tasks
            .keys()
            .filter(|id| plugin.is_none_or(|plugin| id.starts_with(&format!("{plugin}:"))))
            .cloned()
            .collect::<Vec<_>>();
        for id in ids {
            if let Some((stop, mut task)) = self.tasks.remove(&id) {
                stop.cancel();
                if tokio::time::timeout(std::time::Duration::from_secs(3), &mut task)
                    .await
                    .is_err()
                {
                    task.abort();
                    let _ = task.await;
                }
            }
        }
    }
    pub async fn stop(&mut self) {
        self.running_identities.write().await.clear();
        self.stop_tasks(None).await;
        // 依赖的消费者先停止。
        while !self.plugins.is_empty() {
            let id = self
                .plugins
                .keys()
                .find(|id| {
                    !self
                        .plugins
                        .values()
                        .any(|p| p.manifest.plugin.dependencies.contains(id))
                })
                .cloned()
                .or_else(|| self.plugins.keys().next().cloned());
            let Some(id) = id else {
                break;
            };
            if let Some(mut plugin) = self.plugins.remove(&id) {
                if let Some(process) = &mut plugin.process {
                    let _ = process.stop().await;
                }
            }
            self.registries.unregister(&id).await;
        }
    }
}
/// 在线和离线管理共享相同的配置约束及依赖检查，不写 legacy JSON。
/// # Errors
/// 插件未登记、清单损坏、依赖或配置约束冲突时返回错误。
pub fn validate_change(
    config: &DaemonConfig,
    records: &[Value],
    id: &str,
    enabled: bool,
) -> Result<()> {
    config.check_change(id, enabled)?;
    let record = records
        .iter()
        .find(|r| r["id"] == id)
        .context("插件尚未登记")?;
    if enabled {
        let path = record["path"].as_str().context("插件缺少开发链接 path")?;
        let manifest = hub_protocol::load_plugin_manifest(Path::new(path).join("hub.plugin.toml"))?;
        for dependency in &manifest.plugin.dependencies {
            if !records.iter().any(|r| {
                r["id"] == *dependency && config.effective(dependency, r["enabled"] == true)
            }) {
                bail!("依赖 {dependency} 未启用");
            }
        }
    } else {
        for other in records {
            let other_id = other["id"].as_str().context("插件缺少 ID")?;
            if other_id == id || !config.effective(other_id, other["enabled"] == true) {
                continue;
            }
            if let Some(path) = other["path"].as_str() {
                let manifest =
                    hub_protocol::load_plugin_manifest(Path::new(path).join("hub.plugin.toml"))?;
                if manifest.plugin.dependencies.iter().any(|dep| dep == id) {
                    bail!("插件 {id} 仍被已启用插件 {other_id} 依赖");
                }
            }
        }
    }
    Ok(())
}
