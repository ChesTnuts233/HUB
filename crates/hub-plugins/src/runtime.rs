//! Python、Node 和可执行文件运行时基础。
use crate::transport_stdio::StdioTransport;
use crate::transport_tcp::ToolTokenRegistry;
use async_trait::async_trait;
use hub_core::{Plugin, PluginMetadata, Runtime};
use hub_protocol::{ErrorCode, RpcError, RunMode, RuntimeKind, RuntimeTransport, ToolManifest};
use std::{
    collections::{HashMap, hash_map::DefaultHasher},
    hash::{Hash, Hasher},
    path::{Component, Path, PathBuf},
    sync::Arc,
};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    process::{Child, Command},
    sync::Mutex,
};

fn executable_entry(entry: &Path, windows: bool) -> PathBuf {
    if windows && !entry.is_file() {
        let windows_entry = entry.with_extension("exe");
        if windows_entry.is_file() {
            return windows_entry;
        }
    }
    entry.to_owned()
}

/// 子进程日志行。
#[derive(Debug, Clone)]
pub struct ProcessLog {
    pub tool_id: String,
    pub stream: String,
    pub line: String,
}
struct InstalledTool {
    root: PathBuf,
    manifest: ToolManifest,
    run_source: crate::tool_layout::RunSource,
}
struct ChildRecord {
    meter: Option<crate::process_metrics::ProcessMeter>,
    child: Child,
    job: Option<ProcessJob>,
    token: String,
    process_group: Option<u32>,
    guardian: Option<Child>,
    last_used: tokio::time::Instant,
}

#[cfg(windows)]
type ProcessJob = win32job::Job;
#[cfg(not(windows))]
type ProcessJob = ();

#[cfg(windows)]
fn assign_process_job(child: &Child) -> std::io::Result<Option<ProcessJob>> {
    let mut limits = win32job::ExtendedLimitInfo::new();
    limits.limit_kill_on_job_close();
    let job = win32job::Job::create_with_limit_info(&limits)
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    let process_handle = child
        .raw_handle()
        .ok_or_else(|| std::io::Error::other("child process handle unavailable"))?;
    job.assign_process(process_handle as isize)
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    Ok(Some(job))
}

#[cfg(not(windows))]
fn assign_process_job(_child: &Child) -> std::io::Result<Option<ProcessJob>> {
    Ok(None)
}

/// 负责基于清单启动工具的通用子进程运行时。
pub struct ProcessRuntime {
    home: PathBuf,
    endpoint_file: PathBuf,
    uv: PathBuf,
    tools: Mutex<HashMap<String, InstalledTool>>,
    children: Arc<Mutex<HashMap<String, ChildRecord>>>,
    tool_tokens: Arc<ToolTokenRegistry>,
    active_calls: Mutex<HashMap<String, usize>>,
    idle_timeout: std::time::Duration,
    logs: tokio::sync::mpsc::UnboundedSender<ProcessLog>,
    log_receiver: Mutex<Option<tokio::sync::mpsc::UnboundedReceiver<ProcessLog>>>,
    stdio: Arc<StdioTransport>,
}
impl ProcessRuntime {
    /// 只观察本运行时持有的真实Child/Job，不启动工具或按任意PID查询。
    pub async fn resource_status(&self) -> hub_protocol::ManagedResourceStatus {
        let mut children = self.children.lock().await;
        let truncated = children.len() > crate::process_metrics::SAMPLE_LIMIT;
        let mut items = Vec::new();
        for record in children
            .values_mut()
            .take(crate::process_metrics::SAMPLE_LIMIT)
        {
            if let Some(meter) = &mut record.meter {
                items.push(meter.sample(&mut record.child, record.job.as_ref()));
            }
        }
        hub_protocol::ManagedResourceStatus {
            items,
            truncated,
            memory_supported: Some(cfg!(windows)),
        }
    }
    /// 创建运行时；uv 路径可以是随应用打包的可执行文件。
    #[must_use]
    pub fn new(
        home: impl Into<PathBuf>,
        endpoint_file: impl Into<PathBuf>,
        uv: impl Into<PathBuf>,
    ) -> Self {
        let (logs, log_receiver) = tokio::sync::mpsc::unbounded_channel();
        Self {
            home: home.into(),
            endpoint_file: endpoint_file.into(),
            uv: uv.into(),
            tools: Mutex::new(HashMap::new()),
            children: Arc::new(Mutex::new(HashMap::new())),
            tool_tokens: Arc::new(ToolTokenRegistry::default()),
            active_calls: Mutex::new(HashMap::new()),
            idle_timeout: std::time::Duration::from_secs(15 * 60),
            logs,
            log_receiver: Mutex::new(Some(log_receiver)),
            stdio: Arc::new(StdioTransport::default()),
        }
    }
    /// 取得供守护进程监听子进程 stdio 连接的传输适配器。
    #[must_use]
    pub fn stdio_transport(&self) -> Arc<StdioTransport> {
        self.stdio.clone()
    }
    /// 设置 daemon 工具的空闲回收时限。
    #[must_use]
    pub fn with_idle_timeout(mut self, timeout: std::time::Duration) -> Self {
        self.idle_timeout = timeout;
        self
    }

