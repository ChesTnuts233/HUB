//! 受控系统动作；只接受已安装toolId，不向renderer提供任意路径/命令执行。
use crate::{BridgeError, DesktopBridge, validate_id};
use serde_json::{Value, json};
#[cfg(windows)]
use std::os::windows::{
    ffi::{OsStrExt, OsStringExt},
    process::CommandExt,
};
use std::{
    path::{Path, PathBuf},
    sync::atomic::Ordering,
};

#[cfg(windows)]
fn shell_directory(directory: &Path) -> PathBuf {
    // Explorer使用普通Win32路径；去掉canonicalize的扩展前缀但保留完整UTF-16。
    let value: Vec<u16> = directory.as_os_str().encode_wide().collect();
    let converted = if value.starts_with(&[92, 92, 63, 92, 85, 78, 67, 92]) {
        [vec![92, 92], value[8..].to_vec()].concat()
    } else if value.starts_with(&[92, 92, 63, 92]) {
        value[4..].to_vec()
    } else {
        value
    };
    PathBuf::from(std::ffi::OsString::from_wide(&converted))
}

pub(crate) trait FolderOpener: Send + Sync {
    fn open(&self, directory: &Path) -> Result<(), BridgeError>;
}
pub(crate) struct NativeFolderOpener;
struct ClosingReset {
    closing: std::sync::Arc<std::sync::atomic::AtomicBool>,
    committed: bool,
}
impl Drop for ClosingReset {
    fn drop(&mut self) {
        if !self.committed {
            self.closing.store(false, Ordering::Release);
        }
    }
}
impl FolderOpener for NativeFolderOpener {
    fn open(&self, directory: &Path) -> Result<(), BridgeError> {
        #[cfg(windows)]
        let mut command = {
            let system = std::env::var_os("SystemRoot")
                .ok_or_else(|| BridgeError::new("unavailable", "Windows系统目录不可用"))?;
            let system = PathBuf::from(system);
            if !system.is_absolute() {
                return Err(BridgeError::new(
                    "unavailable",
                    "Windows系统目录必须是绝对路径",
                ));
            }
            let mut command = std::process::Command::new(system.join("explorer.exe"));
            command.creation_flags(0x0800_0000);
            command.arg(shell_directory(directory));
            command
        };
        #[cfg(target_os = "macos")]
        let mut command = {
            let mut command = std::process::Command::new("/usr/bin/open");
            command.arg("--").arg(directory);
            command
        };
        #[cfg(any(windows, target_os = "macos"))]
        {
            // OS文件管理器由显式用户操作打开，不能因桌面退出把用户窗口杀掉；
            // 此线程只回收launcher句柄，不读取其输出或任何凭据。
            let mut child = command
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .map_err(|_| BridgeError::new("unavailable", "无法请求系统文件管理器打开目录"))?;
            std::thread::spawn(move || {
                let _ = child.wait();
            });
            Ok(())
        }
        #[cfg(not(any(windows, target_os = "macos")))]
        {
            let _ = directory;
            Err(BridgeError::new(
                "unavailable",
                "当前平台没有桌面目录打开适配",
            ))
        }
    }
}
fn reject_link(path: &Path, directory: bool) -> Result<(), BridgeError> {
    let info = std::fs::symlink_metadata(path)
        .map_err(|_| BridgeError::new("not_found", "已安装工具目录或清单不可读"))?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if info.file_attributes() & 0x400 != 0 {
            return Err(BridgeError::new("permission", "工具路径不能经过重解析点"));
        }
    }
    if info.file_type().is_symlink()
        || (directory && !info.is_dir())
        || (!directory && !info.is_file())
    {
        return Err(BridgeError::new(
            "permission",
            "工具路径必须是安装目录内普通文件或目录",
        ));
    }
    Ok(())
}
impl DesktopBridge {
    pub(crate) async fn installed_tool_root(
        &self,
        tool: &str,
    ) -> Result<(PathBuf, hub_protocol::ToolManifest), BridgeError> {
        validate_id(tool)?;
        let rows = self
            .provider()?
            .directory_query()
            .await
            .map_err(|_| BridgeError::new("storage_error", "已安装目录查询失败"))?;
        let row = rows
            .iter()
            .find(|row| row.tool_id == tool && row.current)
            .ok_or_else(|| BridgeError::new("not_found", "此工具没有当前安装版本"))?;
        validate_id(&row.version)?;
        let home = self
            .home
            .canonicalize()
            .map_err(|_| BridgeError::new("storage_error", "HUB目录不可读"))?;
        let tools = hub_plugins::tool_layout::releases_root(&home);
        let package = tools.join(tool);
        let version = package.join(&row.version);
        for directory in [&tools, &package, &version] {
            reject_link(directory, true)?;
        }
        let root = version
            .canonicalize()
            .map_err(|_| BridgeError::new("not_found", "安装版本目录不可读"))?;
        if !root.starts_with(&tools) {
            return Err(BridgeError::new("permission", "工具目录越出安装根"));
        }
        let manifest_path = root.join("hub.tool.toml");
        reject_link(&manifest_path, false)?;
        let manifest = hub_protocol::load_tool_manifest(manifest_path)
            .map_err(|_| BridgeError::new("invalid_response", "已安装工具清单无效"))?;
        if manifest.tool.id != tool || manifest.tool.version != row.version {
            return Err(BridgeError::new("conflict", "目录和安装清单身份不一致"));
        }
        Ok((root, manifest))
    }

