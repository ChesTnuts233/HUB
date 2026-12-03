//! 清单驱动的外部插件启动与生命周期。
use hub_core::{ExternalPluginSession, RpcConnection};
use hub_protocol::{PluginManifest, PluginRuntimeKind};
use std::{
    path::{Component, Path, PathBuf},
    process::Stdio,
    sync::Arc,
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    process::{Child, Command},
    time::timeout,
};

/// 已完成协议握手并启动的外部插件进程。
pub struct ExternalPluginProcess {
    /// 实际加载清单并启动进程的规范包根，不从后续磁盘清单重新推断。
    pub package_root: PathBuf,
    /// 与子进程对应的清单。
    pub manifest: PluginManifest,
    /// 通过 token、版本和扩展声明校验后的活动会话。
    pub session: Arc<ExternalPluginSession>,
    child: Child,
}

/// 外部插件进程连续崩溃时使用的有界指数退避间隔。
#[must_use]
pub fn restart_delay(attempt: u32) -> Duration {
    Duration::from_secs(1_u64.checked_shl(attempt.min(6)).unwrap_or(60).min(60))
}

impl ExternalPluginProcess {
    /// 返回子进程是否已退出。
    ///
    /// # Errors
    /// 操作系统进程状态查询失败时返回错误。
    pub fn try_wait(&mut self) -> Result<Option<std::process::ExitStatus>, String> {
        self.child.try_wait().map_err(|error| error.to_string())
    }

    /// 请求插件停止并在有限宽限期后回收本进程。
    ///
    /// # Errors
    /// 生命周期 RPC、等待或子进程回收失败时返回错误。
    pub async fn stop(&mut self) -> Result<(), String> {
        let lifecycle = timeout(Duration::from_secs(10), self.session.stop()).await;
        match lifecycle {
            Ok(Ok(())) => {}
            Ok(Err(error)) => return Err(error.message),
            Err(_) => return Err("plugin.lifecycle.stop 超时".into()),
        }
        match timeout(Duration::from_secs(3), self.child.wait()).await {
            Ok(Ok(_)) => Ok(()),
            Ok(Err(error)) => Err(error.to_string()),
            Err(_) => {
                self.child
                    .start_kill()
                    .map_err(|error| format!("停止外部插件进程失败：{error}"))?;
                self.child
                    .wait()
                    .await
                    .map_err(|error| format!("回收外部插件进程失败：{error}"))?;
                Ok(())
            }
        }
    }
}

