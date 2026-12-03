//! HUB 本地守护进程入口。
use anyhow::{Context, Result, bail};
use hub_cli::{config::DaemonConfig, daemon_plugins::PluginSupervisor};
use hub_core::{
    CoreEvent, HubCore, ManagementCommand, PeerDefinition, Plugin, Transport,
    serve_peer_with_management,
};
use hub_plugins::{
    data_local::SqliteDataProvider,
    external_extensions::ExternalExtensionRegistries,
    runtime::ProcessRuntime,
    tool_layout::{
        RunSource, ensure_tool_mode_dirs, releases_root, resolve_effective_run_source,
        scan_repo_manifests, sync_builtin_skills, sync_release_current_link, sync_tool_shim,
    },
    transport_tcp::{EndpointInfo, TcpTransport},
};
use hub_protocol::{ProtocolVersion, ToolManifest};
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::Arc,
};
use tokio::{
    io::AsyncWriteExt,
    net::TcpStream,
    sync::{Mutex, mpsc},
};
use tokio_util::sync::CancellationToken;

struct LockFile(PathBuf);
impl Drop for LockFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let result = run_daemon().await;
    if let Err(error) = &result {
        let directory = hub_cli::home().join("logs");
        if fs::create_dir_all(&directory).is_ok() {
            if let Ok(mut file) = OpenOptions::new()
                .create(true)
                .append(true)
                .open(directory.join("hubd.log"))
            {
                let _ = writeln!(file, "hubd failed: {error:#}");
            }
        }
    }
    result
}
#[allow(clippy::too_many_lines)]
async fn run_daemon() -> Result<()> {
    let home = hub_cli::home();
    let config = DaemonConfig::load(&home)?;
    let run_dir = home.join("run");
    fs::create_dir_all(&run_dir)?;
    let endpoint_path = run_dir.join("endpoint.json");
    let lock_path = run_dir.join("hubd.lock");
    let stop_path = run_dir.join("stop");
    let mut lock = match OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&lock_path)
    {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            let running = if let Some(info) = read_endpoint(&endpoint_path).await {
                TcpStream::connect((info.host.as_str(), info.port))
                    .await
                    .is_ok()
            } else {
                false
            };
            if running {
                bail!("同一 HUB_HOME 下 hubd 已在运行");
            }
            fs::remove_file(&lock_path).context("删除残留 hubd 锁失败")?;
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&lock_path)?
        }
        Err(error) => return Err(error.into()),
    };
    let _ = fs::remove_file(&stop_path);
    writeln!(lock, "{}", std::process::id())?;
    let _lock_guard = LockFile(lock_path);
    let daemon_shutdown = CancellationToken::new();
    let core = Arc::new(HubCore::default());
    core.set_log_level(config.log_level.as_str());
    let (management_sender, mut management_receiver) = mpsc::channel::<ManagementCommand>(16);
    let extension_registries = Arc::new(ExternalExtensionRegistries::default());
    let data_directory = home.join("data");
    fs::create_dir_all(&data_directory)?;
    hub_plugins::tool_layout::migrate_legacy_home_if_needed(&home);
    let _ = sync_builtin_skills(&home);
    let data_provider = Arc::new(
        SqliteDataProvider::open(data_directory.join("hub.sqlite3")).map_err(anyhow::Error::msg)?,
    );
    let packages = {
        let _install_lock = hub_cas::ProcessLock::acquire(home.join("install.lock"))?;
        hub_cli::recover_install_operations_async(&home, &data_provider).await?;
        let current_versions = data_provider
            .current_versions()
            .await
            .map_err(anyhow::Error::msg)?;
        let run_sources = data_provider
            .tool_run_sources()
            .await
            .map_err(anyhow::Error::msg)?;
        let packages = installed_packages(&home, &current_versions, &run_sources);
        let installed_root = releases_root(&home);
        for package in packages.values() {
            if package.run_source == RunSource::Release
                && package.version_root.starts_with(&installed_root)
                && current_versions.get(&package.manifest.tool.id)
                    != Some(&package.manifest.tool.version)
            {
                data_provider
                    .record_install(
                        &package.manifest.tool.id,
                        &package.manifest.tool.version,
                        None,
                        true,
                    )
                    .await
                    .map_err(anyhow::Error::msg)?;
            }
        }
        packages
    };
    let mut supervisor = PluginSupervisor::new(
        &home,
        data_provider.clone(),
        extension_registries.clone(),
        config.clone(),
    );
    supervisor.reconcile().await?;
    let (audit_sender, audit_task) = hub_cli::audit::subscribe(data_provider.clone());
    core.set_call_audit(Some(audit_sender)).await;
    let uv = std::env::var_os("HUB_UV").map_or_else(|| PathBuf::from("uv"), PathBuf::from);
    let transport = Arc::new(TcpTransport::new(
        &endpoint_path,
        ProtocolVersion::new(1, 0),
    ));
    let tool_tokens = transport.tool_token_registry();
    for package in packages.values() {
        if package.manifest.runtime.mode == hub_protocol::RunMode::Attached {
            tool_tokens.allow_bootstrap(&package.manifest.tool.id).await;
        }
    }
    let runtime = Arc::new(
        ProcessRuntime::new(&home, &endpoint_path, uv)
            .with_tool_tokens(tool_tokens.clone())
            .with_idle_timeout(std::time::Duration::from_millis(config.idle_timeout_ms)),
    );
    let log_directory = home.join("logs");
    fs::create_dir_all(&log_directory)?;
    let log_level = config.log_level;
    append_engine_log_sync(
        &log_directory,
        log_level,
        "info",
        "hubd",
        &format!("daemon starting (installed_tools={})", packages.len()),
    );
    {
        let mut core_events = core.subscribe();
        let core_log_dir = log_directory.clone();
        tokio::spawn(async move {
            loop {
                match core_events.recv().await {
                    Ok(CoreEvent::Log {
                        source_session,
                        level,
                        message,
                    }) => {
                        append_engine_log_async(
                            &core_log_dir,
                            log_level,
                            &level,
                            &source_session,
                            &message,
                        )
                        .await;
                    }
                    Ok(CoreEvent::SessionConnected {
                        tool_id,
                        session_id,
                    }) if tool_id != "com.hub.cli" => {
                        append_engine_log_async(
                            &core_log_dir,
                            log_level,
                            "info",
                            &tool_id,
                            &format!("connected ({session_id})"),
                        )
                        .await;
                    }
                    Ok(CoreEvent::SessionDisconnected {
                        tool_id,
                        session_id,
                    }) if tool_id != "com.hub.cli" => {
                        append_engine_log_async(
                            &core_log_dir,
                            log_level,
                            "info",
                            &tool_id,
                            &format!("disconnected ({session_id})"),
                        )
                        .await;
                    }
                    Ok(CoreEvent::CallCompleted(record)) => {
                        if let Some(code) = record.result_code {
                            append_engine_log_async(
                                &core_log_dir,
                                log_level,
                                "warn",
                                &record.target_tool,
                                &format!(
                                    "call {} from {} failed (code={code}, {}ms)",
                                    record.capability,
                                    record.caller_tool,
                                    record.elapsed.as_millis()
                                ),
                            )
                            .await;
                        } else {
                            append_engine_log_async(
                                &core_log_dir,
                                log_level,
                                "info",
                                &record.target_tool,
                                &format!(
                                    "call {} from {} succeeded ({}ms)",
                                    record.capability,
                                    record.caller_tool,
                                    record.elapsed.as_millis()
                                ),
                            )
                            .await;
                        }
                    }
                    Ok(_) | Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
        });
    }
    if let Some(mut logs) = runtime.take_log_receiver().await {
        let runtime_log_dir = log_directory.clone();
        tokio::spawn(async move {
            while let Some(log) = logs.recv().await {
                let level = if log.stream == "stderr" {
                    "error"
                } else {
                    "info"
                };
                if !log_level.permits(level) {
                    continue;
                }
                let path = runtime_log_dir.join(format!("{}.log", log.tool_id));
                if let Ok(mut file) = tokio::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(path)
                    .await
                {
                    let line = format!("[{}] {}\n", log.stream, log.line);
                    let _ = file.write_all(line.as_bytes()).await;
                }
                append_engine_log_async(
                    &runtime_log_dir,
                    log_level,
                    level,
                    &log.tool_id,
                    &log.line,
                )
                .await;
            }
        });
    }
    for package in packages.values() {
        let definition =
            PeerDefinition::load(&package.manifest_path).map_err(anyhow::Error::msg)?;
        core.add_installed_capabilities(definition.capabilities)
            .await;
        core.add_tool_manifest(package.manifest.clone()).await;
        runtime
            .add_tool_with_source(
                package.root.clone(),
                package.manifest.clone(),
                package.run_source,
            )
            .await;
    }
    let mut initial_tools: HashSet<String> = packages.keys().cloned().collect();
    initial_tools.insert("com.hub.cli".to_owned());
    let tools = Arc::new(tokio::sync::RwLock::new(initial_tools));
    let packages = Arc::new(tokio::sync::RwLock::new(packages));
    let ui_owners_map = {
        let guard = packages.read().await;
        guard
            .iter()
            .map(|(id, package)| (id.clone(), package.manifest.tool.version.clone()))
            .collect()
    };
    let ui_sessions = hub_cli::ui_sessions::UiSessions::new(
        home.clone(),
        data_provider.clone(),
        config.clone(),
        core.clone(),
        hub_cli::ui_sessions::UiRuntimeOwners {
            tools: ui_owners_map,
            plugins: supervisor.running_identities(),
        },
        daemon_shutdown.child_token(),
    );
    let stdio_transport = runtime.stdio_transport();
    transport.start().await.map_err(anyhow::Error::msg)?;
    append_engine_log_sync(&log_directory, log_level, "info", "hubd", "daemon ready");
    let (external_connections, mut external_connection_receiver) = mpsc::unbounded_channel();
    supervisor
        .refresh(
            &core,
            runtime.clone(),
            data_provider.clone(),
            external_connections.clone(),
        )
        .await;
    let connections = Arc::new(Mutex::new(HashSet::<String>::new()));
    let mut stop_check = tokio::time::interval(std::time::Duration::from_millis(200));
    let mut connection_tasks = tokio::task::JoinSet::new();
    let mut plugin_check = tokio::time::interval(std::time::Duration::from_millis(100));
    loop {
        tokio::select! {
            signal = tokio::signal::ctrl_c() => { signal?; break; }
            () = daemon_shutdown.cancelled() => break,
            result = connection_tasks.join_next(), if !connection_tasks.is_empty() => {
                if let Some(Err(error)) = result { eprintln!("hubd connection task failed: {error}"); }
            }
            _ = stop_check.tick() => { if tokio::fs::try_exists(&stop_path).await.unwrap_or(false) { let _ = tokio::fs::remove_file(&stop_path).await; break; } }
            _ = plugin_check.tick() => {
                if supervisor.reconcile().await? {
                    supervisor.refresh(&core,runtime.clone(),data_provider.clone(),external_connections.clone()).await;
                }
                reconcile_tool_packages(&home, &data_provider, &core, &runtime, &tool_tokens, &tools, &packages).await;
                dispatch_upgrades(&home, &data_provider, &core).await?;
                ui_sessions.reconcile().await;
            },
            Some(command)=management_receiver.recv()=> {
                let internal=|error:anyhow::Error|hub_protocol::RpcError::business(hub_protocol::ErrorCode::InternalError,format!("{error:#}"));
                let result=if command.method==hub_protocol::method::ADMIN_UI_MOUNT {
                    match serde_json::from_value(command.params) {
                        Ok(params)=>ui_sessions.issue(&command.session_id,params).await.and_then(|result|serde_json::to_value(result).map_err(|_|hub_protocol::RpcError::business(hub_protocol::ErrorCode::InternalError,"UI mount result serialization failed"))),
                        Err(_)=>Err(hub_protocol::RpcError::business(hub_protocol::ErrorCode::InvalidParams,"invalid UI mount parameters")),
                    }
                } else if command.method==hub_protocol::method::ADMIN_UI_UNMOUNT {
                    match serde_json::from_value(command.params) {
                        Ok(params)=>ui_sessions.revoke(&command.session_id,&params).await.map(|()|serde_json::json!({})),
                        Err(_)=>Err(hub_protocol::RpcError::business(hub_protocol::ErrorCode::InvalidParams,"invalid UI unmount parameters")),
                    }
                } else if command.method==hub_protocol::method::ADMIN_PLUGIN_SETTINGS_GET {
                    match serde_json::from_value(command.params) {
                        Ok(params)=>supervisor.get_settings(params).await.and_then(|result|serde_json::to_value(result).map_err(|_|hub_protocol::RpcError::business(hub_protocol::ErrorCode::InternalError,"settings result encoding failed"))),
                        Err(_)=>Err(hub_protocol::RpcError::business(hub_protocol::ErrorCode::InvalidParams,"invalid settings parameters")),
                    }
                } else if command.method==hub_protocol::method::ADMIN_PLUGIN_SETTINGS_SET {
                    match serde_json::from_value(command.params) {
                        Ok(params)=>supervisor.set_settings(params).await,
                        Err(_)=>Err(hub_protocol::RpcError::business(hub_protocol::ErrorCode::InvalidParams,"invalid settings parameters")),
                    }
                } else if command.method==hub_protocol::method::ADMIN_STATUS {
                    match supervisor.status().await {
                        Ok(mut status)=> {
                              status.resource_status=Some(runtime.resource_status().await);
                            if let Ok(descriptors) = ui_sessions.contribution_descriptors().await {
                                    status.ui_panel_descriptors=descriptors.iter().filter(|entry|entry.kind==hub_protocol::UiContributionKind::Panel).map(|entry|hub_protocol::UiPanelDescriptor {owner:entry.owner.clone(),owner_version:entry.owner_version.clone(),contribution_id:entry.contribution_id.clone(),title:entry.title.clone()}).collect();
                                    status.ui_contribution_descriptors=Some(descriptors);
                            } else {
                                    status.ui_panel_descriptors_error=Some("unavailable".into());
                                    status.ui_contribution_descriptors_error=Some("unavailable".into());
                            }
                            status.connected_tools=core.sessions().await.into_iter().map(|(_,tool)|tool).filter(|id|id!="com.hub.cli" && !id.starts_with("ui:")).collect();
                            status.connected_tools.sort();status.connected_tools.dedup();
                            serde_json::to_value(status).map_err(|error|internal(error.into()))
                        },
                        Err(error)=>Err(internal(error)),
                    }
                } else {
                    match serde_json::from_value(command.params) {
                        Ok(params)=>match supervisor.set_enabled(params).await {
                            Ok(status) if status.runtime_state=="failed"=>Err(hub_protocol::RpcError::business(hub_protocol::ErrorCode::ToolStartFailed,format!("期望启用已保存，启动失败，将按退避重试：{}",status.error.as_deref().unwrap_or("unknown"))).with_data(serde_json::to_value(&status).unwrap_or(Value::Null))),
                            Ok(status)=>serde_json::to_value(status).map_err(|error|internal(error.into())),
                            Err(error)=>Err(error),
                        },
                        Err(error)=>Err(internal(error.into())),
                    }
                };
                supervisor.refresh(&core,runtime.clone(),data_provider.clone(),external_connections.clone()).await;
                let _=command.reply.send(result);
            }
            accepted = async {
                tokio::select! {
                    result = transport.accept() => result,
                    result = stdio_transport.accept() => result,
                    connection = external_connection_receiver.recv() => connection.ok_or_else(|| "external transport queue closed".to_owned()),
                }
            } => match accepted {
                Ok(connection) => {
                    let endpoint = read_endpoint(&endpoint_path).await.context("endpoint.json 消失")?;
                    let tools = tools.clone(); let packages = packages.clone(); let connections = connections.clone(); let core = core.clone();
                    let daemon_shutdown = daemon_shutdown.clone();
                    let tool_tokens = tool_tokens.clone();
                    let management_sender=management_sender.clone();
                    connection_tasks.spawn(async move { if let Err(error) = serve_connection(connection, &endpoint.token, tool_tokens, &tools, packages, connections, core, daemon_shutdown, management_sender).await { eprintln!("hubd connection failed: {error}"); } });
                }
                Err(error) if error.contains("已停止") => break,
                Err(error) => eprintln!("accept failed: {error}"),
            }
        }
    }
    daemon_shutdown.cancel();
    ui_sessions
        .shutdown()
        .await
        .map_err(|error| anyhow::anyhow!("UI session shutdown failed: {}", error.code))?;
    runtime.stop().await.map_err(anyhow::Error::msg)?;
    transport.stop().await.map_err(anyhow::Error::msg)?;
    supervisor.stop().await;
    tokio::time::timeout(std::time::Duration::from_secs(15), async {
        while let Some(result) = connection_tasks.join_next().await {
            result?;
        }
        Ok::<_, tokio::task::JoinError>(())
    })
    .await
    .context("等待连接关闭/调用记录 flush 超时")??;
    core.set_call_audit(None).await;
    let audit_result = tokio::time::timeout(std::time::Duration::from_secs(15), audit_task)
        .await
        .context("调用记录 flush 超时");
    for record in &hub_cli::plugin_records(&home, &data_provider).await? {
        if let Some(id) = record["id"].as_str() {
            data_provider
                .plugin_runtime_state(id, "stopped")
                .await
                .map_err(anyhow::Error::msg)?;
        }
    }
    audit_result??.map_err(anyhow::Error::msg)?;
    append_engine_log_sync(&log_directory, log_level, "info", "hubd", "daemon stopped");
    Ok(())
}

fn utc_timestamp() -> String {
    let duration = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let seconds = duration.as_secs();
    let days = i64::try_from(seconds / 86_400).unwrap_or(0);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let mp = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    year += i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        seconds / 3600 % 24,
        seconds / 60 % 60,
        seconds % 60,
        duration.subsec_millis()
    )
}