    pub(crate) fn repo_tool_root(
        &self,
        tool: &str,
    ) -> Result<(PathBuf, hub_protocol::ToolManifest), BridgeError> {
        validate_id(tool)?;
        let home = self
            .home
            .canonicalize()
            .map_err(|_| BridgeError::new("storage_error", "HUB目录不可读"))?;
        let repos = hub_plugins::tool_layout::repos_root(&home);
        let repo = repos.join(tool);
        for directory in [&repos, &repo] {
            reject_link(directory, true)?;
        }
        let root = repo
            .canonicalize()
            .map_err(|_| BridgeError::new("not_found", "开发仓库目录不可读"))?;
        if !root.starts_with(&repos) {
            return Err(BridgeError::new("permission", "开发仓库目录越出受控根"));
        }
        let manifest_path = root.join("hub.tool.toml");
        reject_link(&manifest_path, false)?;
        let manifest = hub_protocol::load_tool_manifest(manifest_path)
            .map_err(|_| BridgeError::new("invalid_response", "开发仓库清单无效"))?;
        if manifest.tool.id != tool {
            return Err(BridgeError::new("conflict", "开发仓库目录与清单ID不一致"));
        }
        Ok((root, manifest))
    }

    pub(crate) async fn active_tool_root(
        &self,
        tool: &str,
    ) -> Result<
        (
            hub_plugins::tool_layout::RunSource,
            PathBuf,
            hub_protocol::ToolManifest,
        ),
        BridgeError,
    > {
        validate_id(tool)?;
        let preferred = if let Ok(provider) = self.provider() {
            provider.tool_run_source(tool).await.ok().flatten()
        } else {
            None
        };
        let release = self.installed_tool_root(tool).await.ok();
        let repo = self.repo_tool_root(tool).ok();
        let Some(effective) = hub_plugins::tool_layout::resolve_effective_run_source(
            preferred,
            release.is_some(),
            repo.is_some(),
        ) else {
            return Err(BridgeError::new(
                "not_found",
                "此工具既无当前发布版本也无托管开发仓库",
            ));
        };
        match effective {
            hub_plugins::tool_layout::RunSource::Release => {
                let (dir, manifest) = release.expect("release root verified");
                Ok((effective, dir, manifest))
            }
            hub_plugins::tool_layout::RunSource::Dev => {
                let (dir, manifest) = repo.expect("repo root verified");
                Ok((effective, dir, manifest))
            }
        }
    }

