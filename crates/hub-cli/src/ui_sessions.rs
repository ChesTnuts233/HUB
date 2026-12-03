//! 本地管理会话发行单frame受限caller；独立临时回环监听不进入tool token registry。
mod contributions;
use crate::{config::DaemonConfig, daemon_plugins::RunningPluginIdentities};
use hub_core::{HubCore, PeerDefinition, RpcConnection, serve_peer};
use hub_plugins::{
    data_local::SqliteDataProvider,
    transport_tcp::{TcpConnection, authenticate},
    ui_connection::{UiLeaseCheck, UiLeaseConnection},
    ui_resource::read_package_file,
};
use hub_protocol::{
    AdminUiMountParams, AdminUiMountResult, AdminUiUnmountParams, ErrorCode, PluginManifest,
    ProtocolVersion, RpcError, ToolManifest, UiOwnerKind,
};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};
use tokio::{
    net::TcpListener,
    sync::{Mutex, oneshot},
    task::JoinHandle,
};
use tokio_util::sync::CancellationToken;

#[derive(Clone, PartialEq, Eq)]
struct OwnerView {
    root: PathBuf,
    version: String,
    entry: String,
    manifest: Vec<u8>,
    scope: Vec<String>,
    runtime_session: Option<String>,
    kind: hub_protocol::UiContributionKind,
    tool_context: Option<hub_protocol::UiToolContext>,
}
/// 可信宿主启动时装配的工具版本，以及由插件实际进程维护的身份注册表。
pub struct UiRuntimeOwners {
    pub tools: HashMap<String, String>,
    pub plugins: RunningPluginIdentities,
}