fn format_engine_log_line(level: &str, source: &str, message: &str) -> String {
    let clean_msg = message.replace(['\r', '\n'], " ");
    format!(
        "{} [{}] [{}] {}\n",
        utc_timestamp(),
        level.to_ascii_uppercase(),
        source,
        clean_msg
    )
}

fn append_engine_log_sync(
    log_directory: &Path,
    configured: hub_cli::config::LogLevel,
    level: &str,
    source: &str,
    message: &str,
) {
    if !configured.permits(level) {
        return;
    }
    if let Ok(mut file) = OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_directory.join("hubd.log"))
    {
        let _ = file.write_all(format_engine_log_line(level, source, message).as_bytes());
    }
}

async fn append_engine_log_async(
    log_directory: &Path,
    configured: hub_cli::config::LogLevel,
    level: &str,
    source: &str,
    message: &str,
) {
    if !configured.permits(level) {
        return;
    }
    if let Ok(mut file) = tokio::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_directory.join("hubd.log"))
        .await
    {
        let _ = file
            .write_all(format_engine_log_line(level, source, message).as_bytes())
            .await;
    }
}

async fn dispatch_upgrades(
    home: &Path,
    provider: &SqliteDataProvider,
    core: &HubCore,
) -> Result<()> {
    for notification in provider
        .pending_upgrade_notifications()
        .await
        .map_err(anyhow::Error::msg)?
    {
        let data = serde_json::to_value(&notification)?;
        if !core.publish_system_event("hub.tool.upgraded", data).await {
            continue;
        }
        let log_directory = home.join("logs");
        fs::create_dir_all(&log_directory)?;
        let mut log = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(log_directory.join("hubd.log"))?;
        writeln!(
            log,
            "tool upgrade applies on next start: {} {} -> {}",
            notification.tool_id,
            notification.from_version.as_deref().unwrap_or("none"),
            notification.to_version
        )?;
        provider
            .mark_upgrade_notification_delivered(&notification.notification_id)
            .await
            .map_err(anyhow::Error::msg)?;
    }
    Ok(())
}