    /// 使用与 TCP transport 共享的 per-tool 令牌注册表。
    #[must_use]
    pub fn with_tool_tokens(mut self, tokens: Arc<ToolTokenRegistry>) -> Self {
        self.tool_tokens = tokens;
        self
    }
    /// 登记已经安装的工具目录（默认视为 `Release` 运行源）。
    pub async fn add_tool(&self, root: impl Into<PathBuf>, manifest: ToolManifest) {
        self.add_tool_with_source(root, manifest, crate::tool_layout::RunSource::Release)
            .await;
    }

    /// 登记工具目录及其显式运行源（`Release` 或 `Dev`），若运行根目录发生切换则终止旧空闲子进程。
    pub async fn add_tool_with_source(
        &self,
        root: impl Into<PathBuf>,
        manifest: ToolManifest,
        run_source: crate::tool_layout::RunSource,
    ) {
        let root = root.into();
        let tool_id = manifest.tool.id.clone();
        let changed = {
            let mut tools = self.tools.lock().await;
            let previous_differs = tools
                .get(&tool_id)
                .is_some_and(|prev| prev.root != root || prev.run_source != run_source);
            tools.insert(
                tool_id.clone(),
                InstalledTool {
                    root,
                    manifest,
                    run_source,
                },
            );
            previous_differs
        };
        if changed {
            self.stop_tool(&tool_id).await;
        }
    }

