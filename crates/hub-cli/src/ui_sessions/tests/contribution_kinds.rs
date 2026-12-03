//! 真实发行/连接链验证不同入口不改变权限，工具上下文参与持续撤权。
use super::*;
use hub_protocol::{UiContributionKind, UiToolContext};

fn with_kind(kind: UiContributionKind, id: &str) -> AdminUiMountParams {
    AdminUiMountParams {
        contribution_kind: kind,
        owner_version: Some("1.0.0".into()),
        contribution_id: id.into(),
        tool_context: (kind == UiContributionKind::ToolAction).then(|| UiToolContext {
            tool_id: "com.example.panel".into(),
            version: "1.0.0".into(),
        }),
        ..mount()
    }
}

#[tokio::test]
async fn three_kinds_share_scoped_socket_and_exact_kind_version_context_checks() {
    let f = fixture().await;
    let manifest = f
        .root
        .join("releases/com.example.panel/1.0.0/hub.tool.toml");
    let original = std::fs::read_to_string(&manifest).unwrap();
    let source = format!(
        "{original}\n[[ui]]\nid='menu'\nkind='menu'\ntitle='Menu'\nentry='ui/index.html'\n[[ui]]\nid='action'\nkind='tool_action'\ntitle='Action'\nentry='ui/index.html'\n"
    );
    std::fs::write(&manifest, &source).unwrap();
    let descriptors = f.service.contribution_descriptors().await.unwrap();
    assert_eq!(descriptors.len(), 3);
    assert_eq!(f.service.panel_descriptors().await.unwrap().len(), 1);
    assert_eq!(descriptors[2].eligible_tool_ids, ["com.example.panel"]);
    for params in [
        with_kind(UiContributionKind::Panel, "main"),
        with_kind(UiContributionKind::Menu, "menu"),
        with_kind(UiContributionKind::ToolAction, "action"),
    ] {
        let ticket = f.service.issue("parent", params.clone()).await.unwrap();
        assert_eq!(ticket.contribution_kind, params.contribution_kind);
        assert_eq!(ticket.tool_context, params.tool_context);
        assert_eq!(ticket.allowed_capabilities, ["com.example.panel.echo"]);
        let (connection, reply) = handshake(&ticket, &ticket.token).await;
        assert!(matches!(reply, Message::Response(_)));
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
        f.service
            .revoke(
                "parent",
                &AdminUiUnmountParams {
                    context_id: ticket.context_id,
                    frame_id: params.frame_id,
                },
            )
            .await
            .unwrap();
        assert!(
            tokio::time::timeout(Duration::from_secs(2), connection.receive())
                .await
                .unwrap()
                .unwrap()
                .is_none()
        );
    }
    assert_invalid_mounts(&f).await;
    let action = with_kind(UiContributionKind::ToolAction, "action");
    let ticket = f.service.issue("parent", action).await.unwrap();
    let (connection, _) = handshake(&ticket, &ticket.token).await;
    std::fs::write(
        &manifest,
        source.replace("kind='tool_action'", "kind='menu'"),
    )
    .unwrap();
    f.service.reconcile().await;
    assert!(
        tokio::time::timeout(Duration::from_secs(2), connection.receive())
            .await
            .unwrap()
            .unwrap()
            .is_none()
    );
    finish(f).await;
}

async fn assert_invalid_mounts(f: &Fixture) {
    let action = with_kind(UiContributionKind::ToolAction, "action");
    let mut invalid = vec![
        with_kind(UiContributionKind::Panel, "menu"),
        with_kind(UiContributionKind::Menu, "action"),
    ];
    let mut no_version = with_kind(UiContributionKind::Menu, "menu");
    no_version.owner_version = None;
    invalid.push(no_version);
    let mut wrong_version = action.clone();
    wrong_version.owner_version = Some("9.0.0".into());
    invalid.push(wrong_version);
    let mut no_context = action.clone();
    no_context.tool_context = None;
    invalid.push(no_context);
    let mut other_context = action.clone();
    other_context.tool_context.as_mut().unwrap().tool_id = "com.example.other".into();
    invalid.push(other_context);
    let mut stale_context = action.clone();
    stale_context.tool_context.as_mut().unwrap().version = "0.9.0".into();
    invalid.push(stale_context);
    for params in invalid {
        assert_eq!(
            f.service.issue("parent", params).await.unwrap_err().code,
            ErrorCode::PermissionDenied as i32
        );
    }
}

#[tokio::test]
async fn plugin_action_targets_require_running_manifest_explicit_scope_and_current_version() {
    let f = fixture().await;
    let root = f.root.join("plugin");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("index.html"), "<h1>plugin</h1>").unwrap();
    let base = "runtime='exe'\nentry='plugin.exe'\n[plugin]\nid='com.example.contributor'\nname='Contributor'\nversion='1.0.0'\n[[implements]]\nextension='ui'\nid='ui'\n[[ui]]\nid='action'\nkind='tool_action'\ntitle='Plugin action'\nentry='index.html'\n";
    let action = AdminUiMountParams {
        owner: UiOwner {
            kind: UiOwnerKind::Plugin,
            id: "com.example.contributor".into(),
        },
        ..with_kind(UiContributionKind::ToolAction, "action")
    };
    for required in [
        "",
        "\n[[requires]]\ncapability='com.example.panel.*'\nversion='*'\n",
        "\n[[requires]]\ncapability='com.example.panel.echo'\nversion='^1'\n",
    ] {
        let source = format!("{base}{required}");
        std::fs::write(root.join("hub.plugin.toml"), &source).unwrap();
        let manifest: PluginManifest = toml::from_str(&source).unwrap();
        f.service
            .provider
            .set_plugin_state(
                "com.example.contributor",
                true,
                &serde_json::json!({"path":root,"version":"1.0.0","runtime_state":"running"}),
            )
            .await
            .unwrap();
        f.service.running_plugins.write().await.insert(
            "com.example.contributor".into(),
            crate::daemon_plugins::RunningPluginIdentity {
                root: root.clone(),
                version: "1.0.0".into(),
                descriptor: serde_json::to_vec(&manifest).unwrap(),
                session_id: "trusted-runtime".into(),
            },
        );
        let all = f.service.contribution_descriptors().await.unwrap();
        let item = all
            .iter()
            .find(|item| item.owner.kind == UiOwnerKind::Plugin)
            .unwrap();
        if required.contains("panel.echo") {
            assert_eq!(item.eligible_tool_ids, ["com.example.panel"]);
            let ticket = f.service.issue("parent", action.clone()).await.unwrap();
            assert_eq!(ticket.allowed_capabilities, ["com.example.panel.echo"]);
            let (connection, _) = handshake(&ticket, &ticket.token).await;
            f.service
                .provider
                .record_install("com.example.panel", "1.1.0", None, true)
                .await
                .unwrap();
            f.service.reconcile().await;
            assert!(
                tokio::time::timeout(Duration::from_secs(2), connection.receive())
                    .await
                    .unwrap()
                    .unwrap()
                    .is_none()
            );
            assert!(f.service.issue("parent", action.clone()).await.is_err());
        } else {
            assert!(item.eligible_tool_ids.is_empty());
            assert!(f.service.issue("parent", action.clone()).await.is_err());
        }
    }
    finish(f).await;
}