#[cfg(all(test, windows))]
mod tests {
    mod contribution_kinds;
    use super::*;
    use hub_protocol::{HelloParams, Message, Request, RequestId, UiOwner, method};
    struct Fixture {
        service: Arc<UiSessions>,
        core: Arc<HubCore>,
        parent: tokio::net::TcpStream,
        parent_task: JoinHandle<Result<(), String>>,
        root: PathBuf,
    }
    async fn fixture() -> Fixture {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("ui-issuer-{}", uuid::Uuid::new_v4()));
        let package = root.join("releases/com.example.panel/1.0.0");
        std::fs::create_dir_all(package.join("ui")).unwrap();
        std::fs::create_dir_all(root.join("data")).unwrap();
        std::fs::write(package.join("ui/index.html"), "<h1>trusted package</h1>").unwrap();
        std::fs::write(package.join("input.json"), "{}").unwrap();
        std::fs::write(package.join("output.json"), "{}").unwrap();
        std::fs::write(package.join("hub.tool.toml"),"[tool]\nid='com.example.panel'\nname='Panel'\nversion='1.0.0'\n[runtime]\nkind='exe'\nentry='provider.exe'\nmode='daemon'\n[[provides]]\nname='echo'\ninput='input.json'\noutput='output.json'\n[[ui]]\nid='main'\nkind='panel'\ntitle='Panel'\nentry='ui/index.html'\n").unwrap();
        let root = root.canonicalize().unwrap();
        let provider = Arc::new(SqliteDataProvider::open(root.join("data/hub.sqlite3")).unwrap());
        provider
            .record_install("com.example.panel", "1.0.0", None, true)
            .await
            .unwrap();
        let core = Arc::new(HubCore::default());
        let definition = PeerDefinition::load(package.join("hub.tool.toml")).unwrap();
        core.add_installed_capabilities(definition.capabilities)
            .await;
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let parent = tokio::net::TcpStream::connect(listener.local_addr().unwrap())
            .await
            .unwrap();
        let (stream, _) = listener.accept().await.unwrap();
        let mut events = core.subscribe();
        let parent_task = tokio::spawn(serve_peer(
            core.clone(),
            Arc::new(TcpConnection::new(stream, 512 * 1024)),
            "parent".into(),
            PeerDefinition::caller("com.hub.cli", HashSet::new()),
            None,
        ));
        tokio::time::timeout(Duration::from_secs(2), async {
            loop {
                if let hub_core::CoreEvent::SessionConnected { session_id, .. } =
                    events.recv().await.unwrap()
                {
                    if session_id == "parent" {
                        break;
                    }
                }
            }
        })
        .await
        .unwrap();
        let service = UiSessions::new(
            root.clone(),
            provider,
            DaemonConfig::default(),
            core.clone(),
            UiRuntimeOwners {
                tools: HashMap::from([("com.example.panel".into(), "1.0.0".into())]),
                plugins: Arc::default(),
            },
            CancellationToken::new(),
        );
        Fixture {
            service,
            core,
            parent,
            parent_task,
            root,
        }
    }
    fn mount() -> AdminUiMountParams {
        AdminUiMountParams {
            contribution_kind: hub_protocol::UiContributionKind::Panel,
            owner_version: None,
            tool_context: None,
            owner: UiOwner {
                kind: UiOwnerKind::Tool,
                id: "com.example.panel".into(),
            },
            contribution_id: "main".into(),
            frame_id: uuid::Uuid::new_v4().to_string(),
        }
    }
    #[tokio::test]
    async fn panel_descriptors_are_read_only_current_and_never_issue_a_lease() {
        let f = fixture().await;
        let descriptors = f.service.panel_descriptors().await.unwrap();
        assert_eq!(descriptors.len(), 1);
        let item = &descriptors[0];
        assert_eq!(item.owner.kind, UiOwnerKind::Tool);
        assert_eq!(item.owner.id, "com.example.panel");
        assert_eq!(item.owner_version, "1.0.0");
        assert_eq!(item.contribution_id, "main");
        let public = serde_json::to_value(&descriptors).unwrap();
        assert_eq!(public[0].as_object().unwrap().len(), 4);
        assert!(f.service.leases.lock().await.is_empty());
        f.service
            .provider
            .record_install("com.example.panel", "1.1.0", None, true)
            .await
            .unwrap();
        assert!(
            f.service.panel_descriptors().await.unwrap().is_empty(),
            "新current尚未被本daemon装配，不广告旧面板"
        );
        f.service
            .provider
            .record_install("com.example.panel", "1.0.0", None, true)
            .await
            .unwrap();
        assert_eq!(f.service.panel_descriptors().await.unwrap().len(), 1);
        f.service
            .provider
            .remove_install("com.example.panel", None)
            .await
            .unwrap();
        assert!(f.service.panel_descriptors().await.unwrap().is_empty());
        finish(f).await;
    }

    #[tokio::test]
    async fn plugin_descriptors_require_running_identity_and_reject_same_version_source_drift() {
        let f = fixture().await;
        let root = f.root.join("plugin");
        std::fs::create_dir_all(&root).unwrap();
        let source = "runtime='exe'\nentry='plugin.exe'\n[plugin]\nid='com.example.contributor'\nname='Contributor'\nversion='1.0.0'\n[[implements]]\nextension='ui'\nid='ui'\n[[ui]]\nid='panel'\nkind='panel'\ntitle='Plugin panel'\nentry='index.html'\n";
        std::fs::write(root.join("hub.plugin.toml"), source).unwrap();
        let manifest: hub_protocol::PluginManifest = toml::from_str(source).unwrap();
        f.service
            .provider
            .set_plugin_state(
                "com.example.contributor",
                true,
                &serde_json::json!({"path":root,"version":"1.0.0","runtime_state":"running"}),
            )
            .await
            .unwrap();
        assert_eq!(
            f.service.panel_descriptors().await.unwrap().len(),
            1,
            "仅DB声称running不够"
        );
        f.service.running_plugins.write().await.insert(
            "com.example.contributor".into(),
            crate::daemon_plugins::RunningPluginIdentity {
                root: root.clone(),
                version: "1.0.0".into(),
                descriptor: serde_json::to_vec(&manifest).unwrap(),
                session_id: "unit-running-session".into(),
            },
        );
        assert_eq!(f.service.panel_descriptors().await.unwrap().len(), 2);
        std::fs::write(
            root.join("hub.plugin.toml"),
            format!("{source}\n[[requires]]\ncapability='com.example.other.echo'\nversion='*'\n"),
        )
        .unwrap();
        assert_eq!(
            f.service.panel_descriptors().await.unwrap().len(),
            1,
            "同版本requires变更也不借旧running身份广告"
        );
        std::fs::write(root.join("hub.plugin.toml"), source).unwrap();
        f.service
            .provider
            .set_plugin_state(
                "com.example.contributor",
                false,
                &serde_json::json!({"path":root,"version":"1.0.0","runtime_state":"running"}),
            )
            .await
            .unwrap();
        assert_eq!(f.service.panel_descriptors().await.unwrap().len(), 1);
        assert!(f.service.leases.lock().await.is_empty());
        finish(f).await;
    }
    async fn handshake(ticket: &AdminUiMountResult, token: &str) -> (TcpConnection, Message) {
        let stream = tokio::net::TcpStream::connect((ticket.host.as_str(), ticket.port))
            .await
            .unwrap();
        let connection = TcpConnection::new(stream, 512 * 1024);
        connection
            .send(Message::Request(Request::new(
                method::HELLO,
                serde_json::to_value(HelloParams {
                    token: token.into(),
                    tool_id: ticket.caller_id.clone(),
                    version: ProtocolVersion::new(1, 0),
                })
                .unwrap(),
                RequestId::Number(1),
            )))
            .await
            .unwrap();
        let reply = tokio::time::timeout(Duration::from_secs(2), connection.receive())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        (connection, reply)
    }
    async fn finish(f: Fixture) {
        f.service.shutdown().await.unwrap();
        drop(f.parent);
        tokio::time::timeout(Duration::from_secs(2), f.parent_task)
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        assert!(f.core.sessions().await.is_empty());
        assert!(f.service.leases.lock().await.is_empty());
    }
    #[tokio::test]
    async fn real_issued_socket_is_scoped_single_use_and_revoke_is_frame_and_parent_bound() {
        let f = fixture().await;
        let params = mount();
        let ticket = f.service.issue("parent", params.clone()).await.unwrap();
        assert!(!format!("{ticket:?}").contains(&ticket.token));
        assert_eq!(ticket.allowed_capabilities, ["com.example.panel.echo"]);
        assert!(f.service.issue("parent", params.clone()).await.is_err());
        let (connection, hello) = handshake(&ticket, &ticket.token).await;
        assert!(matches!(hello, Message::Response(_)));
        connection
            .send(Message::Request(Request::new(
                method::CATALOG_LIST,
                serde_json::json!({}),
                RequestId::String(uuid::Uuid::new_v4().to_string()),
            )))
            .await
            .unwrap();
        let Message::Response(catalog) = connection.receive().await.unwrap().unwrap() else {
            panic!("scoped catalog")
        };
        assert_eq!(catalog.result["items"].as_array().unwrap().len(), 1);
        let request = AdminUiUnmountParams {
            context_id: ticket.context_id.clone(),
            frame_id: params.frame_id.clone(),
        };
        assert!(f.service.revoke("other-parent", &request).await.is_err());
        assert!(
            f.service
                .revoke(
                    "parent",
                    &AdminUiUnmountParams {
                        context_id: ticket.context_id.clone(),
                        frame_id: uuid::Uuid::new_v4().to_string()
                    }
                )
                .await
                .is_err()
        );
        f.service.revoke("parent", &request).await.unwrap();
        assert!(f.service.validate(&ticket.context_id).await.is_err());
        assert!(
            tokio::time::timeout(Duration::from_secs(2), connection.receive())
                .await
                .unwrap()
                .unwrap()
                .is_none()
        );
        assert!(
            tokio::net::TcpStream::connect((ticket.host.as_str(), ticket.port))
                .await
                .is_err(),
            "单次listener不能复用旧票据"
        );
        finish(f).await;
    }
    #[tokio::test]
    async fn wrong_token_manifest_drift_uninstall_and_parent_disconnect_revoke() {
        let f = fixture().await;
        let bad = f.service.issue("parent", mount()).await.unwrap();
        let (_, reply) = handshake(&bad, "not-a-tool-or-management-token").await;
        assert!(
            matches!(reply,Message::Error(ref error) if error.error.code==ErrorCode::PermissionDenied as i32)
        );
        let ticket = f.service.issue("parent", mount()).await.unwrap();
        std::fs::write(
            f.root
                .join("releases/com.example.panel/1.0.0/hub.tool.toml"),
            "invalid replacement",
        )
        .unwrap();
        assert!(f.service.validate(&ticket.context_id).await.is_err());
        assert!(
            f.service.leases.lock().await[&ticket.context_id]
                .stop
                .is_cancelled()
        );
        finish(f).await;
        let f = fixture().await;
        let ticket = f.service.issue("parent", mount()).await.unwrap();
        f.service
            .provider
            .remove_install("com.example.panel", None)
            .await
            .unwrap();
        assert!(f.service.validate(&ticket.context_id).await.is_err());
        finish(f).await;
        let f = fixture().await;
        let ticket = f.service.issue("parent", mount()).await.unwrap();
        f.core.disconnect_tool("parent").await;
        assert!(f.service.validate(&ticket.context_id).await.is_err());
        finish(f).await;
    }
    #[tokio::test]
    async fn context_budget_and_absent_or_stale_owner_never_issue_permissions() {
        let f = fixture().await;
        let mut absent = mount();
        absent.contribution_id = "not-installed".into();
        assert!(f.service.issue("parent", absent).await.is_err());
        assert!(
            f.service
                .issue("unregistered-parent", mount())
                .await
                .is_err()
        );
        for _ in 0..32 {
            f.service.issue("parent", mount()).await.unwrap();
        }
        assert_eq!(
            f.service.issue("parent", mount()).await.unwrap_err().code,
            ErrorCode::ToolUnavailable as i32
        );
        finish(f).await;
    }
}
struct Lease {
    parent: String,
    params: AdminUiMountParams,
    view: OwnerView,
    stop: CancellationToken,
    task: JoinHandle<()>,
}
pub struct UiSessions {
    home: PathBuf,
    provider: Arc<SqliteDataProvider>,
    config: DaemonConfig,
    core: Arc<HubCore>,
    runtime_versions: HashMap<String, String>,
    running_plugins: RunningPluginIdentities,
    stop: CancellationToken,
    leases: Mutex<HashMap<String, Lease>>,
}
fn denied() -> RpcError {
    RpcError::business(
        ErrorCode::PermissionDenied,
        "UI owner, contribution or session is no longer authorized",
    )
}
fn unavailable() -> RpcError {
    RpcError::business(ErrorCode::ToolUnavailable, "UI session service unavailable")
}
fn canonical_uuid(value: &str) -> bool {
    uuid::Uuid::parse_str(value)
        .is_ok_and(|id| id.get_version_num() == 4 && id.to_string() == value)
}
fn identifier(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
}
type OwnerManifest = (
    PathBuf,
    String,
    Vec<u8>,
    Vec<hub_protocol::UiContribution>,
    Vec<hub_protocol::RequiredCapability>,
    HashSet<String>,
    Option<String>,
);
struct ListenerBinding {
    id: String,
    listener: TcpListener,
    token: String,
    definition: PeerDefinition,
    stop: CancellationToken,
}
impl UiSessions {
    #[must_use]
    pub fn new(
        home: PathBuf,
        provider: Arc<SqliteDataProvider>,
        config: DaemonConfig,
        core: Arc<HubCore>,
        runtime: UiRuntimeOwners,
        stop: CancellationToken,
    ) -> Arc<Self> {
        Arc::new(Self {
            home,
            provider,
            config,
            core,
            runtime_versions: runtime.tools,
            running_plugins: runtime.plugins,
            stop,
            leases: Mutex::new(HashMap::new()),
        })
    }
    async fn owner_manifest(
        &self,
        params: &AdminUiMountParams,
        versions: &HashMap<String, String>,
    ) -> Result<OwnerManifest, RpcError> {
        Ok(match params.owner.kind {
            UiOwnerKind::Tool => {
                let version = versions.get(&params.owner.id).ok_or_else(denied)?;
                if self.runtime_versions.get(&params.owner.id) != Some(version) {
                    return Err(denied());
                }
                let root = hub_plugins::tool_layout::release_version_dir(
                    &self.home,
                    &params.owner.id,
                    version,
                );
                let raw =
                    read_package_file(&root, "hub.tool.toml", 256 * 1024).map_err(|_| denied())?;
                let manifest: ToolManifest =
                    toml::from_str(std::str::from_utf8(&raw).map_err(|_| denied())?)
                        .map_err(|_| denied())?;
                hub_protocol::validate_tool_manifest(root.join("hub.tool.toml"), &manifest)
                    .map_err(|_| denied())?;
                if manifest.tool.id != params.owner.id || manifest.tool.version != *version {
                    return Err(denied());
                }
                let own = manifest
                    .provides
                    .iter()
                    .map(|item| format!("{}.{}", manifest.tool.id, item.name))
                    .collect::<HashSet<_>>();
                (
                    root,
                    version.clone(),
                    raw,
                    manifest.ui,
                    manifest.requires,
                    own,
                    None,
                )
            }
            UiOwnerKind::Plugin => {
                // 仅查询既有SQLite登记，不在授权读取中导入/修改legacy记录。
                let records = self
                    .provider
                    .plugin_states()
                    .await
                    .map_err(|_| unavailable())?;
                let (_, enabled, state) = records
                    .iter()
                    .find(|(id, _, _)| id == &params.owner.id)
                    .ok_or_else(denied)?;
                if !self.config.effective(&params.owner.id, *enabled)
                    || state["runtime_state"] != "running"
                {
                    return Err(denied());
                }
                let root = PathBuf::from(state["path"].as_str().ok_or_else(denied)?);
                let running = self
                    .running_plugins
                    .read()
                    .await
                    .get(&params.owner.id)
                    .cloned()
                    .ok_or_else(denied)?;
                if root != running.root
                    || state["version"].as_str() != Some(running.version.as_str())
                {
                    return Err(denied());
                }
                let raw = read_package_file(&root, "hub.plugin.toml", 256 * 1024)
                    .map_err(|_| denied())?;
                let manifest: PluginManifest =
                    toml::from_str(std::str::from_utf8(&raw).map_err(|_| denied())?)
                        .map_err(|_| denied())?;
                hub_protocol::validate_plugin_manifest(root.join("hub.plugin.toml"), &manifest)
                    .map_err(|_| denied())?;
                if manifest.plugin.id != params.owner.id
                    || manifest.plugin.version != running.version
                    || serde_json::to_vec(&manifest).map_err(|_| denied())? != running.descriptor
                {
                    return Err(denied());
                }
                (
                    root,
                    manifest.plugin.version,
                    raw,
                    manifest.ui,
                    manifest.requires,
                    HashSet::new(),
                    Some(running.session_id),
                )
            }
        })
    }
    async fn view(&self, params: &AdminUiMountParams) -> Result<OwnerView, RpcError> {
        if !identifier(&params.owner.id)
            || !identifier(&params.contribution_id)
            || !canonical_uuid(&params.frame_id)
        {
            return Err(RpcError::business(
                ErrorCode::InvalidParams,
                "invalid UI owner/contribution/frame id",
            ));
        }
        let versions = self
            .provider
            .current_versions()
            .await
            .map_err(|_| unavailable())?;
        let (root, version, raw, ui, requires, own, runtime_session) =
            self.owner_manifest(params, &versions).await?;
        let mut seen = HashSet::new();
        if ui.len() > 64
            || ui
                .iter()
                .any(|entry| !identifier(&entry.id) || !seen.insert(entry.id.as_str()))
        {
            return Err(denied());
        }
        let contribution = ui
            .into_iter()
            .find(|item| {
                item.id == params.contribution_id
                    && hub_protocol::UiContributionKind::try_from(item.kind.as_str()).ok()
                        == Some(params.contribution_kind)
            })
            .ok_or_else(denied)?;
        let installed_scope = self.contribution_scope(&versions, requires, own).await?;
        if params
            .owner_version
            .as_ref()
            .is_some_and(|expected| expected != &version)
            || (params.contribution_kind != hub_protocol::UiContributionKind::Panel
                && params.owner_version.is_none())
        {
            return Err(denied());
        }
        self.validate_tool_context(params, &versions, &installed_scope)?;
        Ok(OwnerView {
            root,
            version,
            entry: contribution.entry,
            manifest: raw,
            scope: installed_scope,
            runtime_session,
            kind: params.contribution_kind,
            tool_context: params.tool_context.clone(),
        })
    }
    async fn contribution_scope(
        &self,
        versions: &HashMap<String, String>,
        requires: Vec<hub_protocol::RequiredCapability>,
        own: HashSet<String>,
    ) -> Result<Vec<String>, RpcError> {
        if requires.len() > 64 || own.len() > 256 {
            return Err(RpcError::business(
                ErrorCode::ToolUnavailable,
                "UI declaration budget exceeded",
            ));
        }
        let mut scope = own;
        for requirement in requires {
            if requirement.capability.contains('*')
                || requirement.capability.starts_with("hub.")
                || requirement.capability.starts_with("com.hub.")
            {
                continue;
            }
            let Some((target, local)) = requirement.capability.rsplit_once('.') else {
                continue;
            };
            let Some(target_version) = versions.get(target) else {
                continue;
            };
            if self.runtime_versions.get(target) != Some(target_version) {
                continue;
            }
            let (Ok(range), Ok(installed)) = (
                semver::VersionReq::parse(&requirement.version),
                semver::Version::parse(target_version),
            ) else {
                continue;
            };
            if !range.matches(&installed) {
                continue;
            }
            let path =
                hub_plugins::tool_layout::release_version_dir(&self.home, target, target_version);
            let Ok(bytes) = read_package_file(&path, "hub.tool.toml", 256 * 1024) else {
                continue;
            };
            let Some(target_manifest) = std::str::from_utf8(&bytes)
                .ok()
                .and_then(|text| toml::from_str::<ToolManifest>(text).ok())
            else {
                continue;
            };
            if target_manifest.tool.id == target
                && target_manifest.tool.version == *target_version
                && target_manifest
                    .provides
                    .iter()
                    .any(|item| item.name == local)
                && self
                    .core
                    .catalog_describe(&requirement.capability)
                    .await
                    .is_ok()
            {
                scope.insert(requirement.capability);
            }
        }
        let mut scope: Vec<_> = scope
            .into_iter()
            .filter(|name| {
                !name.starts_with("hub.") && !name.starts_with("com.hub.") && !name.contains('*')
            })
            .collect();
        scope.sort();
        let mut installed_scope = Vec::new();
        for capability in scope {
            if self.core.catalog_describe(&capability).await.is_ok() {
                installed_scope.push(capability);
            }
        }
        Ok(installed_scope)
    }
    fn eligible_tool_ids(owner: &hub_protocol::UiOwner, scope: &[String]) -> Vec<String> {
        let mut targets = if owner.kind == UiOwnerKind::Tool {
            vec![owner.id.clone()]
        } else {
            scope
                .iter()
                .filter_map(|capability| {
                    capability.rsplit_once('.').map(|(tool, _)| tool.to_owned())
                })
                .collect()
        };
        targets.sort();
        targets.dedup();
        targets
    }
    fn validate_tool_context(
        &self,
        params: &AdminUiMountParams,
        versions: &HashMap<String, String>,
        scope: &[String],
    ) -> Result<(), RpcError> {
        if params.contribution_kind != hub_protocol::UiContributionKind::ToolAction {
            return if params.tool_context.is_none() {
                Ok(())
            } else {
                Err(denied())
            };
        }
        let context = params.tool_context.as_ref().ok_or_else(denied)?;
        if !identifier(&context.tool_id)
            || context.version.len() > 128
            || semver::Version::parse(&context.version).is_err()
            || versions.get(&context.tool_id) != Some(&context.version)
            || self.runtime_versions.get(&context.tool_id) != Some(&context.version)
            || !Self::eligible_tool_ids(&params.owner, scope).contains(&context.tool_id)
        {
            return Err(denied());
        }
        Ok(())
    }
    /// 仅hubd可信management分支调用；parent取自已认证连接，绝不从params取。
    /// # Errors
    /// 无当前owner/贡献、frame重复、预算或本地监听失败时拒绝。
    pub async fn issue(
        self: &Arc<Self>,
        parent: &str,
        params: AdminUiMountParams,
    ) -> Result<AdminUiMountResult, RpcError> {
        if self.stop.is_cancelled()
            || !self
                .core
                .sessions()
                .await
                .iter()
                .any(|(sid, id)| sid == parent && id == "com.hub.cli")
        {
            return Err(denied());
        }
        let view = self.view(&params).await?;
        let entry =
            hub_plugins::ui_resource::resource(&view.root, &view.entry).map_err(|_| denied())?;
        if entry.mime != "text/html; charset=utf-8" {
            return Err(denied());
        }
        let mut leases = self.leases.lock().await;
        if leases.len() >= 128
            || leases
                .values()
                .filter(|lease| lease.parent == parent)
                .count()
                >= 32
        {
            return Err(RpcError::business(
                ErrorCode::ToolUnavailable,
                "UI context limit exceeded",
            ));
        }
        if leases
            .values()
            .any(|lease| lease.parent == parent && lease.params.frame_id == params.frame_id)
        {
            return Err(RpcError::business(
                ErrorCode::InvalidParams,
                "frame already has a UI context",
            ));
        }
        let listener = TcpListener::bind(("127.0.0.1", 0))
            .await
            .map_err(|_| unavailable())?;
        let port = listener.local_addr().map_err(|_| unavailable())?.port();
        let definition = PeerDefinition::restricted_ui_caller(
            &format!("{:?}/{}", params.owner.kind, params.owner.id),
            view.scope.iter().cloned().collect(),
        );
        let context = uuid::Uuid::new_v4().to_string();
        let token = format!(
            "{}{}",
            uuid::Uuid::new_v4().simple(),
            uuid::Uuid::new_v4().simple()
        );
        let result = AdminUiMountResult {
            contribution_kind: view.kind,
            tool_context: view.tool_context.clone(),
            context_id: context.clone(),
            frame_id: params.frame_id.clone(),
            caller_id: definition.tool_id.clone(),
            token: token.clone(),
            host: "127.0.0.1".into(),
            port,
            owner_version: view.version.clone(),
            entry: view.entry.clone(),
            allowed_capabilities: view.scope.clone(),
        };
        let stop = self.stop.child_token();
        let (start, ready) = oneshot::channel();
        let task = self.spawn_listener(
            ListenerBinding {
                id: context.clone(),
                listener,
                token,
                definition,
                stop: stop.clone(),
            },
            ready,
        );
        leases.insert(
            context,
            Lease {
                parent: parent.into(),
                params,
                view,
                stop,
                task,
            },
        );
        let _ = start.send(());
        Ok(result)
    }
    fn spawn_listener(
        self: &Arc<Self>,
        binding: ListenerBinding,
        ready: oneshot::Receiver<()>,
    ) -> JoinHandle<()> {
        let service = self.clone();
        let ListenerBinding {
            id,
            listener,
            token,
            definition,
            stop: task_stop,
        } = binding;
        tokio::spawn(async move {
            if ready.await.is_err() {
                return;
            }
            let handshake = async {
                let (stream, _) = tokio::time::timeout(Duration::from_secs(30), listener.accept())
                    .await
                    .map_err(|_| unavailable())?
                    .map_err(|_| unavailable())?;
                service.validate(&id).await?;
                let connection: Arc<dyn RpcConnection> =
                    Arc::new(TcpConnection::new(stream, 512 * 1024));
                let peer = tokio::time::timeout(
                    Duration::from_secs(5),
                    authenticate(
                        connection.as_ref(),
                        &token,
                        &HashSet::from([definition.tool_id.clone()]),
                        ProtocolVersion::new(1, 0),
                    ),
                )
                .await
                .map_err(|_| unavailable())??;
                Ok::<_, RpcError>((connection, peer))
            };
            let authenticated = tokio::select! {biased; ()=task_stop.cancelled()=>None, result=handshake=>result.ok()};
            if let Some((connection, peer)) = authenticated {
                let checked_service = service.clone();
                let checked_id = id.clone();
                let check: UiLeaseCheck = Arc::new(move || {
                    let service = checked_service.clone();
                    let id = checked_id.clone();
                    Box::pin(async move {
                        service
                            .validate(&id)
                            .await
                            .map_err(|_| "UI authorization revoked".to_owned())
                    })
                });
                let connection = Arc::new(UiLeaseConnection {
                    inner: connection,
                    check,
                });
                // 已进入serve_peer后只传取消信号并等待其排空；不能select丢弃future绕过R5审计/清退。
                let _ = serve_peer(
                    service.core.clone(),
                    connection,
                    peer.session_id,
                    definition,
                    Some(task_stop.clone()),
                )
                .await;
            }
            task_stop.cancel();
        })
    }
    async fn validate(&self, id: &str) -> Result<(), RpcError> {
        let (parent, params, view, stop) = {
            let leases = self.leases.lock().await;
            let lease = leases.get(id).ok_or_else(denied)?;
            (
                lease.parent.clone(),
                lease.params.clone(),
                lease.view.clone(),
                lease.stop.clone(),
            )
        };
        if stop.is_cancelled() {
            return Err(denied());
        }
        let current = self.still_current(&params, &view).await;
        if stop.is_cancelled()
            || !self
                .core
                .sessions()
                .await
                .iter()
                .any(|(sid, tool)| sid == &parent && tool == "com.hub.cli")
            || current.is_err()
        {
            stop.cancel();
            return Err(denied());
        }
        Ok(())
    }
    async fn still_current(
        &self,
        params: &AdminUiMountParams,
        view: &OwnerView,
    ) -> Result<(), RpcError> {
        let versions = self
            .provider
            .current_versions()
            .await
            .map_err(|_| unavailable())?;
        self.validate_tool_context(params, &versions, &view.scope)?;
        let manifest = match params.owner.kind {
            UiOwnerKind::Tool => {
                if versions.get(&params.owner.id) != Some(&view.version) {
                    return Err(denied());
                }
                "hub.tool.toml"
            }
            UiOwnerKind::Plugin => {
                let rows = self
                    .provider
                    .plugin_states()
                    .await
                    .map_err(|_| unavailable())?;
                let (_, enabled, state) = rows
                    .iter()
                    .find(|(id, _, _)| id == &params.owner.id)
                    .ok_or_else(denied)?;
                if !self.config.effective(&params.owner.id, *enabled)
                    || state["runtime_state"] != "running"
                    || state["path"].as_str().map(Path::new) != Some(view.root.as_path())
                    || state["version"].as_str() != Some(view.version.as_str())
                {
                    return Err(denied());
                }
                let running = self.running_plugins.read().await;
                if !running.get(&params.owner.id).is_some_and(|running| {
                    running.root == view.root
                        && running.version == view.version
                        && Some(&running.session_id) == view.runtime_session.as_ref()
                }) {
                    return Err(denied());
                }
                "hub.plugin.toml"
            }
        };
        if read_package_file(&view.root, manifest, 256 * 1024).map_err(|_| denied())?
            != view.manifest
        {
            return Err(denied());
        }
        for capability in &view.scope {
            let target = capability.rsplit_once('.').ok_or_else(denied)?.0;
            if !versions.contains_key(target)
                || versions.get(target) != self.runtime_versions.get(target)
            {
                return Err(denied());
            }
        }
        Ok(())
    }
    /// # Errors
    /// 拒绝跨management session/frame重放；成功立即撤权，后台有界清退pending。
    pub async fn revoke(
        &self,
        parent: &str,
        params: &AdminUiUnmountParams,
    ) -> Result<(), RpcError> {
        let leases = self.leases.lock().await;
        let lease = leases.get(&params.context_id).ok_or_else(denied)?;
        if lease.parent != parent || lease.params.frame_id != params.frame_id {
            return Err(denied());
        }
        lease.stop.cancel();
        Ok(())
    }
    pub async fn reconcile(&self) {
        let ids = self.leases.lock().await.keys().cloned().collect::<Vec<_>>();
        for id in ids {
            if self.validate(&id).await.is_err() {
                if let Some(lease) = self.leases.lock().await.get(&id) {
                    lease.stop.cancel();
                }
            }
        }
        let finished = {
            let mut leases = self.leases.lock().await;
            let ids = leases
                .iter()
                .filter(|(_, lease)| lease.task.is_finished())
                .map(|(id, _)| id.clone())
                .collect::<Vec<_>>();
            ids.into_iter()
                .filter_map(|id| leases.remove(&id))
                .collect::<Vec<_>>()
        };
        for lease in finished {
            let _ = lease.task.await;
        }
    }
    /// # Errors
    /// 清退超时或任务失败明确返回错误，超时句柄仍留在注册表，不假称已完成。
    pub async fn shutdown(&self) -> Result<(), RpcError> {
        let leases = std::mem::take(&mut *self.leases.lock().await);
        for lease in leases.values() {
            lease.stop.cancel();
        }
        let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
        let mut failed = false;
        for (id, mut lease) in leases {
            match tokio::time::timeout_at(deadline, &mut lease.task).await {
                Ok(Ok(())) => {}
                Ok(Err(_)) => failed = true,
                Err(_) => {
                    failed = true;
                    self.leases.lock().await.insert(id, lease);
                }
            }
        }
        if failed { Err(unavailable()) } else { Ok(()) }
    }
}