    /// 终止单个工具的托管子进程树（用于切换 `release`/`dev` 运行源后下次调用拉起新目录）。
    pub async fn stop_tool(&self, tool_id: &str) {
        if let Some(mut record) = self.children.lock().await.remove(tool_id) {
            terminate_process_tree(&mut record).await;
            self.tool_tokens.revoke(tool_id, &record.token).await;
        }
    }
    /// 取得子进程日志接收器（只能取一次）。
    pub async fn take_log_receiver(
        &self,
    ) -> Option<tokio::sync::mpsc::UnboundedReceiver<ProcessLog>> {
        self.log_receiver.lock().await.take()
    }
    /// 以清单依赖集合计算共享 Python 环境目录。
    #[must_use]
    pub fn python_environment_id(manifest: &ToolManifest) -> String {
        let mut dependencies = manifest.dependencies.python.clone();
        dependencies.sort();
        let mut hasher = DefaultHasher::new();
        manifest.runtime.python.hash(&mut hasher);
        dependencies.hash(&mut hasher);
        format!("{:016x}", hasher.finish())
    }
    fn validated_entry(root: &Path, manifest: &ToolManifest) -> Result<PathBuf, RpcError> {
        let relative = Path::new(&manifest.runtime.entry);
        if relative.is_absolute()
            || relative.components().any(|part| {
                matches!(
                    part,
                    Component::ParentDir | Component::RootDir | Component::Prefix(_)
                )
            })
        {
            return Err(RpcError::business(
                ErrorCode::ToolStartFailed,
                "runtime.entry must be a relative path inside the tool directory",
            ));
        }
        Ok(root.join(relative))
    }
    #[allow(clippy::too_many_lines)]
    async fn spawn(
        &self,
        tool_id: &str,
        tool: &InstalledTool,
    ) -> Result<
        (
            Child,
            Option<ProcessJob>,
            String,
            Option<u32>,
            Option<Child>,
        ),
        RpcError,
    > {
        let lexical_entry = Self::validated_entry(&tool.root, &tool.manifest)?;
        let lexical_entry = if tool.manifest.runtime.kind == RuntimeKind::Exe {
            executable_entry(&lexical_entry, cfg!(windows))
        } else {
            lexical_entry
        };
        let canonical_root = tokio::fs::canonicalize(&tool.root)
            .await
            .map_err(|e| RpcError::business(ErrorCode::ToolStartFailed, e.to_string()))?;
        let canonical_entry = tokio::fs::canonicalize(&lexical_entry).await.map_err(|e| {
            RpcError::business(
                ErrorCode::ToolStartFailed,
                format!(
                    "tool entry does not exist: {} ({e})",
                    lexical_entry.display()
                ),
            )
        })?;
        if !canonical_entry.starts_with(&canonical_root) {
            return Err(RpcError::business(
                ErrorCode::ToolStartFailed,
                "runtime.entry resolves outside the tool directory",
            ));
        }
        let (userdata_dir, cache_dir, temp_dir) =
            crate::tool_layout::ensure_tool_mode_dirs(&self.home, tool_id, tool.run_source)
                .map_err(|e| {
                    RpcError::business(
                        ErrorCode::ToolStartFailed,
                        format!("prepare tool data/cache directories failed: {e}"),
                    )
                })?;
        let endpoint_text = tokio::fs::read_to_string(&self.endpoint_file)
            .await
            .map_err(|e| {
                RpcError::business(
                    ErrorCode::ToolStartFailed,
                    format!("read HUB endpoint failed: {e}"),
                )
            })?;
        let endpoint: serde_json::Value = serde_json::from_str(&endpoint_text).map_err(|e| {
            RpcError::business(
                ErrorCode::ToolStartFailed,
                format!("invalid HUB endpoint file: {e}"),
            )
        })?;
        let address = format!(
            "{}:{}",
            endpoint["host"].as_str().unwrap_or("127.0.0.1"),
            endpoint["port"].as_u64().unwrap_or_default()
        );
        let token = self.tool_tokens.issue(tool_id).await;
        // 校验完边界后保留 lexical_entry（如 `releases/<id>/current/...`），使子进程看到的自身路径不带易失效版本号。
        let mut command = match tool.manifest.runtime.kind {
            RuntimeKind::Exe => Command::new(&lexical_entry),
            RuntimeKind::Node => {
                let mut command = Command::new("node");
                // Node 将无路径分隔符的相对入口当作模块名；显式使用包根目录相对路径，
                // 避免 Windows 盘符绝对路径解析问题，同时保持入口路径受上方校验保护。
                command.arg(Path::new(".").join(&tool.manifest.runtime.entry));
                command
            }
            RuntimeKind::Python => {
                let mut command = Command::new(&self.uv);
                command.arg("run").arg("--project").arg(&tool.root);
                if let Some(python) = &tool.manifest.runtime.python {
                    command.arg("--python").arg(python);
                }
                for dependency in &tool.manifest.dependencies.python {
                    command.arg("--with").arg(dependency);
                }
                command.env(
                    "UV_PROJECT_ENVIRONMENT",
                    crate::tool_layout::runtime_uv_envs_dir(&self.home)
                        .join(Self::python_environment_id(&tool.manifest)),
                );
                command.env(
                    "UV_CACHE_DIR",
                    crate::tool_layout::runtime_uv_cache_dir(&self.home),
                );
                command.arg(&lexical_entry);
                command
            }
            RuntimeKind::Dcc => {
                return Err(RpcError::business(
                    ErrorCode::ToolUnavailable,
                    "DCC runtime requires a confirmed host adapter",
                ));
            }
        };
        let use_stdio = tool.manifest.runtime.transport == Some(RuntimeTransport::Stdio);
        command
            .current_dir(&tool.root)
            .env("HUB_HOME", &self.home)
            .env("HUB_ENDPOINT", address)
            .env("HUB_TOKEN", &token)
            .env("HUB_TOOL_ID", tool_id)
            .env("HUB_TOOL_RUN_SOURCE", tool.run_source.as_str())
            .env("HUB_TOOL_DATA_DIR", &userdata_dir)
            .env("HUB_TOOL_CACHE_DIR", &cache_dir)
            .env(
                "HUB_TOOL_BIN",
                crate::tool_layout::shim_path(&self.home, tool_id),
            )
            .env("TMP", &temp_dir)
            .env("TEMP", &temp_dir)
            .env("TMPDIR", &temp_dir)
            .env("HUB_INVOCATION_ID", uuid::Uuid::new_v4().to_string())
            .stdin(if use_stdio {
                std::process::Stdio::piped()
            } else {
                std::process::Stdio::null()
            })
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .kill_on_drop(true);
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            command.as_std_mut().process_group(0);
        }
        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(error) => {
                self.tool_tokens.revoke(tool_id, &token).await;
                return Err(RpcError::business(
                    ErrorCode::ToolStartFailed,
                    format!("start tool process failed: {error}"),
                ));
            }
        };
        let process_group = {
            #[cfg(unix)]
            {
                child.id()
            }
            #[cfg(not(unix))]
            {
                None
            }
        };
        let job = match assign_process_job(&child) {
            Ok(job) => job,
            Err(error) => {
                let _ = child.start_kill();
                let _ = child.wait().await;
                self.tool_tokens.revoke(tool_id, &token).await;
                return Err(RpcError::business(
                    ErrorCode::ToolStartFailed,
                    format!("assign process to lifecycle job failed: {error}"),
                ));
            }
        };
        #[cfg(unix)]
        let guardian = match spawn_process_group_guardian(process_group.unwrap_or_default()) {
            Ok(guardian) => Some(guardian),
            Err(error) => {
                if let Some(group) = process_group {
                    let _ = kill_process_group(group).await;
                }
                let _ = child.start_kill();
                let _ = child.wait().await;
                self.tool_tokens.revoke(tool_id, &token).await;
                return Err(RpcError::business(
                    ErrorCode::ToolStartFailed,
                    format!("启动运行时进程组监护器失败：{error}"),
                ));
            }
        };
        #[cfg(not(unix))]
        let guardian = None;
        if use_stdio {
            let stdout = child.stdout.take().ok_or_else(|| {
                RpcError::business(
                    ErrorCode::ToolStartFailed,
                    "stdio child stdout is unavailable",
                )
            })?;
            let stdin = child.stdin.take().ok_or_else(|| {
                RpcError::business(
                    ErrorCode::ToolStartFailed,
                    "stdio child stdin is unavailable",
                )
            })?;
            self.stdio.attach(stdout, stdin);
        } else if let Some(stdout) = child.stdout.take() {
            let logs = self.logs.clone();
            let id = tool_id.to_owned();
            tokio::spawn(async move {
                let mut lines = BufReader::new(stdout).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    let _ = logs.send(ProcessLog {
                        tool_id: id.clone(),
                        stream: "stdout".into(),
                        line,
                    });
                }
            });
        }
        if let Some(stderr) = child.stderr.take() {
            let logs = self.logs.clone();
            let id = tool_id.to_owned();
            tokio::spawn(async move {
                let mut lines = BufReader::new(stderr).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    let _ = logs.send(ProcessLog {
                        tool_id: id.clone(),
                        stream: "stderr".into(),
                        line,
                    });
                }
            });
        }
        Ok((child, job, token, process_group, guardian))
    }
}