#[derive(Clone)]
struct ToolPackage {
    root: PathBuf,
    version_root: PathBuf,
    manifest_path: PathBuf,
    manifest: ToolManifest,
    run_source: RunSource,
}

async fn reconcile_tool_packages(
    home: &Path,
    data_provider: &SqliteDataProvider,
    core: &HubCore,
    runtime: &ProcessRuntime,
    tool_tokens: &hub_plugins::transport_tcp::ToolTokenRegistry,
    tools: &tokio::sync::RwLock<HashSet<String>>,
    packages: &tokio::sync::RwLock<HashMap<String, ToolPackage>>,
) {
    let Ok(current_versions) = data_provider.current_versions().await else {
        return;
    };
    let Ok(run_sources) = data_provider.tool_run_sources().await else {
        return;
    };
    let refreshed = installed_packages(home, &current_versions, &run_sources);
    let unchanged = {
        let guard = packages.read().await;
        guard.len() == refreshed.len()
            && guard.iter().all(|(id, existing)| {
                refreshed.get(id).is_some_and(|next| {
                    existing.root == next.root
                        && existing.manifest.tool.version == next.manifest.tool.version
                        && existing.run_source == next.run_source
                })
            })
    };
    if unchanged {
        return;
    }
    for package in refreshed.values() {
        if package.manifest.runtime.mode == hub_protocol::RunMode::Attached {
            tool_tokens.allow_bootstrap(&package.manifest.tool.id).await;
        }
        if let Ok(definition) = PeerDefinition::load(&package.manifest_path) {
            core.add_installed_capabilities(definition.capabilities)
                .await;
            core.add_tool_manifest(package.manifest.clone()).await;
            runtime
                .add_tool_with_source(
                    package.root.clone(),
                    package.manifest.clone(),
                    package.run_source,
                )
                .await;
        }
    }
    let mut allowed: HashSet<String> = refreshed.keys().cloned().collect();
    allowed.insert("com.hub.cli".to_owned());
    *tools.write().await = allowed;
    *packages.write().await = refreshed;
}