    pub(crate) async fn open_tool_folder(
        &self,
        tool: &str,
        folder: Option<crate::ToolFolderKind>,
    ) -> Result<Value, BridgeError> {
        let _read =
            tokio::time::timeout(std::time::Duration::from_secs(5), self.transactions.read())
                .await
                .map_err(|_| BridgeError::new("conflict", "工具事务尚未完成，请稍后打开目录"))?;
        self.check_closing()?;
        let (directory, version, folder_tag) = match folder {
            None => {
                let (dir, manifest) = self.installed_tool_root(tool).await?;
                (dir, manifest.tool.version, None)
            }
            Some(crate::ToolFolderKind::Release) => {
                let (dir, manifest) = self.installed_tool_root(tool).await?;
                (dir, manifest.tool.version, Some("release"))
            }
            Some(crate::ToolFolderKind::Repo) => {
                let (dir, manifest) = self.repo_tool_root(tool)?;
                (dir, manifest.tool.version, Some("repo"))
            }
            Some(kind @ (crate::ToolFolderKind::Userdata | crate::ToolFolderKind::Cache)) => {
                let (effective, _, manifest) = self.active_tool_root(tool).await?;
                let home = self
                    .home
                    .canonicalize()
                    .map_err(|_| BridgeError::new("storage_error", "HUB目录不可读"))?;
                let (userdata, cache, _) =
                    hub_plugins::tool_layout::ensure_tool_mode_dirs(&home, tool, effective)
                        .map_err(|_| {
                            BridgeError::new("storage_error", "无法准备工具数据或缓存目录")
                        })?;
                let target = if kind == crate::ToolFolderKind::Userdata {
                    userdata
                } else {
                    cache
                };
                (target, manifest.tool.version, Some(kind.as_str()))
            }
        };
        let opener = self.folder_opener.clone();
        tokio::task::spawn_blocking(move || opener.open(&directory))
            .await
            .map_err(|_| BridgeError::new("unavailable", "系统目录打开任务失败"))??;
        Ok(match folder_tag {
            None => json!({"kind":"folder-open-requested","toolId":tool,"version":version}),
            Some(tag) => {
                json!({"kind":"folder-open-requested","toolId":tool,"version":version,"folder":tag})
            }
        })
    }