#[async_trait]
impl Plugin for ProcessRuntime {
    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            id: "runtime-process".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            dependencies: vec![],
        }
    }
    async fn stop(&self) -> Result<(), String> {
        self.active_calls.lock().await.clear();
        let mut children = self.children.lock().await;
        for (tool_id, mut record) in children.drain() {
            terminate_process_tree(&mut record).await;
            self.tool_tokens.revoke(&tool_id, &record.token).await;
        }
        Ok(())
    }
}
#[async_trait]
impl Runtime for ProcessRuntime {
    async fn ensure_running(&self, tool_id: &str) -> Result<(), RpcError> {
        let mut children = self.children.lock().await;
        let active = if let Some(record) = children.get_mut(tool_id) {
            record
                .child
                .try_wait()
                .map_err(|e| RpcError::business(ErrorCode::ToolCrashed, e.to_string()))?
                .is_none()
                && self
                    .tool_tokens
                    .accepts_tool_token(tool_id, &record.token)
                    .await
        } else {
            false
        };
        if active {
            if let Some(record) = children.get_mut(tool_id) {
                record.last_used = tokio::time::Instant::now();
            }
            return Ok(());
        }
        if let Some(mut record) = children.remove(tool_id) {
            terminate_process_tree(&mut record).await;
            self.tool_tokens.revoke(tool_id, &record.token).await;
        }
        let tools = self.tools.lock().await;
        let tool = tools.get(tool_id).ok_or_else(|| {
            RpcError::business(
                ErrorCode::ToolNotFound,
                format!("tool {tool_id} is not installed"),
            )
        })?;
        if tool.manifest.runtime.mode == RunMode::Attached {
            return Err(RpcError::business(
                ErrorCode::ToolUnavailable,
                format!("attached tool {tool_id} is not connected"),
            ));
        }
        let (child, job, token, process_group, guardian) = self.spawn(tool_id, tool).await?;
        let meter =
            crate::process_metrics::ProcessMeter::new(tool_id, &tool.manifest.tool.version, &child);
        children.insert(
            tool_id.to_owned(),
            ChildRecord {
                meter,
                child,
                job,
                token,
                process_group,
                guardian,
                last_used: tokio::time::Instant::now(),
            },
        );
        Ok(())
    }