fn scan_release_candidates(home: &Path) -> HashMap<String, Vec<ToolPackage>> {
    let mut candidates: HashMap<String, Vec<ToolPackage>> = HashMap::new();
    let releases = releases_root(home);
    let Ok(ids) = fs::read_dir(&releases) else {
        return candidates;
    };
    for id in ids.flatten() {
        let id_path = id.path();
        if id
            .file_name()
            .to_str()
            .is_some_and(|name| name.starts_with('.'))
        {
            continue;
        }
        let Ok(versions) = fs::read_dir(&id_path) else {
            continue;
        };
        for version in versions.flatten() {
            if version.file_name().to_str() == Some("current") {
                continue;
            }
            let version_path = version.path();
            if hub_plugins::tool_layout::is_reparse_or_symlink(&version_path)
                || !version_path.is_dir()
            {
                continue;
            }
            let manifest_path = version_path.join("hub.tool.toml");
            if let Ok(manifest) = hub_protocol::load_tool_manifest(&manifest_path) {
                candidates
                    .entry(manifest.tool.id.clone())
                    .or_default()
                    .push(ToolPackage {
                        root: version_path.clone(),
                        version_root: version_path,
                        manifest_path,
                        manifest,
                        run_source: RunSource::Release,
                    });
            }
        }
    }
    candidates
}

