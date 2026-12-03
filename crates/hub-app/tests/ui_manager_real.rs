//! Native UIManager生产路径；真实hubd/provider，绝不启动浏览器或写OS账户。
#![allow(clippy::too_many_lines)]
use hub_app::{UiCall, UiMountRequest, UiRequest, ui_manager::UiManager};
use hub_protocol::{UiOwner, UiOwnerKind};
use hub_sdk_rust::{EndpointInfo, HubClient};
use serde_json::{Value, json};
use std::{
    fs,
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex},
    time::Duration,
};

struct Owned(Child);
impl Drop for Owned {
    fn drop(&mut self) {
        if self.0.try_wait().is_ok_and(|status| status.is_none()) {
            let _ = self.0.kill();
        }
        let _ = self.0.wait();
    }
}
async fn connect(home: &std::path::Path) -> HubClient {
    let endpoint: EndpointInfo =
        serde_json::from_slice(&fs::read(home.join("run/endpoint.json")).unwrap()).unwrap();
    HubClient::connect(
        &format!("{}:{}", endpoint.host, endpoint.port),
        &endpoint.token,
        "com.hub.cli",
        endpoint.version,
    )
    .await
    .unwrap()
}
fn request(binding: &hub_app::UiBinding, method: &str, params: Value) -> UiRequest {
    UiRequest {
        binding: binding.clone(),
        call: UiCall {
            id: uuid::Uuid::new_v4().to_string(),
            method: method.into(),
            params,
        },
    }
}
#[tokio::test]
async fn native_manager_real_binding_resource_feedback_replay_revoke_and_drain() {
    let target = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .canonicalize()
        .unwrap();
    let bin = PathBuf::from(std::env::var_os("CARGO_TARGET_DIR").expect("explicit target"))
        .join("debug")
        .canonicalize()
        .unwrap();
    assert!(bin.starts_with(&target));
    let suffix = std::env::consts::EXE_SUFFIX;
    let root = target
        .join("test-tmp")
        .join(format!("plan08-native-ui-{}", uuid::Uuid::new_v4()));
    let home = root.join("home");
    let source = root.join("source");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(source.join("ui")).unwrap();
    println!("OWNED_FIXTURE {} BIN {}", root.display(), bin.display());
    fs::copy(
        bin.join("examples")
            .join(format!("desktop_provider{suffix}")),
        source.join(format!("provider{suffix}")),
    )
    .unwrap();
    fs::write(
        source.join("schema.json"),
        r#"{"type":"object","required":["mode"]}"#,
    )
    .unwrap();
    fs::write(source.join("output.json"), r#"{"type":"object"}"#).unwrap();
    fs::write(source.join("ui/index.html"), "<h1>native managed UI</h1>").unwrap();
    fs::write(
        source.join("hub.tool.toml"),
        format!(
            r#"
[tool]
id="com.example.native-ui"
name="Native UI"
version="1.0.0"
[runtime]
kind="exe"
entry="provider{suffix}"
mode="daemon"
max_concurrency=1
[events]
publishes=["desktop.cancelled"]
[[provides]]
name="run"
input="schema.json"
output="output.json"
[[ui]]
id="main"
kind="panel"
title="Native fixture"
entry="ui/index.html"
[[ui]]
id="menu"
kind="menu"
title="Native menu"
entry="ui/index.html"
[[ui]]
id="action"
kind="tool_action"
title="Native action"
entry="ui/index.html"
"#
        ),
    )
    .unwrap();
    let hub = bin.join(format!("hub{suffix}"));
    let out = fs::File::create(root.join("install.log")).unwrap();
    let mut install = Owned(
        Command::new(&hub)
            .args(["install", source.to_str().unwrap(), "--json"])
            .env("HUB_HOME", &home)
            .env("TEMP", &root)
            .env("TMP", &root)
            .stdin(Stdio::null())
            .stdout(out.try_clone().unwrap())
            .stderr(out)
            .spawn()
            .unwrap(),
    );
    let status = tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            if let Some(status) = install.0.try_wait().unwrap() {
                break status;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    assert!(status.success(), "install receipt in own fixture");
    let log = fs::File::create(root.join("hubd.log")).unwrap();
    let mut daemon = Owned(
        Command::new(bin.join(format!("hubd{suffix}")))
            .env("HUB_HOME", &home)
            .env("TMP", &root)
            .env("TEMP", &root)
            .stdin(Stdio::null())
            .stdout(log.try_clone().unwrap())
            .stderr(log)
            .spawn()
            .unwrap(),
    );
    println!("OWNED_HUBD {}", daemon.0.id());
    tokio::time::timeout(Duration::from_secs(15), async {
        while !home.join("run/endpoint.json").is_file() {
            assert!(daemon.0.try_wait().unwrap().is_none());
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    let events = Arc::new(Mutex::new(Vec::new()));
    let desktop = hub_app::DesktopBridge::new(home.clone(), hub.clone(), Arc::new(|_| {}));
    let snapshot = serde_json::to_value(desktop.snapshot().await.unwrap()).unwrap();
    assert_eq!(
        snapshot["uiContributions"],
        json!([{
            "owner":{"kind":"tool","id":"com.example.native-ui"},"ownerVersion":"1.0.0",
            "contributionId":"main","kind":"panel","title":"Native fixture",
            "placement":"panel","eligibleToolIds":[],
            "mountable":false,"disabledReason":"isolation-pending"
        },{
            "owner":{"kind":"tool","id":"com.example.native-ui"},"ownerVersion":"1.0.0",
            "contributionId":"menu","kind":"menu","title":"Native menu",
            "placement":"main-menu","eligibleToolIds":[],
            "mountable":false,"disabledReason":"isolation-pending"
        },{
            "owner":{"kind":"tool","id":"com.example.native-ui"},"ownerVersion":"1.0.0",
            "contributionId":"action","kind":"tool_action","title":"Native action",
            "placement":"tool-context","eligibleToolIds":["com.example.native-ui"],
            "mountable":false,"disabledReason":"isolation-pending"
        }])
    );
    assert!(
        !snapshot["settings"]["capabilities"]
            .as_array()
            .unwrap()
            .contains(&json!("ui.mount"))
    );
    assert_eq!(desktop.execute_request(json!({"type":"ui.mount","owner":{"kind":"tool","id":"com.example.native-ui"},"contributionId":"main","frameId":uuid::Uuid::new_v4().to_string()})).await.unwrap_err().code,"unavailable");
    drop(desktop);
    let capture = events.clone();
    let manager = UiManager::new(
        home.clone(),
        uuid::Uuid::new_v4().to_string(),
        Arc::new(move |kind, data| capture.lock().unwrap().push((kind, data))),
    );
    let mount = UiMountRequest {
        contribution_kind: hub_protocol::UiContributionKind::Panel,
        owner_version: None,
        tool_context: None,
        owner: UiOwner {
            kind: UiOwnerKind::Tool,
            id: "com.example.native-ui".into(),
        },
        contribution_id: "main".into(),
        frame_id: uuid::Uuid::new_v4().to_string(),
    };
    // 非panel入口复用实际manager、资源读取与core调用，不直执行任何宿主动作。
    for (kind, id, placement) in [
        (hub_protocol::UiContributionKind::Menu, "menu", "main-menu"),
        (
            hub_protocol::UiContributionKind::ToolAction,
            "action",
            "tool-context",
        ),
    ] {
        let request = UiMountRequest {
            contribution_kind: kind,
            owner_version: Some("1.0.0".into()),
            contribution_id: id.into(),
            frame_id: uuid::Uuid::new_v4().to_string(),
            tool_context: (kind == hub_protocol::UiContributionKind::ToolAction).then(|| {
                hub_protocol::UiToolContext {
                    tool_id: mount.owner.id.clone(),
                    version: "1.0.0".into(),
                }
            }),
            ..mount.clone()
        };
        let mut wrong_kind = request.clone();
        wrong_kind.contribution_kind = hub_protocol::UiContributionKind::Panel;
        assert!(
            manager
                .mount(connect(&home).await, wrong_kind)
                .await
                .is_err()
        );
        let mut stale = request.clone();
        stale.owner_version = Some("0.9.0".into());
        assert!(manager.mount(connect(&home).await, stale).await.is_err());
        let receipt = manager
            .mount(connect(&home).await, request.clone())
            .await
            .unwrap();
        assert_eq!(receipt.contribution_kind, kind);
        assert_eq!(receipt.placement, placement);
        assert_eq!(receipt.tool_context, request.tool_context);
        assert_eq!(receipt.allowed_capabilities, ["com.example.native-ui.run"]);
        assert_eq!(
            manager
                .resource("GET", &receipt.entry_url)
                .await
                .unwrap()
                .bytes,
            b"<h1>native managed UI</h1>"
        );
        assert_eq!(
            manager
                .request(self::request(&receipt.binding, "hub.admin.stop", json!({})))
                .await
                .unwrap_err()
                .code,
            "permission"
        );
        let result = manager
            .request(self::request(
                &receipt.binding,
                "tool.invoke",
                json!({"capability":"com.example.native-ui.run","input":{"mode":"ok"}}),
            ))
            .await
            .unwrap();
        assert_eq!(result["result"]["output"]["echo"]["mode"], "ok");
        assert_eq!(
            manager.unmount(&receipt.binding).await.unwrap()["closed"],
            true
        );
        assert!(manager.resource("GET", &receipt.entry_url).await.is_err());
    }
    events.lock().unwrap().clear();
    let receipt = manager
        .mount(connect(&home).await, mount.clone())
        .await
        .unwrap();
    let serialized = serde_json::to_value(&receipt).unwrap();
    for secret in ["token", "host", "port", "callerId"] {
        assert!(serialized.get(secret).is_none());
    }
    assert_eq!(receipt.allowed_capabilities, ["com.example.native-ui.run"]);
    assert_eq!(
        manager
            .mount(connect(&home).await, mount.clone())
            .await
            .unwrap_err()
            .code,
        "conflict"
    );
    let resource = manager.resource("GET", &receipt.entry_url).await.unwrap();
    assert!(resource.mime.starts_with("text/html"));
    assert_eq!(resource.bytes, b"<h1>native managed UI</h1>");
    assert!(manager.resource("POST", &receipt.entry_url).await.is_err());
    for path in [
        "../hub.tool.toml",
        "%2e%2e/hub.tool.toml",
        "%252e%252e/secret",
        "ui/%2fsecret",
    ] {
        let base = receipt.entry_url.split("/ui/").next().unwrap();
        let url = format!("{base}/{path}");
        assert!(manager.resource("GET", &url).await.is_err(), "path={path}");
    }
    for field in ["nonce", "frameId", "sessionId", "ownerVersion", "contextId"] {
        let mut binding = serde_json::to_value(&receipt.binding).unwrap();
        binding[field] = json!(uuid::Uuid::new_v4().to_string());
        let binding = serde_json::from_value(binding).unwrap();
        assert_eq!(
            manager
                .request(request(&binding, "catalog.list", json!({})))
                .await
                .unwrap_err()
                .code,
            "permission"
        );
    }
    assert_eq!(
        manager
            .request(request(&receipt.binding, "hub.admin.stop", json!({})))
            .await
            .unwrap_err()
            .code,
        "permission"
    );
    assert_eq!(
        manager
            .request(request(
                &receipt.binding,
                "tool.invoke",
                json!({"capability":"other.run","input":{}})
            ))
            .await
            .unwrap_err()
            .code,
        "permission"
    );
    let invalid = request(
        &receipt.binding,
        "tool.invoke",
        json!({"capability":"com.example.native-ui.run","input":{}}),
    );
    assert_eq!(
        manager.request(invalid).await.unwrap_err().rpc_code,
        Some(-32011)
    );
    let call = request(
        &receipt.binding,
        "tool.invoke",
        json!({"capability":"com.example.native-ui.run","input":{"mode":"ok"}}),
    );
    let replay = call.clone();
    let result = manager.request(call).await.unwrap();
    assert_eq!(result["result"]["output"]["echo"]["mode"], "ok");
    assert_eq!(manager.request(replay).await.unwrap_err().code, "conflict");
    {
        let events = events.lock().unwrap();
        let progress = events
            .iter()
            .filter(|(kind, data)| *kind == "ui.feedback" && data["method"] == "tool.progress")
            .map(|(_, data)| data["data"]["progress"].as_f64().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(progress, [0.25, 1.0]);
        assert_eq!(
            events
                .iter()
                .filter(|(_, data)| data["method"] == "tool.log")
                .count(),
            1
        );
    }
    let slow = request(
        &receipt.binding,
        "tool.invoke",
        json!({"capability":"com.example.native-ui.run","input":{"mode":"slow"}}),
    );
    let slow_id = slow.call.id.clone();
    let worker = manager.clone();
    let pending = tokio::spawn(async move { worker.request(slow).await });
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if events
                .lock()
                .unwrap()
                .iter()
                .any(|(_, data)| data["id"] == slow_id)
            {
                break;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();
    let result = manager.unmount(&receipt.binding).await.unwrap();
    assert_eq!(result["closed"], true);
    assert!(
        tokio::time::timeout(Duration::from_secs(2), pending)
            .await
            .unwrap()
            .unwrap()
            .is_err()
    );
    assert!(manager.resource("GET", &receipt.entry_url).await.is_err());
    assert!(
        manager
            .request(request(&receipt.binding, "catalog.list", json!({})))
            .await
            .is_err()
    );
    let next = manager.mount(connect(&home).await, mount).await.unwrap();
    assert_ne!(next.binding.context_id, receipt.binding.context_id);
    assert_ne!(next.binding.nonce, receipt.binding.nonce);
    // 同concurrency=1 provider上真实成功，证明前一次cancel已归还permit。
    manager
        .request(request(
            &next.binding,
            "tool.invoke",
            json!({"capability":"com.example.native-ui.run","input":{"mode":"ok"}}),
        ))
        .await
        .unwrap();
    manager.shutdown().await.unwrap();
    assert!(manager.resource("GET", &next.entry_url).await.is_err());
    let control = connect(&home).await;
    control
        .request(
            hub_protocol::method::ADMIN_STOP,
            json!({}),
            Duration::from_secs(5),
        )
        .await
        .unwrap();
    control.close().await;
    let status = tokio::time::timeout(Duration::from_secs(15), async {
        loop {
            if let Some(status) = daemon.0.try_wait().unwrap() {
                break status;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    assert!(status.success());
    println!("CLOSED: native pending drained, provider permit reused, owned hubd stop={status}");
}