    async fn before_invoke(&self, tool_id: &str) {
        *self
            .active_calls
            .lock()
            .await
            .entry(tool_id.to_owned())
            .or_default() += 1;
    }

    async fn after_invoke(&self, tool_id: &str) {
        let last_call = {
            let mut active_calls = self.active_calls.lock().await;
            match active_calls.get_mut(tool_id) {
                Some(active) if *active > 1 => {
                    *active -= 1;
                    false
                }
                Some(_) => {
                    active_calls.remove(tool_id);
                    true
                }
                None => true,
            }
        };
        if !last_call {
            return;
        }
        let mode = self
            .tools
            .lock()
            .await
            .get(tool_id)
            .map(|tool| tool.manifest.runtime.mode);
        let Some(mode) = mode else { return };
        if mode == RunMode::Oneshot {
            if let Some(mut record) = self.children.lock().await.remove(tool_id) {
                let _ = tokio::time::timeout(
                    std::time::Duration::from_millis(250),
                    record.child.wait(),
                )
                .await;
                terminate_process_tree(&mut record).await;
                self.tool_tokens.revoke(tool_id, &record.token).await;
            }
            return;
        }
        let timeout = self.idle_timeout;
        if let Some(record) = self.children.lock().await.get_mut(tool_id) {
            record.last_used = tokio::time::Instant::now();
        } else {
            return;
        }
        let children = self.children.clone();
        let tool_tokens = self.tool_tokens.clone();
        let tool_id = tool_id.to_owned();
        tokio::spawn(async move {
            tokio::time::sleep(timeout).await;
            let mut children = children.lock().await;
            let idle = children
                .get(&tool_id)
                .is_some_and(|record| record.last_used.elapsed() >= timeout);
            if idle {
                if let Some(mut record) = children.remove(&tool_id) {
                    terminate_process_tree(&mut record).await;
                    tool_tokens.revoke(&tool_id, &record.token).await;
                }
            }
        });
    }
}