/// 从包内清单入口选择解释器并执行真实外部插件握手。
///
/// # Errors
/// 清单入口越界/不存在、进程启动、握手、身份校验或声明校验失败时返回错误。
pub async fn start_external_plugin(
    root: impl AsRef<Path>,
) -> Result<ExternalPluginProcess, String> {
    start_external_plugin_with_settings(root, &serde_json::json!({})).await
}
/// 使用已核验普通配置启动；每个贡献必须来自实际清单并满足包内Schema。
/// 配置只进入本次Child环境，不写日志/令牌或清单。旧插件不注入该环境变量。
/// # Errors
/// 声明/值/预算或启动失败时拒绝，不带回用户值。
pub async fn start_external_plugin_with_settings(
    root: impl AsRef<Path>,
    settings: &serde_json::Value,
) -> Result<ExternalPluginProcess, String> {
    let root = std::fs::canonicalize(root.as_ref()).map_err(|error| error.to_string())?;
    let manifest = hub_protocol::load_plugin_manifest(root.join("hub.plugin.toml"))
        .map_err(|error| error.to_string())?;
    let values = settings.as_object().ok_or("插件启动设置必须是对象")?;
    if values.len() != manifest.settings.len()
        || serde_json::to_vec(settings).map_or(true, |bytes| bytes.len() > 16_384)
    {
        return Err("插件启动设置声明或16KiB预算不符".into());
    }
    for contribution in &manifest.settings {
        let bytes = crate::ui_resource::read_package_file(&root, &contribution.schema, 65_536)
            .map_err(|_| "插件设置Schema无法安全读取")?;
        let schema = crate::plugin_settings::SettingsSchema::new(
            serde_json::from_slice(&bytes).map_err(|_| "插件设置Schema无效")?,
        )?;
        schema.validate(
            values
                .get(&contribution.id)
                .ok_or("插件启动设置缺少贡献值")?,
        )?;
    }
    let entry = resolve_entry(&root, &manifest.entry)?;
    let token = uuid::Uuid::new_v4().to_string();
    let implementations =
        serde_json::to_string(&manifest.implements).map_err(|error| error.to_string())?;
    let mut command = plugin_command(&manifest, &entry);
    command
        .current_dir(&root)
        .env_remove("HUB_PLUGIN_SETTINGS")
        .env("HUB_PLUGIN_TOKEN", &token)
        .env("HUB_PLUGIN_ID", &manifest.plugin.id)
        .env("HUB_PLUGIN_VERSION", &manifest.plugin.version)
        .env("HUB_PLUGIN_IMPLEMENTATIONS", implementations)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    if !manifest.settings.is_empty() {
        command.env(
            "HUB_PLUGIN_SETTINGS",
            serde_json::to_string(settings).map_err(|_| "插件设置编码失败")?,
        );
    }
    let mut child = command
        .spawn()
        .map_err(|error| format!("启动插件 {} 失败：{error}", manifest.plugin.id))?;
    if let Some(stderr) = child.stderr.take() {
        let plugin_id = manifest.plugin.id.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stderr).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                eprintln!("external plugin {plugin_id}: {line}");
            }
        });
    }
    let result = async {
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "外部插件 stdout 未建立".to_owned())?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| "外部插件 stdin 未建立".to_owned())?;
        let connection: Arc<dyn RpcConnection> =
            Arc::new(crate::transport_stdio::StdioConnection::new(
                stdout,
                stdin,
                crate::transport_stdio::DEFAULT_MAX_FRAME_BYTES,
            ));
        let session = timeout(
            Duration::from_secs(10),
            hub_core::accept_external_plugin(connection, &manifest, &token),
        )
        .await
        .map_err(|_| "外部插件握手超时".to_owned())??;
        timeout(Duration::from_secs(10), session.start())
            .await
            .map_err(|_| "外部插件 start 超时".to_owned())?
            .map_err(|error| error.message)?;
        Ok(Arc::new(session))
    }
    .await;
    match result {
        Ok(session) => Ok(ExternalPluginProcess {
            package_root: root,
            manifest,
            session,
            child,
        }),
        Err(error) => {
            let _ = child.start_kill();
            let _ = timeout(Duration::from_secs(3), child.wait()).await;
            Err(error)
        }
    }
}

fn resolve_entry(root: &Path, entry: &str) -> Result<PathBuf, String> {
    let relative = Path::new(entry);
    if relative.is_absolute()
        || relative.components().any(|component| {
            matches!(
                component,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return Err("hub.plugin.toml entry 必须是包内相对路径".into());
    }
    let requested = root.join(relative);
    let requested = if cfg!(windows) && !requested.is_file() {
        let with_exe = requested.with_extension("exe");
        if with_exe.is_file() {
            with_exe
        } else {
            requested
        }
    } else {
        requested
    };
    let entry = std::fs::canonicalize(requested).map_err(|error| error.to_string())?;
    if !entry.starts_with(root) || !entry.is_file() {
        return Err("hub.plugin.toml entry 必须是包内普通文件".into());
    }
    Ok(entry)
}

fn plugin_command(manifest: &PluginManifest, entry: &Path) -> Command {
    match manifest.effective_runtime() {
        PluginRuntimeKind::Python => {
            let mut command =
                Command::new(std::env::var_os("HUB_PYTHON").unwrap_or_else(|| "python".into()));
            command.arg(entry);
            command
        }
        PluginRuntimeKind::Node => {
            let mut command =
                Command::new(std::env::var_os("HUB_NODE").unwrap_or_else(|| "node".into()));
            command.arg(entry);
            command
        }
        PluginRuntimeKind::Exe | PluginRuntimeKind::Auto => Command::new(entry),
    }
}