fn installed_packages(
    home: &Path,
    current_versions: &HashMap<String, String>,
    run_sources: &HashMap<String, RunSource>,
) -> HashMap<String, ToolPackage> {
    let candidates = scan_release_candidates(home);
    let mut release_selected = HashMap::new();
    for (id, mut versions) in candidates {
        let selected = current_versions
            .get(&id)
            .and_then(|current| {
                versions
                    .iter()
                    .position(|item| item.manifest.tool.version == *current)
            })
            .or_else(|| {
                versions.sort_by(|left, right| {
                    semver::Version::parse(&right.manifest.tool.version)
                        .unwrap_or(semver::Version::new(0, 0, 0))
                        .cmp(
                            &semver::Version::parse(&left.manifest.tool.version)
                                .unwrap_or(semver::Version::new(0, 0, 0)),
                        )
                });
                (!versions.is_empty()).then_some(0)
            });
        if let Some(index) = selected {
            let mut chosen = versions.swap_remove(index);
            // 尝试维护 current 目录联接并通过 current 启动，使外部写死路径不带易失效版本号。
            if let Ok(current_link) =
                sync_release_current_link(home, &id, &chosen.manifest.tool.version)
            {
                if current_link.join("hub.tool.toml").is_file() {
                    chosen.manifest_path = current_link.join("hub.tool.toml");
                    chosen.root = current_link;
                }
            }
            let _ = ensure_tool_mode_dirs(home, &id, RunSource::Release);
            let _ = sync_tool_shim(home, &id);
            release_selected.insert(id, chosen);
        }
    }

    let mut repo_packages = HashMap::new();
    for (repo_path, manifest) in scan_repo_manifests(home) {
        let id = manifest.tool.id.clone();
        let _ = ensure_tool_mode_dirs(home, &id, RunSource::Dev);
        let _ = sync_tool_shim(home, &id);
        let manifest_path = repo_path.join("hub.tool.toml");
        repo_packages.insert(
            id,
            ToolPackage {
                root: repo_path.clone(),
                version_root: repo_path,
                manifest_path,
                manifest,
                run_source: RunSource::Dev,
            },
        );
    }

    let mut all_ids: HashSet<String> = release_selected.keys().cloned().collect();
    all_ids.extend(repo_packages.keys().cloned());

    let mut packages = HashMap::new();
    for id in all_ids {
        let has_release = release_selected.contains_key(&id);
        let has_repo = repo_packages.contains_key(&id);
        let Some(effective) =
            resolve_effective_run_source(run_sources.get(&id).copied(), has_release, has_repo)
        else {
            continue;
        };
        let chosen = match effective {
            RunSource::Release => release_selected.remove(&id),
            RunSource::Dev => repo_packages.remove(&id),
        };
        if let Some(pkg) = chosen {
            packages.insert(id, pkg);
        }
    }
    packages
}

