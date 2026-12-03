//! 从已登记current owner确定包根；URI绝不提供本机路径。
use crate::{BridgeError, ui_api::UiMountRequest};
use hub_plugins::{data_local::SqliteDataProvider, ui_resource::read_package_file};
use hub_protocol::UiOwnerKind;
use std::path::{Path, PathBuf};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, OnceLock},
    time::Duration,
};
struct IoPool {
    permits: Arc<tokio::sync::Semaphore>,
    tasks: Mutex<HashMap<String, tokio::task::JoinHandle<()>>>,
}
fn pool() -> &'static IoPool {
    static POOL: OnceLock<IoPool> = OnceLock::new();
    POOL.get_or_init(|| IoPool {
        permits: Arc::new(tokio::sync::Semaphore::new(8)),
        tasks: Mutex::default(),
    })
}
pub(crate) async fn blocking<T: Send + 'static>(
    job: impl FnOnce() -> Result<T, BridgeError> + Send + 'static,
) -> Result<T, BridgeError> {
    let permit = pool()
        .permits
        .clone()
        .try_acquire_owned()
        .map_err(|_| BridgeError::new("unavailable", "工具界面资源读取容量已满"))?;
    let id = uuid::Uuid::new_v4().to_string();
    let (sender, receiver) = tokio::sync::oneshot::channel();
    let task = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let _ = sender.send(job());
    });
    {
        let mut tasks = pool()
            .tasks
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        tasks.retain(|_, task| !task.is_finished());
        tasks.insert(id.clone(), task);
    }
    let result = tokio::time::timeout(Duration::from_secs(2), receiver)
        .await
        .map_err(|_| BridgeError::new("timeout", "工具界面资源读取超时，保留实际读取任务"))?
        .map_err(|_| denied())?;
    let task = pool()
        .tasks
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .remove(&id);
    if let Some(task) = task {
        task.await.map_err(|_| denied())?;
    }
    result
}
pub(crate) async fn drain(budget: Duration) -> Result<(), BridgeError> {
    // 未结束OS读取保留JoinHandle及permit；超时不能假称可安全退出。
    let permit = tokio::time::timeout(budget, pool().permits.acquire_many(8))
        .await
        .map_err(|_| BridgeError::new("timeout", "工具界面资源读取尚未结束，保留任务"))?
        .map_err(|_| denied())?;
    pool()
        .tasks
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .retain(|_, task| !task.is_finished());
    drop(permit);
    Ok(())
}
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Package {
    pub kind: hub_protocol::UiContributionKind,
    pub tool_context: Option<hub_protocol::UiToolContext>,
    pub root: PathBuf,
    pub version: String,
    pub manifest: Vec<u8>,
    pub entry: String,
}
fn denied() -> BridgeError {
    BridgeError::new("permission", "工具界面安装归属或版本已改变")
}
async fn validate_context(
    provider: &SqliteDataProvider,
    request: &UiMountRequest,
) -> Result<(), BridgeError> {
    if request.contribution_kind == hub_protocol::UiContributionKind::ToolAction {
        let context = request.tool_context.as_ref().ok_or_else(denied)?;
        crate::validate_id(&context.tool_id)?;
        if context.version.is_empty() || context.version.len() > 128 {
            return Err(denied());
        }
        if provider
            .current_versions()
            .await
            .map_err(|_| denied())?
            .get(&context.tool_id)
            != Some(&context.version)
        {
            return Err(denied());
        }
    } else if request.tool_context.is_some() {
        return Err(denied());
    }
    if request.contribution_kind != hub_protocol::UiContributionKind::Panel
        && request.owner_version.is_none()
    {
        return Err(denied());
    }
    Ok(())
}
pub(crate) async fn package(home: &Path, request: &UiMountRequest) -> Result<Package, BridgeError> {
    let database = home.join("data/hub.sqlite3");
    if !database.is_file() {
        return Err(denied());
    }
    let provider = SqliteDataProvider::open(database).map_err(|_| denied())?;
    validate_context(&provider, request).await?;
    let (root, version, filename) = match request.owner.kind {
        UiOwnerKind::Tool => {
            let versions = provider.current_versions().await.map_err(|_| denied())?;
            let version = versions.get(&request.owner.id).ok_or_else(denied)?.clone();
            crate::validate_id(&version)?;
            (
                hub_plugins::tool_layout::release_version_dir(home, &request.owner.id, &version),
                version,
                "hub.tool.toml",
            )
        }
        UiOwnerKind::Plugin => {
            let (desired, state) = provider
                .plugin_state(&request.owner.id)
                .await
                .map_err(|_| denied())?
                .ok_or_else(denied)?;
            let config = hub_cli::config::DaemonConfig::load(home).map_err(|_| denied())?;
            if !config.effective(&request.owner.id, desired) || state["runtime_state"] != "running"
            {
                return Err(denied());
            }
            (
                PathBuf::from(state["path"].as_str().ok_or_else(denied)?),
                state["version"].as_str().ok_or_else(denied)?.to_owned(),
                "hub.plugin.toml",
            )
        }
    };
    if request
        .owner_version
        .as_ref()
        .is_some_and(|expected| expected != &version)
    {
        return Err(denied());
    }
    let contribution_kind = request.contribution_kind;
    let tool_context = request.tool_context.clone();
    let read_root = root.clone();
    let kind = request.owner.kind;
    let id = request.owner.id.clone();
    let expected_version = version.clone();
    let contribution = request.contribution_id.clone();
    blocking(move || {
        let bytes = read_package_file(&read_root, filename, 256 * 1024).map_err(|_| denied())?;
        let source = std::str::from_utf8(&bytes).map_err(|_| denied())?;
        let ui = match kind {
            UiOwnerKind::Tool => {
                let manifest: hub_protocol::ToolManifest =
                    toml::from_str(source).map_err(|_| denied())?;
                if manifest.tool.id != id || manifest.tool.version != expected_version {
                    return Err(denied());
                }
                manifest.ui
            }
            UiOwnerKind::Plugin => {
                let manifest: hub_protocol::PluginManifest =
                    toml::from_str(source).map_err(|_| denied())?;
                if manifest.plugin.id != id || manifest.plugin.version != expected_version {
                    return Err(denied());
                }
                manifest.ui
            }
        };
        let entry = ui
            .into_iter()
            .find(|ui| {
                ui.id == contribution
                    && hub_protocol::UiContributionKind::try_from(ui.kind.as_str()).ok()
                        == Some(contribution_kind)
            })
            .ok_or_else(denied)?
            .entry;
        Ok(Package {
            kind: contribution_kind,
            tool_context,
            root,
            version,
            manifest: bytes,
            entry,
        })
    })
    .await
}