    pub(crate) async fn set_tool_run_source(
        &self,
        tool: &str,
        run_source: hub_plugins::tool_layout::RunSource,
    ) -> Result<Value, BridgeError> {
        validate_id(tool)?;
        let fence =
            tokio::time::timeout(std::time::Duration::from_secs(5), self.transactions.write())
                .await
                .map_err(|_| BridgeError::new("conflict", "工具事务尚未完成"))?;
        self.check_closing()?;
        match run_source {
            hub_plugins::tool_layout::RunSource::Release => {
                let (_, manifest) = self.installed_tool_root(tool).await?;
                let _ = hub_plugins::tool_layout::sync_release_current_link(
                    &self.home,
                    tool,
                    &manifest.tool.version,
                );
            }
            hub_plugins::tool_layout::RunSource::Dev => {
                self.repo_tool_root(tool)?;
            }
        }
        let _ = hub_plugins::tool_layout::ensure_tool_mode_dirs(&self.home, tool, run_source);
        let _ = hub_plugins::tool_layout::sync_tool_shim(&self.home, tool);
        self.provider()?
            .set_tool_run_source(tool, run_source)
            .await
            .map_err(|_| BridgeError::new("storage_error", "保存工具运行源失败"))?;
        drop(fence);
        self.storage.invalidate();
        self.session.changed();
        Ok(json!({
            "kind": "tool-run-source-updated",
            "toolId": tool,
            "runSource": run_source.as_str(),
        }))
    }
    pub(crate) fn check_closing(&self) -> Result<(), BridgeError> {
        if self.closing.load(Ordering::Acquire) {
            return Err(BridgeError::new(
                "conflict",
                "桌面正在等待操作结束并退出，暂不接受新的写操作",
            ));
        }
        Ok(())
    }
    pub(crate) async fn request_exit(&self) -> Value {
        let ownership = self.daemon_info().await;
        let data = json!({"ownership":ownership["ownership"],"canStop":ownership["canStop"]});
        self.session.notify("app.exit-requested", data.clone());
        json!({"kind":"exit-confirmation","ownership":data["ownership"],"canStop":data["canStop"]})
    }
    pub(crate) async fn prepare_exit(&self, stop_owned: bool) -> Result<Value, BridgeError> {
        {
            // 与submit登记任务共用锁，不能接受了新任务却在exit的drain检查之后才登记。
            let _tasks = self
                .tasks
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if self.closing.swap(true, Ordering::AcqRel) {
                return Err(BridgeError::new("conflict", "退出操作已经进行中"));
            }
        }
        let mut reset = ClosingReset {
            closing: self.closing.clone(),
            committed: false,
        };
        let result = async {
            if stop_owned && self.daemon_info().await["canStop"] != true {
                return Err(BridgeError::new(
                    "permission",
                    "此HUB由其他实例管理，只能退出界面；请由服务所有者停止",
                ));
            }
            self.drain().await?;
            self.ui_manager.shutdown().await?;
            let _transaction =
                tokio::time::timeout(std::time::Duration::from_secs(5), self.transactions.write())
                    .await
                    .map_err(|_| {
                        BridgeError::new("conflict", "设置或目录操作尚未结束，请稍后退出")
                    })?;
            if stop_owned {
                self.stop_owned_daemon().await?;
            }
            Ok(json!({"kind":"exit-ready","stopOwned":stop_owned}))
        }
        .await;
        reset.committed = result.is_ok();
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Operation, UiEvent};
    use std::sync::{Arc, Mutex};
    #[cfg(windows)]
    #[test]
    fn explorer_argument_preserves_unicode_spaces_and_unc_paths() {
        let regular = PathBuf::from("D:/中文 空格/工具");
        let prefix = std::ffi::OsString::from_wide(&[92, 92, 63, 92]);
        let mut extended = prefix;
        extended.push(regular.as_os_str());
        assert_eq!(shell_directory(Path::new(&extended)), regular);
        let mut unc = vec![92, 92, 63, 92, 85, 78, 67, 92];
        unc.extend("server/share/中文".encode_utf16());
        let mut expected = vec![92, 92];
        expected.extend("server/share/中文".encode_utf16());
        assert_eq!(
            shell_directory(Path::new(&std::ffi::OsString::from_wide(&unc))).as_os_str(),
            std::ffi::OsString::from_wide(&expected)
        );
    }
    #[derive(Default)]
    struct RecordedFolders(Mutex<Vec<PathBuf>>);
    impl FolderOpener for RecordedFolders {
        fn open(&self, directory: &Path) -> Result<(), BridgeError> {
            self.0.lock().unwrap().push(directory.to_owned());
            Ok(())
        }
    }
    fn fixture() -> (DesktopBridge, Arc<Mutex<Vec<UiEvent>>>) {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("plan08 系统-{}", uuid::Uuid::new_v4()));
        let events = Arc::new(Mutex::new(Vec::new()));
        let captured = events.clone();
        let bridge = DesktopBridge::new(
            root.clone(),
            root.join("not-started-hub.exe"),
            Arc::new(move |event| captured.lock().unwrap().push(event)),
        );
        (bridge, events)
    }
    fn version(bridge: &DesktopBridge, number: &str, manifest_id: &str) -> PathBuf {
        let root = hub_plugins::tool_layout::release_version_dir(
            &bridge.home,
            "com.example.folder",
            number,
        );
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("hub.tool.toml"), format!("[tool]\nid='{manifest_id}'\nname='Folder'\nversion='{number}'\n[runtime]\nkind='exe'\nentry='provider.exe'\nmode='daemon'\n")).unwrap();
        std::fs::write(root.join("provider.exe"), b"test-only").unwrap();
        root
    }
    #[tokio::test]
    async fn folder_only_opens_registered_current_version_and_checks_manifest_identity() {
        let (mut bridge, events) = fixture();
        std::fs::create_dir_all(bridge.home.join("data")).unwrap();
        let old = version(&bridge, "1.0.0", "com.example.folder");
        let current = version(&bridge, "1.1.0", "com.example.folder");
        let provider = bridge.provider().unwrap();
        provider
            .record_install("com.example.folder", "1.0.0", None, true)
            .await
            .unwrap();
        provider
            .record_install("com.example.folder", "1.1.0", None, true)
            .await
            .unwrap();
        let folders = Arc::new(RecordedFolders::default());
        bridge.folder_opener = folders.clone();
        let result = bridge
            .execute_request(json!({"type":"tool.open-folder","toolId":"com.example.folder"}))
            .await
            .unwrap();
        assert_eq!(result["kind"], "folder-open-requested");
        assert_eq!(result["version"], "1.1.0");
        assert_eq!(
            *folders.0.lock().unwrap(),
            vec![current.canonicalize().unwrap()]
        );
        assert_ne!(old.canonicalize().unwrap(), current.canonicalize().unwrap());
        assert!(events.lock().unwrap().is_empty());
        version(&bridge, "1.1.0", "com.example.imposter");
        assert_eq!(
            bridge
                .open_tool_folder("com.example.folder", None)
                .await
                .unwrap_err()
                .code,
            "conflict"
        );
        assert_eq!(folders.0.lock().unwrap().len(), 1);
    }
    #[tokio::test]
    async fn folder_and_start_reject_paths_unknown_fields_and_non_uuid_requests() {
        let (bridge, _) = fixture();
        for request in [
            json!({"type":"tool.open-folder","toolId":"../outside"}),
            json!({"type":"tool.open-folder","toolId":"com.example.folder","path":"C:/outside"}),
            json!({"type":"tool.start","toolId":"com.example.folder"}),
            json!({"type":"tool.start","operationId":"not-uuid","toolId":"com.example.folder"}),
        ] {
            assert_eq!(
                bridge.execute_request(request).await.unwrap_err().code,
                "invalid_input"
            );
        }
        assert!(!bridge.home.exists());
        assert!(bridge.session.snapshot().3.is_empty());
    }
    #[tokio::test]
    async fn exit_request_is_only_confirmation_and_failed_owned_exit_restores_writes() {
        let (bridge, events) = fixture();
        let confirm = bridge.execute(Operation::AppRequestExit {}).await.unwrap();
        assert_eq!(confirm["kind"], "exit-confirmation");
        assert_eq!(confirm["canStop"], false);
        assert!(!bridge.closing.load(Ordering::Acquire));
        assert!(!bridge.home.exists());
        assert_eq!(events.lock().unwrap()[0].kind, "app.exit-requested");
        assert_eq!(
            bridge
                .execute(Operation::AppExit { stop_owned: true })
                .await
                .unwrap_err()
                .code,
            "permission"
        );
        bridge
            .execute_request(json!({"type":"settings.update","settings":{"logLevel":"warn"}}))
            .await
            .unwrap();
        assert_eq!(
            bridge
                .execute(Operation::AppExit { stop_owned: false })
                .await
                .unwrap()["kind"],
            "exit-ready"
        );
        assert!(bridge.closing.load(Ordering::Acquire));
        assert_eq!(
            bridge
                .execute_request(json!({"type":"settings.update","settings":{"logLevel":"debug"}}))
                .await
                .unwrap_err()
                .code,
            "conflict"
        );
        assert_eq!(
            bridge
                .execute(Operation::ToolStart {
                    operation_id: uuid::Uuid::new_v4().to_string(),
                    tool_id: "com.example.folder".into()
                })
                .await
                .unwrap_err()
                .code,
            "conflict"
        );
        // 等待退出时仍允许取消/日志查询，不能用退出写屏障卡死取消。
        assert_eq!(
            bridge
                .execute(Operation::CallCancel {
                    invocation_id: uuid::Uuid::new_v4().to_string()
                })
                .await
                .unwrap_err()
                .code,
            "not_found"
        );
        assert_eq!(bridge.session.snapshot().3.len(), 0);
    }
    #[tokio::test]
    async fn dropping_pending_exit_releases_closing_state_without_killing_tasks() {
        let (bridge, _) = fixture();
        let unfinished = tokio::spawn(std::future::pending());
        bridge
            .tasks
            .lock()
            .unwrap()
            .insert("controlled-task".into(), unfinished);
        let mut exiting = Box::pin(bridge.prepare_exit(false));
        tokio::select! {
            biased;
            _ = &mut exiting => panic!("controlled task still active"),
            () = tokio::task::yield_now() => {},
        }
        assert!(bridge.closing.load(Ordering::Acquire));
        drop(exiting);
        assert!(!bridge.closing.load(Ordering::Acquire));
        let task = bridge
            .tasks
            .lock()
            .unwrap()
            .remove("controlled-task")
            .unwrap();
        assert!(!task.is_finished());
        task.abort();
        assert!(task.await.unwrap_err().is_cancelled());
        bridge.check_closing().unwrap();
    }
    #[cfg(unix)]
    #[tokio::test]
    async fn folder_refuses_symlink_ancestor_inside_owned_fixture() {
        let (bridge, _) = fixture();
        std::fs::create_dir_all(bridge.home.join("data")).unwrap();
        let outside = bridge.home.join("outside-test-only");
        std::fs::create_dir_all(&outside).unwrap();
        std::os::unix::fs::symlink(&outside, bridge.home.join("releases")).unwrap();
        bridge
            .provider()
            .unwrap()
            .record_install("com.example.folder", "1.0.0", None, true)
            .await
            .unwrap();
        assert_eq!(
            bridge
                .installed_tool_root("com.example.folder")
                .await
                .unwrap_err()
                .code,
            "permission"
        );
    }
}