/// 结束运行时创建的整个子进程树并回收根进程。
async fn terminate_process_tree(record: &mut ChildRecord) {
    let child = &mut record.child;
    if let Some(pid) = record.process_group.or_else(|| child.id()) {
        #[cfg(windows)]
        let terminated = if record.job.take().is_some() {
            true
        } else {
            tokio::process::Command::new("taskkill")
                .args(["/PID", &pid.to_string(), "/T", "/F"])
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .await
                .is_ok_and(|status| status.success())
        };
        #[cfg(unix)]
        let terminated = kill_process_group(pid).await;
        if !terminated {
            let _ = child.start_kill();
        }
    }
    let _ = child.wait().await;
    if let Some(mut guardian) = record.guardian.take() {
        if tokio::time::timeout(std::time::Duration::from_secs(2), guardian.wait())
            .await
            .is_err()
        {
            let _ = guardian.start_kill();
            let _ = guardian.wait().await;
        }
    }
}

#[cfg(unix)]
fn spawn_process_group_guardian(group_id: u32) -> std::io::Result<Child> {
    use std::os::unix::process::CommandExt;
    const SCRIPT: &str = "parent_pid=\"$1\"; group_id=\"$2\"; while kill -0 -\"$group_id\" 2>/dev/null; do if ! kill -0 \"$parent_pid\" 2>/dev/null || ! kill -0 \"$group_id\" 2>/dev/null; then kill -KILL -\"$group_id\" 2>/dev/null || true; break; fi; sleep 0.05; done";
    let mut command = Command::new("/bin/sh");
    command
        .arg("-c")
        .arg(SCRIPT)
        .arg("hub-process-group-guardian")
        .arg(std::process::id().to_string())
        .arg(group_id.to_string())
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true);
    command.as_std_mut().process_group(0);
    command.spawn()
}

#[cfg(unix)]
async fn kill_process_group(group_id: u32) -> bool {
    Command::new("kill")
        .args(["-KILL", &format!("-{group_id}")])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .await
        .is_ok_and(|status| status.success())
}