async fn read_endpoint(path: &Path) -> Option<EndpointInfo> {
    serde_json::from_slice(&tokio::fs::read(path).await.ok()?).ok()
}

#[allow(clippy::too_many_arguments)]
async fn serve_connection(
    connection: Box<dyn hub_core::RpcConnection>,
    token: &str,
    tool_tokens: Arc<hub_plugins::transport_tcp::ToolTokenRegistry>,
    installed: &tokio::sync::RwLock<HashSet<String>>,
    packages: Arc<tokio::sync::RwLock<HashMap<String, ToolPackage>>>,
    connections: Arc<Mutex<HashSet<String>>>,
    core: Arc<HubCore>,
    daemon_shutdown: CancellationToken,
    management_sender: mpsc::Sender<ManagementCommand>,
) -> Result<()> {
    let connection: Arc<dyn hub_core::RpcConnection> = Arc::from(connection);
    let installed_snapshot = installed.read().await.clone();
    let peer = hub_plugins::transport_tcp::authenticate_with_tool_tokens(
        connection.as_ref(),
        token,
        &installed_snapshot,
        ProtocolVersion::new(1, 0),
        &tool_tokens,
    )
    .await
    .map_err(|e| anyhow::anyhow!("{}: {}", e.code, e.message))?;
    connections.lock().await.insert(peer.tool_id.clone());
    let management = if peer.tool_id == "com.hub.cli" && peer.token == token {
        Some(management_sender)
    } else {
        None
    };
    let peer_tool = peer.tool_id.clone();
    let peer_token = peer.token.clone();
    let packages_snapshot = packages.read().await;
    let definition = if peer.tool_id == "com.hub.cli" && management.is_some() {
        let requires =
            packages_snapshot
                .values()
                .flat_map(|package| {
                    package.manifest.provides.iter().map(|capability| {
                        format!("{}.{}", package.manifest.tool.id, capability.name)
                    })
                })
                .collect();
        {
            let mut definition = PeerDefinition::caller(peer.tool_id.clone(), requires);
            definition.subscribes.push("hub.tool.upgraded".into());
            Ok(definition)
        }
    } else {
        match packages_snapshot.get(&peer.tool_id) {
            Some(package) => {
                PeerDefinition::load(&package.manifest_path).map_err(anyhow::Error::msg)
            }
            None => Err(anyhow::anyhow!("已鉴权工具没有对应的安装清单")),
        }
    };
    drop(packages_snapshot);
    let result = match definition {
        Ok(definition) => serve_peer_with_management(
            core,
            connection,
            peer.session_id,
            definition,
            Some(daemon_shutdown),
            management,
        )
        .await
        .map_err(anyhow::Error::msg),
        Err(error) => Err(error),
    };
    connections.lock().await.remove(&peer_tool);
    tool_tokens.revoke(&peer_tool, &peer_token).await;
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use hub_plugins::tool_layout::{release_current_dir, release_version_dir};

    #[test]
    fn daemon_selects_sqlite_current_version_and_falls_back_for_legacy_rows() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("hubd-version-selection-{}", uuid::Uuid::new_v4()));
        for version in ["1.0.0", "2.0.0"] {
            let directory = release_version_dir(&root, "com.example.versioned", version);
            fs::create_dir_all(&directory).unwrap();
            fs::write(
                directory.join("hub.tool.toml"),
                format!(
                    "[tool]\nid=\"com.example.versioned\"\nname=\"Versioned\"\nversion=\"{version}\"\n[runtime]\nkind=\"exe\"\nentry=\"main.exe\"\nmode=\"daemon\"\n"
                ),
            )
            .unwrap();
        }
        let selected = installed_packages(
            &root,
            &HashMap::from([("com.example.versioned".to_owned(), "1.0.0".to_owned())]),
            &HashMap::new(),
        );
        assert_eq!(
            selected["com.example.versioned"].manifest.tool.version,
            "1.0.0"
        );
        assert_eq!(
            selected["com.example.versioned"].run_source,
            RunSource::Release
        );
        let legacy = installed_packages(&root, &HashMap::new(), &HashMap::new());
        assert_eq!(
            legacy["com.example.versioned"].manifest.tool.version,
            "2.0.0"
        );

        // 同时存在开发仓库时默认仍优先运行 Release，显式指定 Dev 时切换至 repos/<id>。
        let dev_repo = hub_plugins::tool_layout::repo_dir(&root, "com.example.versioned");
        fs::create_dir_all(&dev_repo).unwrap();
        fs::write(
            dev_repo.join("hub.tool.toml"),
            "[tool]\nid=\"com.example.versioned\"\nname=\"Versioned Dev\"\nversion=\"3.0.0-dev\"\n[runtime]\nkind=\"exe\"\nentry=\"main.exe\"\nmode=\"daemon\"\n",
        )
        .unwrap();
        let default_mode = installed_packages(
            &root,
            &HashMap::from([("com.example.versioned".to_owned(), "1.0.0".to_owned())]),
            &HashMap::new(),
        );
        assert_eq!(
            default_mode["com.example.versioned"].run_source,
            RunSource::Release
        );
        let dev_mode = installed_packages(
            &root,
            &HashMap::from([("com.example.versioned".to_owned(), "1.0.0".to_owned())]),
            &HashMap::from([("com.example.versioned".to_owned(), RunSource::Dev)]),
        );
        assert_eq!(dev_mode["com.example.versioned"].run_source, RunSource::Dev);
        assert_eq!(
            dev_mode["com.example.versioned"].manifest.tool.version,
            "3.0.0-dev"
        );
        let _ = hub_plugins::tool_layout::remove_directory_junction(&release_current_dir(
            &root,
            "com.example.versioned",
        ));
        fs::remove_dir_all(root).unwrap();
    }
}