/// 从清单根目录解析并约束一个相对入口路径。
///
/// # Errors
/// 入口使用绝对路径、父目录遍历或平台前缀时拒绝该路径。
pub fn resolve_entry(root: &Path, entry: &str) -> Result<PathBuf, RpcError> {
    let path = Path::new(entry);
    if path.is_absolute()
        || path.components().any(|part| {
            matches!(
                part,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return Err(RpcError::business(
            ErrorCode::ToolStartFailed,
            "runtime.entry must stay inside the tool directory",
        ));
    }
    Ok(root.join(path))
}

#[cfg(test)]
mod tests {
    use super::*;
    use hub_protocol::{Dependencies, EventConfig, RunMode, RuntimeConfig, ToolInfo};
    #[test]
    fn entry_resolution_rejects_traversal_and_accepts_relative_path() {
        let root = Path::new("tools/example");
        assert_eq!(
            resolve_entry(root, "src/main.py").unwrap(),
            root.join("src/main.py")
        );
        assert_eq!(
            resolve_entry(root, "../escape").unwrap_err().code,
            ErrorCode::ToolStartFailed as i32
        );
        assert_eq!(
            resolve_entry(root, "C:/outside").unwrap_err().code,
            ErrorCode::ToolStartFailed as i32
        );
    }
    #[test]
    fn executable_entry_resolves_windows_suffix_when_present() {
        let root = std::env::temp_dir().join(format!("hub-exe-entry-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&root);
        let entry = root.join("tool");
        let windows_entry = entry.with_extension("exe");
        std::fs::write(&windows_entry, "fixture").unwrap();
        assert_eq!(executable_entry(&entry, true), windows_entry);
        assert_eq!(executable_entry(&entry, false), entry);
        std::fs::remove_file(windows_entry).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
    #[test]
    fn equivalent_python_dependency_sets_share_a_stable_environment_key() {
        let mut manifest = ToolManifest {
            tool: ToolInfo {
                id: "x.y".into(),
                name: "x".into(),
                version: "1.0.0".into(),
                description: String::new(),
                platforms: vec![],
                category: None,
                icon: None,
            },
            runtime: RuntimeConfig {
                kind: RuntimeKind::Python,
                entry: "main.py".into(),
                mode: RunMode::Oneshot,
                transport: None,
                python: Some("3.11".into()),
                host: None,
                host_versions: None,
                max_concurrency: None,
            },
            provides: vec![],
            requires: vec![],
            dependencies: Dependencies {
                python: vec!["numpy".into(), "pillow".into()],
                tools: vec![],
            },
            events: EventConfig::default(),
            ui: Vec::new(),
        };
        let first = ProcessRuntime::python_environment_id(&manifest);
        manifest.dependencies.python.reverse();
        assert_eq!(first, ProcessRuntime::python_environment_id(&manifest));
    }

    fn lifecycle_manifest(mode: RunMode) -> ToolManifest {
        ToolManifest {
            tool: ToolInfo {
                id: "com.example.lifecycle".into(),
                name: "lifecycle".into(),
                version: "1.0.0".into(),
                description: String::new(),
                platforms: vec![],
                category: None,
                icon: None,
            },
            runtime: RuntimeConfig {
                kind: RuntimeKind::Exe,
                entry: "child.exe".into(),
                mode,
                transport: None,
                python: None,
                host: None,
                host_versions: None,
                max_concurrency: None,
            },
            provides: vec![],
            requires: vec![],
            dependencies: Dependencies::default(),
            events: EventConfig::default(),
            ui: Vec::new(),
        }
    }

    #[test]
    fn lifecycle_child_fixture() {
        if std::env::var_os("HUB_RUNTIME_LIFECYCLE_CHILD").is_some() {
            loop {
                std::thread::sleep(std::time::Duration::from_secs(30));
            }
        }
    }

    fn fixture_child() -> Child {
        let mut command = Command::new(std::env::current_exe().unwrap());
        command
            .args([
                "--exact",
                "runtime::tests::lifecycle_child_fixture",
                "--nocapture",
            ])
            .env("HUB_RUNTIME_LIFECYCLE_CHILD", "1")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        command.spawn().unwrap()
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn closing_job_object_terminates_child_process() {
        let mut child = fixture_child();
        let job = assign_process_job(&child).unwrap().unwrap();
        drop(job);
        let _status = tokio::time::timeout(std::time::Duration::from_secs(5), child.wait())
            .await
            .expect("job close should terminate the child")
            .unwrap();
        assert!(child.try_wait().unwrap().is_some());
    }

    #[tokio::test]
    async fn oneshot_process_is_removed_and_stopped_after_invocation() {
        let runtime = ProcessRuntime::new(".", "missing-endpoint", "uv");
        runtime
            .add_tool(".", lifecycle_manifest(RunMode::Oneshot))
            .await;
        runtime.children.lock().await.insert(
            "com.example.lifecycle".into(),
            ChildRecord {
                meter: None,
                child: fixture_child(),
                job: None,
                token: "test-token".into(),
                process_group: None,
                guardian: None,
                last_used: tokio::time::Instant::now(),
            },
        );
        runtime.after_invoke("com.example.lifecycle").await;
        assert!(runtime.children.lock().await.is_empty());
    }

    #[tokio::test]
    async fn daemon_process_is_reaped_after_idle_timeout() {
        let runtime = ProcessRuntime::new(".", "missing-endpoint", "uv")
            .with_idle_timeout(std::time::Duration::from_millis(30));
        runtime
            .add_tool(".", lifecycle_manifest(RunMode::Daemon))
            .await;
        runtime.children.lock().await.insert(
            "com.example.lifecycle".into(),
            ChildRecord {
                meter: None,
                child: fixture_child(),
                job: None,
                token: "test-token".into(),
                process_group: None,
                guardian: None,
                last_used: tokio::time::Instant::now(),
            },
        );
        runtime.after_invoke("com.example.lifecycle").await;
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        assert!(runtime.children.lock().await.is_empty());
    }
}
