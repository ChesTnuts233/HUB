//! 原生桥真实hubd回归；只操作target内新fixture和本轮Child。
#![allow(clippy::too_many_lines)]
use hub_app::{DesktopBridge, InstallSource, Operation, UiEvent};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

struct OwnedDaemon(Child);
impl Drop for OwnedDaemon {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
#[tokio::test]
async fn storage_usage_and_real_gc_preserve_installed_content_and_only_remove_unreferenced_cas() {
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_owned();
    let root = workspace
        .join("target/test-tmp")
        .join(format!("storage-gc-real-{}", uuid::Uuid::new_v4()));
    let home = root.join("home");
    fs::create_dir_all(&home).unwrap();
    let hub = PathBuf::from(std::env::var_os("CARGO_TARGET_DIR").unwrap())
        .join("debug")
        .join(format!("hub{}", std::env::consts::EXE_SUFFIX));
    let events = Arc::new(Mutex::new(Vec::<UiEvent>::new()));
    let captured = events.clone();
    let bridge = DesktopBridge::new(
        home.clone(),
        hub.clone(),
        Arc::new(move |event| captured.lock().unwrap().push(event)),
    );
    for (name, payload) in [
        ("retained", vec![7_u8; 256]),
        ("discarded", vec![8_u8; 64 * 1024]),
    ] {
        let package = root.join(name);
        fs::create_dir_all(&package).unwrap();
        fs::write(package.join("tool.bin"), payload).unwrap();
        fs::write(package.join("schema.json"), r#"{"type":"object"}"#).unwrap();
        fs::write(package.join("hub.tool.toml"),format!("[tool]\nid='com.example.{name}'\nname='{name}'\nversion='1.0.0'\n[runtime]\nkind='exe'\nentry='tool.bin'\nmode='oneshot'\n[[provides]]\nname='run'\ninput='schema.json'\noutput='schema.json'\n")).unwrap();
        let operation = uuid::Uuid::new_v4().to_string();
        bridge
            .execute(Operation::ToolInstall {
                operation_id: operation.clone(),
                source: InstallSource::Local {
                    path: package.to_string_lossy().into(),
                },
            })
            .await
            .unwrap();
        let terminal = wait_terminal(&bridge, &operation).await;
        assert_eq!(terminal["status"], "completed", "{terminal}");
    }
    let kept = home.join("releases/com.example.retained/1.0.0");
    let descriptor: Value =
        serde_json::from_slice(&fs::read(kept.join("hub.artifact.json")).unwrap()).unwrap();
    let objects = descriptor["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| {
            let hash = entry["hash"].as_str().unwrap();
            let path = home.join("store/objects").join(&hash[..2]).join(hash);
            let bytes = fs::read(&path).unwrap();
            (path, bytes)
        })
        .collect::<Vec<_>>();
    let remove = uuid::Uuid::new_v4().to_string();
    bridge
        .execute(Operation::ToolUninstall {
            operation_id: remove.clone(),
            tool_id: "com.example.discarded".into(),
        })
        .await
        .unwrap();
    let terminal = wait_terminal(&bridge, &remove).await;
    assert_eq!(terminal["status"], "completed", "{terminal}");
    assert!(!home.join("releases/com.example.discarded").exists());
    let count = events.lock().unwrap().len();
    let before = bridge
        .execute_request(json!({"type":"storage.usage"}))
        .await
        .unwrap();
    assert_eq!(events.lock().unwrap().len(), count, "统计不暗发事件");
    assert_eq!(before["state"], "complete", "{before}");
    let gc = uuid::Uuid::new_v4().to_string();
    bridge
        .execute(Operation::StorageGc {
            operation_id: gc.clone(),
        })
        .await
        .unwrap();
    let terminal = wait_terminal(&bridge, &gc).await;
    assert_eq!(terminal["status"], "completed", "{terminal}");
    assert!(
        terminal["output"]["removed"]
            .as_u64()
            .is_some_and(|count| count > 0)
    );
    let stale = serde_json::to_value(bridge.snapshot().await.unwrap()).unwrap();
    assert_eq!(stale["settings"]["storageUsage"]["stale"], true);
    assert!(stale["settings"]["storageUsedBytes"].is_null());
    let after = bridge
        .execute_request(json!({"type":"storage.usage"}))
        .await
        .unwrap();
    assert_eq!(after["state"], "complete", "{after}");
    let store_bytes = |view: &Value| {
        view["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["key"] == "store")
            .unwrap()["logicalBytes"]
            .as_u64()
            .unwrap()
    };
    assert!(
        store_bytes(&after) < store_bytes(&before),
        "真实CAS未引用内容应被回收"
    );
    for (path, bytes) in objects {
        assert_eq!(fs::read(path).unwrap(), bytes, "保留工具所引用对象不能改变");
    }
    assert_eq!(fs::read(kept.join("tool.bin")).unwrap(), vec![7_u8; 256]);
    assert!(
        home.join("run/endpoint.json").symlink_metadata().is_err(),
        "统计/GC均不启动daemon"
    );
    bridge
        .execute(Operation::AppExit { stop_owned: false })
        .await
        .unwrap();
    println!(
        "PASS storage/GC actual_cli={} fixture={} store_before={} store_after={}",
        hub.display(),
        root.display(),
        store_bytes(&before),
        store_bytes(&after)
    );
}
#[tokio::test]
async fn plugin_settings_native_persists_without_hot_applying_and_reloads_actual_child() {
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let target = workspace.join("target");
    let root = target
        .join("test-tmp")
        .join(format!("plugin-settings-real-{}", uuid::Uuid::new_v4()));
    let home = root.join("home");
    let package = root.join("tool");
    let plugin = root.join("plugin");
    for path in [&home, &package, &plugin] {
        fs::create_dir_all(path).unwrap();
    }
    let bin = PathBuf::from(std::env::var_os("CARGO_TARGET_DIR").unwrap()).join("debug");
    let suffix = std::env::consts::EXE_SUFFIX;
    let hub = bin.join(format!("hub{suffix}"));
    fs::hard_link(
        bin.join("examples")
            .join(format!("desktop_provider{suffix}")),
        package.join(format!("provider{suffix}")),
    )
    .unwrap();
    fs::write(package.join("schema.json"), r#"{"type":"object"}"#).unwrap();
    fs::write(package.join("hub.tool.toml"),format!("[tool]\nid='com.example.configured'\nname='Configured'\nversion='1.0.0'\n[runtime]\nkind='exe'\nentry='provider{suffix}'\nmode='daemon'\n[[provides]]\nname='run'\ninput='schema.json'\noutput='schema.json'\n")).unwrap();
    fs::hard_link(
        bin.join(format!("hub_cli_external_plugin_fixture{suffix}")),
        plugin.join(format!("plugin{suffix}")),
    )
    .unwrap();
    fs::write(plugin.join("hub.plugin.toml"),format!("runtime='exe'\nentry='plugin{suffix}'\n[plugin]\nid='com.example.configured-guard'\nname='Configured Guard'\nversion='1.0.0'\n[[implements]]\nextension='middleware'\nid='guard'\n[[settings]]\nid='guard'\ntitle='Guard'\nschema='settings.json'\n")).unwrap();
    let schema = json!({"type":"object","additionalProperties":false,"required":["denyAll"],"properties":{"denyAll":{"type":"boolean"}}});
    fs::write(
        plugin.join("settings.json"),
        serde_json::to_vec(&schema).unwrap(),
    )
    .unwrap();
    let events = Arc::new(Mutex::new(Vec::<UiEvent>::new()));
    let capture = events.clone();
    let bridge = DesktopBridge::new(
        home.clone(),
        hub.clone(),
        Arc::new(move |event| capture.lock().unwrap().push(event)),
    );
    let install = uuid::Uuid::new_v4().to_string();
    bridge
        .execute(Operation::ToolInstall {
            operation_id: install.clone(),
            source: InstallSource::Local {
                path: package.to_string_lossy().into(),
            },
        })
        .await
        .unwrap();
    bridge.drain().await.unwrap();
    assert!(
        events.lock().unwrap().iter().any(
            |event| event.kind == "operation.completed" && event.data["operationId"] == install
        )
    );
    cli(
        &home,
        &target,
        &hub,
        &["dev", "link", plugin.to_str().unwrap()],
    );
    let log = fs::File::create(root.join("hubd.log")).unwrap();
    let mut daemon = OwnedDaemon(
        Command::new(bin.join(format!("hubd{suffix}")))
            .env("HUB_HOME", &home)
            .env("TEMP", &root)
            .env("TMP", &root)
            .stdin(Stdio::null())
            .stdout(log.try_clone().unwrap())
            .stderr(log)
            .spawn()
            .unwrap(),
    );
    println!(
        "OWNED_SETTINGS_DAEMON pid={} image={} fixture={}",
        daemon.0.id(),
        bin.join(format!("hubd{suffix}")).display(),
        root.display()
    );
    tokio::time::timeout(Duration::from_secs(15), async {
        loop {
            if bridge
                .snapshot()
                .await
                .is_ok_and(|view| serde_json::to_value(view).unwrap()["status"] == "connected")
            {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    let get = || json!({"type":"plugin.settings.get","pluginId":"com.example.configured-guard","contributionId":"guard"});
    let initial = bridge.execute_request(get()).await.unwrap();
    assert_eq!(initial["valid"], false);
    assert_eq!(initial["revision"], 0);
    assert_eq!(initial["applyState"], "stopped");
    let write = |operation: &str, revision: u64, expected: &Value, value: Value| {
        json!({"type":"plugin.settings.set","operationId":operation,
        "pluginId":"com.example.configured-guard","contributionId":"guard","settings":{"ownerVersion":"1.0.0","expectedRevision":revision,"expectedSchema":expected,"value":value}})
    };
    let first = uuid::Uuid::new_v4().to_string();
    bridge
        .execute_request(write(&first, 0, &schema, json!({"denyAll":false})))
        .await
        .unwrap();
    assert_eq!(wait_terminal(&bridge, &first).await["status"], "completed");
    set_settings_plugin_enabled(&bridge, true).await;
    let running = bridge.execute_request(get()).await.unwrap();
    assert_eq!(running["applyState"], "running-current");
    assert_eq!(running["restartRequired"], false);
    assert_eq!(settings_guard_call(&bridge).await["status"], "completed");
    let changed = uuid::Uuid::new_v4().to_string();
    bridge
        .execute_request(write(&changed, 1, &schema, json!({"denyAll":true})))
        .await
        .unwrap();
    let terminal = wait_terminal(&bridge, &changed).await;
    assert_eq!(terminal["status"], "completed", "{terminal}");
    assert_eq!(terminal["output"]["restartRequired"], true);
    assert_eq!(terminal["output"]["applyState"], "restart-required");
    assert_eq!(
        settings_guard_call(&bridge).await["status"],
        "completed",
        "未正式重启不能热改实际Child配置"
    );
    let stale = uuid::Uuid::new_v4().to_string();
    bridge
        .execute_request(write(&stale, 1, &schema, json!({"denyAll":false})))
        .await
        .unwrap();
    assert_eq!(wait_terminal(&bridge, &stale).await["status"], "failed");
    let invalid = uuid::Uuid::new_v4().to_string();
    bridge
        .execute_request(write(
            &invalid,
            2,
            &schema,
            json!({"denyAll":true,"API_TOKEN_SECRET":"do-not-echo"}),
        ))
        .await
        .unwrap();
    assert_eq!(wait_terminal(&bridge, &invalid).await["status"], "failed");
    assert_eq!(bridge.execute_request(get()).await.unwrap()["revision"], 2);
    set_settings_plugin_enabled(&bridge, false).await;
    set_settings_plugin_enabled(&bridge, true).await;
    assert_eq!(
        bridge.execute_request(get()).await.unwrap()["applyState"],
        "running-current"
    );
    assert_eq!(
        settings_guard_call(&bridge).await["status"],
        "failed",
        "新Child必须真实应用保存的denyAll"
    );
    let mut revised = schema.clone();
    revised["required"] = json!(["denyAll", "label"]);
    revised["properties"]["label"] = json!({"type":"string"});
    fs::write(
        plugin.join("settings.json"),
        serde_json::to_vec(&revised).unwrap(),
    )
    .unwrap();
    let updated_schema = bridge.execute_request(get()).await.unwrap();
    assert_eq!(updated_schema["schemaMatches"], false);
    assert_eq!(updated_schema["valid"], false);
    assert_eq!(updated_schema["restartRequired"], true);
    let old_form = uuid::Uuid::new_v4().to_string();
    bridge
        .execute_request(write(&old_form, 2, &schema, json!({"denyAll":true})))
        .await
        .unwrap();
    assert_eq!(wait_terminal(&bridge, &old_form).await["status"], "failed");
    assert_eq!(bridge.execute_request(get()).await.unwrap()["revision"], 2);
    assert!(bridge.execute_request(json!({"type":"plugin.settings.get","pluginId":"com.example.configured-guard","contributionId":"not-declared"})).await.is_err());
    let snapshot = serde_json::to_value(bridge.snapshot().await.unwrap()).unwrap();
    assert!(
        snapshot["settings"]["capabilities"]
            .as_array()
            .unwrap()
            .contains(&json!("plugin.settings.get"))
    );
    let plugin_view = snapshot["plugins"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["id"] == "com.example.configured-guard")
        .unwrap();
    assert_eq!(
        plugin_view["settingsContributions"],
        json!([{"id":"guard","title":"Guard"}])
    );
    for text in [
        serde_json::to_string(&snapshot).unwrap(),
        serde_json::to_string(&*events.lock().unwrap()).unwrap(),
    ] {
        assert!(
            !text.contains("denyAll")
                && !text.contains("do-not-echo")
                && !text.contains("API_TOKEN_SECRET")
        );
    }
    assert!(
        hub_plugins::data_local::SqliteDataProvider::open(home.join("data/hub.sqlite3"))
            .unwrap()
            .get_config("com.example.configured-guard", "guard")
            .await
            .unwrap()
            .is_none()
    );
    // 用本轮Python Child持有真实SQLite写锁；不是替换持久层或按固定延时假装提交完成。
    let script = root.join("settings-lock.py");
    fs::write(&script, include_str!("fixtures/plugin_settings_lock.py")).unwrap();
    let ready = root.join("settings-lock-ready");
    let mut lock = OwnedDaemon(
        Command::new("python")
            .arg("-I")
            .arg("-B")
            .arg(&script)
            .arg(home.join("data/plugin-settings.sqlite3"))
            .arg(&ready)
            .env("TEMP", &root)
            .env("TMP", &root)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap(),
    );
    tokio::time::timeout(Duration::from_secs(5), async {
        while !ready.exists() {
            assert!(
                lock.0.try_wait().unwrap().is_none(),
                "settings lock fixture exited before ready"
            );
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    let final_id = uuid::Uuid::new_v4().to_string();
    let request = write(
        &final_id,
        2,
        &revised,
        json!({"denyAll":true,"label":"ordinary"}),
    );
    let (submitted, accepted) = tokio::sync::oneshot::channel();
    let worker = bridge.clone();
    let ipc = tokio::spawn(async move {
        submitted
            .send(worker.execute_request(request).await.unwrap())
            .unwrap();
        std::future::pending::<()>().await;
    });
    assert_eq!(accepted.await.unwrap()["kind"], "accepted");
    ipc.abort();
    assert!(ipc.await.unwrap_err().is_cancelled());
    let exit_bridge = bridge.clone();
    let mut exiting = tokio::spawn(async move {
        exit_bridge
            .execute(Operation::AppExit { stop_owned: false })
            .await
    });
    assert!(
        tokio::time::timeout(Duration::from_millis(150), &mut exiting)
            .await
            .is_err(),
        "SQLite真实写锁未释放，退出不可越过accepted任务"
    );
    assert!(
        !events
            .lock()
            .unwrap()
            .iter()
            .any(|event| event.kind == "operation.completed"
                && event.data["operationId"] == final_id)
    );
    std::io::Write::write_all(lock.0.stdin.as_mut().unwrap(), b"x").unwrap();
    assert_eq!(
        tokio::time::timeout(Duration::from_secs(10), exiting)
            .await
            .unwrap()
            .unwrap()
            .unwrap()["kind"],
        "exit-ready"
    );
    assert!(lock.0.wait().unwrap().success());
    let reconnected = DesktopBridge::new(home.clone(), hub.clone(), Arc::new(|_| {}));
    let saved = reconnected.execute_request(get()).await.unwrap();
    assert_eq!(saved["revision"], 3);
    assert_eq!(saved["value"], json!({"denyAll":true,"label":"ordinary"}));
    assert_eq!(
        events
            .lock()
            .unwrap()
            .iter()
            .filter(|event| event.kind == "operation.completed"
                && event.data["operationId"] == final_id)
            .count(),
        1
    );
    cli(&home, &target, &hub, &["stop"]);
    tokio::time::timeout(Duration::from_secs(10), async {
        while daemon.0.try_wait().unwrap().is_none() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    println!(
        "PASS native plugin settings: real schema/store/runtime child reload, revision/schema conflict, no ordinary snapshot/event/KV values; owned daemon stopped"
    );
}
async fn set_settings_plugin_enabled(bridge: &DesktopBridge, enabled: bool) {
    let id = uuid::Uuid::new_v4().to_string();
    bridge
        .execute(Operation::PluginSetEnabled {
            operation_id: id.clone(),
            plugin_id: "com.example.configured-guard".into(),
            enabled,
        })
        .await
        .unwrap();
    let terminal = wait_terminal(bridge, &id).await;
    assert_eq!(
        terminal["status"], "completed",
        "plugin enable/disable={terminal}"
    );
}
async fn settings_guard_call(bridge: &DesktopBridge) -> Value {
    let id = uuid::Uuid::new_v4().to_string();
    bridge
        .execute(Operation::ToolInvoke {
            invocation_id: id.clone(),
            capability: "com.example.configured.run".into(),
            input: json!({"live":true}),
            timeout_ms: Some(10_000),
        })
        .await
        .unwrap();
    wait_terminal(bridge, &id).await
}
fn isolated(root: &Path, target: &Path) {
    assert!(
        root.canonicalize()
            .unwrap()
            .starts_with(target.canonicalize().unwrap())
    );
}
fn cli(home: &Path, target: &Path, executable: &Path, args: &[&str]) {
    isolated(home, target);
    let mut child = Command::new(executable)
        .args(args)
        .arg("--json")
        .env("HUB_HOME", home)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            assert!(status.success(), "CLI failed: {args:?}");
            break;
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("CLI timed out");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}
#[tokio::test]
async fn real_bridge_queries_manages_invokes_and_closes_without_stopping_daemon() {
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let target = workspace.join("target");
    let bin = PathBuf::from(std::env::var_os("CARGO_TARGET_DIR").unwrap()).join("debug");
    assert!(bin.canonicalize().unwrap().starts_with(&target));
    let suffix = std::env::consts::EXE_SUFFIX;
    let hub = bin.join(format!("hub{suffix}"));
    let root = target
        .join("test-tmp")
        .join(format!("08-bridge-{}", uuid::Uuid::new_v4()));
    let home = root.join("home");
    let package = root.join("tool");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&package).unwrap();
    println!("FIXTURE {}", root.display());
    fs::hard_link(
        bin.join("examples")
            .join(format!("desktop_provider{suffix}")),
        package.join(format!("provider{suffix}")),
    )
    .unwrap();
    fs::write(package.join("schema.json"), r#"{"type":"object"}"#).unwrap();
    fs::write(
        package.join("hub.tool.toml"),
        format!(
            r#"
[tool]
id="com.example.bridge"
name="Bridge"
version="1.0.0"
category="integration"
[runtime]
kind="exe"
entry="provider{suffix}"
mode="daemon"
[events]
publishes=["desktop.cancelled"]
[[provides]]
name="run"
input="schema.json"
output="schema.json"
"#
        ),
    )
    .unwrap();
    let plugin_root = root.join("plugin");
    fs::create_dir_all(&plugin_root).unwrap();
    fs::hard_link(
        bin.join(format!("hub_cli_external_plugin_fixture{suffix}")),
        plugin_root.join(format!("plugin{suffix}")),
    )
    .unwrap();
    fs::write(
        plugin_root.join("hub.plugin.toml"),
        format!(
            r#"
runtime="exe"
entry="plugin{suffix}"
[plugin]
id="com.example.bridge-guard"
name="Bridge guard"
version="1.0.0"
[[implements]]
extension="middleware"
id="guard"
priority=12
"#
        ),
    )
    .unwrap();
    cli(
        &home,
        &target,
        &hub,
        &["dev", "link", plugin_root.to_str().unwrap()],
    );
    isolated(&home, &target);
    let events = Arc::new(Mutex::new(Vec::new()));
    let capture = events.clone();
    let bridge = DesktopBridge::new(
        home.clone(),
        hub.clone(),
        Arc::new(move |event| capture.lock().unwrap().push(event)),
    );
    let local_id = uuid::Uuid::new_v4().to_string();
    bridge
        .execute(Operation::ToolInstall {
            operation_id: local_id.clone(),
            source: InstallSource::Local {
                path: package.to_string_lossy().into(),
            },
        })
        .await
        .unwrap();
    let installed = wait_terminal(&bridge, &local_id).await;
    assert_eq!(installed["status"], "completed", "install={installed}");
    let log = fs::File::create(root.join("hubd.log")).unwrap();
    let mut daemon = OwnedDaemon(
        Command::new(bin.join(format!("hubd{suffix}")))
            .env("HUB_HOME", &home)
            .stdin(Stdio::null())
            .stdout(log.try_clone().unwrap())
            .stderr(log)
            .spawn()
            .unwrap(),
    );
    println!("SPAWN_OWNED hubd pid={}", daemon.0.id());
    tokio::time::timeout(Duration::from_secs(15), async {
        loop {
            if bridge.snapshot().await.is_ok_and(|snapshot| {
                serde_json::to_value(snapshot).unwrap()["status"] == "connected"
            }) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    let view = serde_json::to_value(bridge.snapshot().await.unwrap()).unwrap();
    assert_eq!(view["tools"][0]["id"], "com.example.bridge");
    assert_eq!(view["tools"][0]["category"], "integration");
    assert_eq!(
        view["tools"][0]["configuration"],
        json!({"schemaAvailable":false,"editable":false,"reason":"tool-settings-schema-not-declared"})
    );
    assert_eq!(view["tools"][0]["resources"]["reason"], "not-managed");
    assert!(view["tools"][0]["resources"]["cpuPercent"].is_null());
    assert_eq!(
        view["tools"][0]["preference"],
        json!({"pinned":false,"order":0,"visible":true})
    );
    let saved = bridge.execute_request(json!({"type":"directory.set-preferences","toolId":"com.example.bridge","pinned":true,"visible":false,"order":7})).await.unwrap();
    assert_eq!(saved["kind"], "directory-updated");
    let personal = serde_json::to_value(bridge.snapshot().await.unwrap()).unwrap();
    assert_eq!(
        personal["tools"][0]["preference"],
        json!({"pinned":true,"order":7,"visible":false})
    );
    // 隐藏只影响默认呈现，后续真实启动、调用与升级仍受原权限路径保护。
    assert_eq!(
        view["tools"][0]["capabilities"][0]["inputSchema"]["type"],
        "object"
    );
    assert_eq!(view["plugins"][0]["id"], "com.example.bridge-guard");
    assert!(
        view["settings"]["capabilities"]
            .as_array()
            .unwrap()
            .contains(&json!("tool.start")),
        "本回归必须使用含真实start实现的新hubd"
    );
    assert!(view["calls"].as_array().unwrap().is_empty());
    let start_id = uuid::Uuid::new_v4().to_string();
    let started = bridge
        .execute(Operation::ToolStart {
            operation_id: start_id.clone(),
            tool_id: "com.example.bridge".into(),
        })
        .await
        .unwrap();
    assert_eq!(started["kind"], "accepted");
    let terminal = wait_terminal(&bridge, &start_id).await;
    assert_eq!(terminal["status"], "completed", "start={terminal}");
    assert_eq!(terminal["output"]["state"], "running");
    let after_start = serde_json::to_value(bridge.snapshot().await.unwrap()).unwrap();
    let resources = &after_start["tools"][0]["resources"];
    assert_eq!(resources["ownerVersion"], "1.0.0");
    assert!(
        resources["processId"]
            .as_u64()
            .is_some_and(|pid| pid > 0 && pid != u64::from(daemon.0.id()))
    );
    assert!(uuid::Uuid::parse_str(resources["runtimeId"].as_str().unwrap()).is_ok());
    assert!(resources["cpuTimeMs"].as_u64().is_some());
    assert!(
        resources["memoryBytes"]
            .as_u64()
            .is_some_and(|bytes| bytes > 0)
    );
    assert!(resources["peakWorkingSetBytes"].as_u64() >= resources["memoryBytes"].as_u64());
    assert_eq!(resources["memoryScope"], "owned-process");
    assert_eq!(resources["memoryState"], "available");
    assert_eq!(
        after_start["settings"]["resourceMonitoring"]["memorySupported"],
        true
    );
    assert!(resources["osStartedAtMs"].is_null());
    let generation = resources["runtimeId"].clone();
    tokio::time::sleep(Duration::from_millis(1_100)).await;
    let sampled = serde_json::to_value(bridge.snapshot().await.unwrap()).unwrap();
    assert_eq!(sampled["tools"][0]["resources"]["runtimeId"], generation);
    assert!(
        sampled["tools"][0]["resources"]["cpuPercent"]
            .as_f64()
            .is_some_and(|value| value >= 0.0)
    );
    println!("OWNED_TOOL_RESOURCES {}", sampled["tools"][0]["resources"]);
    assert!(
        after_start["connectedTools"]
            .as_array()
            .unwrap()
            .contains(&json!("com.example.bridge"))
    );
    assert!(
        after_start["calls"].as_array().unwrap().is_empty(),
        "启动不能隐式试调或新增调用历史"
    );
    let invocation = uuid::Uuid::new_v4().to_string();
    let receipt = bridge
        .execute(Operation::ToolInvoke {
            invocation_id: invocation.clone(),
            timeout_ms: None,
            capability: "com.example.bridge.run".into(),
            input: json!({"live":true}),
        })
        .await
        .unwrap();
    assert_eq!(receipt["kind"], "accepted");
    assert_eq!(receipt["invocationId"], invocation);
    let terminal = wait_terminal(&bridge, &invocation).await;
    assert_eq!(terminal["status"], "completed");
    assert_eq!(terminal["output"]["echo"]["live"], true);
    assert!(events.lock().unwrap().iter().any(
        |event| event.kind == "operation.completed" && event.data["operationId"] == invocation
    ));
    assert_eq!(
        bridge
            .execute(Operation::ToolInvoke {
                invocation_id: invocation.clone(),
                capability: "com.example.bridge.run".into(),
                input: json!({}),
                timeout_ms: None
            })
            .await
            .unwrap_err()
            .code,
        "conflict"
    );
    exercise_calls(&bridge, &events).await;
    let history = serde_json::to_value(bridge.snapshot().await.unwrap()).unwrap();
    assert_eq!(history["calls"][0]["status"], "success");
    let serialized = serde_json::to_string(&history).unwrap();
    let endpoint: Value =
        serde_json::from_slice(&fs::read(home.join("run/endpoint.json")).unwrap()).unwrap();
    assert!(!serialized.contains(endpoint["token"].as_str().unwrap()));
    let plugin = history["plugins"]
        .as_array()
        .unwrap()
        .iter()
        .find(|plugin| plugin["id"].as_str().unwrap().contains("bridge-guard"))
        .unwrap();
    let id = plugin["id"].as_str().unwrap().to_owned();
    bridge
        .execute(Operation::PluginSetEnabled {
            operation_id: uuid::Uuid::new_v4().to_string(),
            plugin_id: id.clone(),
            enabled: false,
        })
        .await
        .unwrap();
    bridge.drain().await.unwrap();
    let disabled = serde_json::to_value(bridge.snapshot().await.unwrap()).unwrap();
    assert_eq!(
        disabled["plugins"]
            .as_array()
            .unwrap()
            .iter()
            .find(|plugin| plugin["id"] == id)
            .unwrap()["state"],
        "disabled"
    );
    bridge
        .execute(Operation::PluginSetEnabled {
            operation_id: uuid::Uuid::new_v4().to_string(),
            plugin_id: id,
            enabled: true,
        })
        .await
        .unwrap();
    bridge.drain().await.unwrap();
    assert_eq!(
        bridge
            .execute(Operation::ToolUninstall {
                operation_id: uuid::Uuid::new_v4().to_string(),
                tool_id: "../escape".into()
            })
            .await
            .unwrap_err()
            .code,
        "invalid_input"
    );
    // 真正本地来源通过native安装，版本历史和来源写入SQLite。
    let view = serde_json::to_value(bridge.snapshot().await.unwrap()).unwrap();
    assert_eq!(view["tools"][0]["source"]["kind"], "local");
    assert_eq!(view["tools"][0]["installedVersions"][0]["version"], "1.0.0");
    assert_eq!(view["tools"][0]["publisher"], Value::Null);
    // 升级/回滚按真实current与版本目录重查，不由事件推测。
    let manifest = package.join("hub.tool.toml");
    fs::write(
        &manifest,
        fs::read_to_string(&manifest)
            .unwrap()
            .replace("version=\"1.0.0\"", "version=\"1.1.0\""),
    )
    .unwrap();
    // 真实来源查询不安装：并发不同ID在同一事务屏障后复用缓存，不能重复来源I/O。
    let check_ids = [
        uuid::Uuid::new_v4().to_string(),
        uuid::Uuid::new_v4().to_string(),
    ];
    for id in &check_ids {
        let accepted = bridge
            .execute_request(
                json!({"type":"tool.check-update","operationId":id,"toolId":"com.example.bridge"}),
            )
            .await
            .unwrap();
        assert_eq!(accepted["kind"], "accepted");
        assert_eq!(accepted["cancellable"], false);
    }
    let checks = [
        wait_terminal(&bridge, &check_ids[0]).await,
        wait_terminal(&bridge, &check_ids[1]).await,
    ];
    for check in &checks {
        assert_eq!(check["status"], "completed", "check={check}");
        assert_eq!(check["output"]["latestVersion"], "1.1.0");
        assert_eq!(check["output"]["installedVersion"], "1.0.0");
        assert_eq!(check["output"]["updateAvailable"], true);
    }
    assert_eq!(
        checks
            .iter()
            .filter(|check| check["output"]["cached"] == true)
            .count(),
        1
    );
    let checked = serde_json::to_value(bridge.snapshot().await.unwrap()).unwrap();
    assert_eq!(checked["tools"][0]["version"], "1.0.0");
    assert_eq!(checked["tools"][0]["latestVersion"], "1.1.0");
    assert_eq!(checked["tools"][0]["updateCheck"]["status"], "available");
    assert!(!home.join("releases/com.example.bridge/1.1.0").exists());
    assert!(
        events
            .lock()
            .unwrap()
            .iter()
            .any(|event| event.kind == "tool.update-checked"
                && event.data["updateAvailable"] == true)
    );
    let upgrade = uuid::Uuid::new_v4().to_string();
    let receipt = bridge
        .execute(Operation::ToolUpgrade {
            operation_id: upgrade.clone(),
            tool_id: "com.example.bridge".into(),
        })
        .await
        .unwrap();
    assert_eq!(receipt["cancellable"], false);
    assert_eq!(receipt["cancelReason"], "transaction-not-cancellable");
    let upgraded = wait_terminal(&bridge, &upgrade).await;
    assert_eq!(upgraded["status"], "completed");
    assert_eq!(upgraded["output"]["restartRequired"], true);
    let view = serde_json::to_value(bridge.snapshot().await.unwrap()).unwrap();
    assert_eq!(view["tools"][0]["version"], "1.1.0");
    assert_eq!(
        view["tools"][0]["resources"]["reason"],
        "runtime-version-mismatch"
    );
    assert!(view["tools"][0]["resources"]["cpuPercent"].is_null());
    assert!(view["tools"][0]["resources"]["memoryBytes"].is_null());
    assert!(view["tools"][0]["resources"]["peakWorkingSetBytes"].is_null());
    assert_eq!(view["tools"][0]["latestVersion"], Value::Null);
    assert_eq!(view["tools"][0]["updateAvailable"], Value::Null);
    assert_eq!(view["tools"][0]["updateCheck"]["status"], "not-checked");
    let current_check = uuid::Uuid::new_v4().to_string();
    bridge.execute_request(json!({"type":"tool.check-update","operationId":current_check,"toolId":"com.example.bridge"})).await.unwrap();
    let current = wait_terminal(&bridge, &current_check).await;
    assert_eq!(current["status"], "completed", "check={current}");
    assert_eq!(current["output"]["cached"], false);
    assert_eq!(current["output"]["updateAvailable"], false);
    assert_eq!(current["output"]["updateCheck"]["status"], "current");
    assert_eq!(
        view["tools"][0]["preference"],
        json!({"pinned":true,"order":7,"visible":false})
    );
    // 复用daemon仍有同名旧能力；catalog存在不能证明运行版本就是已安装版本。
    assert_eq!(view["tools"][0]["restartRequired"], false);
    assert_eq!(
        view["tools"][0]["installedVersions"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert!(
        home.join("releases/com.example.bridge/1.1.0/hub.tool.toml")
            .is_file()
    );
    let rollback = uuid::Uuid::new_v4().to_string();
    bridge
        .execute(Operation::ToolRollback {
            operation_id: rollback.clone(),
            tool_id: "com.example.bridge".into(),
        })
        .await
        .unwrap();
    let rolled_back = wait_terminal(&bridge, &rollback).await;
    assert_eq!(rolled_back["status"], "completed");
    assert_eq!(rolled_back["output"]["restartRequired"], true);
    println!(
        "PASS reused daemon upgrade/rollback restartRequired=true; catalog flag=false is not running-version proof"
    );
    assert_eq!(
        serde_json::to_value(bridge.snapshot().await.unwrap()).unwrap()["tools"][0]["version"],
        "1.0.0"
    );
    bridge.drain().await.unwrap();
    drop(bridge);
    assert!(daemon.0.try_wait().unwrap().is_none());
    let reused = DesktopBridge::new(home.clone(), hub.clone(), Arc::new(|_| {}));
    assert_eq!(
        reused.stop_owned_daemon().await.unwrap_err().code,
        "permission"
    );
    let check = uuid::Uuid::new_v4().to_string();
    reused
        .execute(Operation::ToolInvoke {
            invocation_id: check.clone(),
            capability: "com.example.bridge.run".into(),
            input: json!({"afterClose":true}),
            timeout_ms: None,
        })
        .await
        .unwrap();
    assert_eq!(wait_terminal(&reused, &check).await["status"], "completed");
    reused.drain().await.unwrap();
    cli(&home, &target, &hub, &["stop"]);
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        if let Some(status) = daemon.0.try_wait().unwrap() {
            assert!(status.success());
            break;
        }
        assert!(Instant::now() < deadline);
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let log = fs::File::create(root.join("hubd-restart.log")).unwrap();
    daemon.0 = Command::new(bin.join(format!("hubd{suffix}")))
        .env("HUB_HOME", &home)
        .stdin(Stdio::null())
        .stdout(log.try_clone().unwrap())
        .stderr(log)
        .spawn()
        .unwrap();
    println!("SPAWN_OWNED restart hubd pid={}", daemon.0.id());
    let restarted = DesktopBridge::new(home.clone(), hub.clone(), Arc::new(|_| {}));
    tokio::time::timeout(Duration::from_secs(15), async {
        loop {
            if restarted.snapshot().await.is_ok_and(|snapshot| {
                serde_json::to_value(snapshot).unwrap()["status"] == "connected"
            }) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    let view = serde_json::to_value(restarted.snapshot().await.unwrap()).unwrap();
    assert_eq!(view["activeCalls"].as_array().unwrap().len(), 0);
    assert_eq!(view["tools"][0]["version"], "1.0.0");
    assert_eq!(view["tools"][0]["source"]["kind"], "local");
    assert_eq!(
        view["tools"][0]["installedVersions"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    cli(&home, &target, &hub, &["stop"]);
    let deadline = Instant::now() + Duration::from_secs(15);
    while daemon.0.try_wait().unwrap().is_none() {
        assert!(Instant::now() < deadline);
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let uninstall = uuid::Uuid::new_v4().to_string();
    restarted
        .execute(Operation::ToolUninstall {
            operation_id: uninstall.clone(),
            tool_id: "com.example.bridge".into(),
        })
        .await
        .unwrap();
    let terminal = wait_terminal(&restarted, &uninstall).await;
    assert_eq!(terminal["status"], "completed", "uninstall={terminal}");
    assert!(!home.join("releases/com.example.bridge/1.0.0").exists());
    assert!(!home.join("releases/com.example.bridge/1.1.0").exists());
    assert!(
        serde_json::to_value(restarted.snapshot().await.unwrap()).unwrap()["tools"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    restarted.drain().await.unwrap();
    println!(
        "PASS native local install/upgrade/rollback/uninstall/SQLite version history/source/restart; owned daemon generations reaped"
    );
    println!(
        "PASS real snapshot/plugin management/invoke/history/no token/bridge close leaves hubd alive; owned daemon reaped"
    );
}

#[tokio::test]
async fn real_bridge_update_unknown_error_and_cached_failure_do_not_mutate_installation() {
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let root = workspace
        .join("target/test-tmp")
        .join(format!("update-errors-{}", uuid::Uuid::new_v4()));
    let home = root.join("home");
    fs::create_dir_all(home.join("data")).unwrap();
    let source = root.join("catalog/source");
    let broken = root.join("invalid/broken");
    fs::create_dir_all(&source).unwrap();
    fs::create_dir_all(&broken).unwrap();
    let manifest = "[tool]\nid='com.example.other'\nname='Other'\nversion='1.2.0'\n[runtime]\nkind='exe'\nentry='tool.exe'\nmode='oneshot'\n[[provides]]\nname='run'\ninput='schema.json'\noutput='schema.json'\n";
    fs::write(source.join("hub.tool.toml"), manifest).unwrap();
    fs::write(source.join("schema.json"), "{}").unwrap();
    // 原始诊断中的secret不能穿透BridgeError/事件。没有向系统store写任何凭据。
    fs::write(
        broken.join("hub.tool.toml"),
        "invalid='FIXTURE_SECRET'\n[tool",
    )
    .unwrap();
    let provider =
        hub_plugins::data_local::SqliteDataProvider::open(home.join("data/hub.sqlite3")).unwrap();
    provider
        .record_install(
            "com.example.update",
            "1.0.0",
            Some("fixture-artifact"),
            true,
        )
        .await
        .unwrap();
    let before = serde_json::to_value(provider.directory_query().await.unwrap()).unwrap();
    provider
        .set_config(
            "com.hub.desktop",
            "com.example.update",
            &json!({"kind":"local","location":source,"authMode":"auto"}),
        )
        .await
        .unwrap();
    let bin = PathBuf::from(std::env::var_os("CARGO_TARGET_DIR").unwrap()).join("debug");
    let events = Arc::new(Mutex::new(Vec::<UiEvent>::new()));
    let capture = events.clone();
    let bridge = DesktopBridge::new(
        home.clone(),
        bin.join(format!("hub{}", std::env::consts::EXE_SUFFIX)),
        Arc::new(move |event| capture.lock().unwrap().push(event)),
    );
    let unknown = uuid::Uuid::new_v4().to_string();
    bridge
        .execute_request(
            json!({"type":"tool.check-update","operationId":unknown,"toolId":"com.example.update"}),
        )
        .await
        .unwrap();
    bridge.drain().await.unwrap();
    let terminal = events
        .lock()
        .unwrap()
        .iter()
        .find(|event| event.kind == "operation.completed" && event.data["operationId"] == unknown)
        .unwrap()
        .data
        .clone();
    assert_eq!(terminal["output"]["updateCheck"]["status"], "unknown");
    assert_eq!(terminal["output"]["latestVersion"], Value::Null);
    assert_eq!(terminal["output"]["updateAvailable"], Value::Null);
    provider
        .set_config(
            "com.hub.desktop",
            "com.example.update",
            &json!({"kind":"local","location":broken,"authMode":"auto"}),
        )
        .await
        .unwrap();
    let failed = uuid::Uuid::new_v4().to_string();
    bridge
        .execute_request(
            json!({"type":"tool.check-update","operationId":failed,"toolId":"com.example.update"}),
        )
        .await
        .unwrap();
    bridge.drain().await.unwrap();
    assert!(
        events
            .lock()
            .unwrap()
            .iter()
            .any(|event| event.kind == "operation.failed"
                && event.data["operationId"] == failed
                && event.data["status"] == "failed")
    );
    let failure_event = events
        .lock()
        .unwrap()
        .iter()
        .rev()
        .find(|event| event.kind == "tool.update-checked")
        .unwrap()
        .data
        .clone();
    assert_eq!(failure_event["updateCheck"]["status"], "error");
    assert_eq!(failure_event["cached"], false);
    // 修好原路径也不能绕过短期失败缓存；没有force或自动重试。
    fs::write(
        broken.join("hub.tool.toml"),
        manifest.replace("com.example.other", "com.example.update"),
    )
    .unwrap();
    fs::write(broken.join("schema.json"), "{}").unwrap();
    let cached = uuid::Uuid::new_v4().to_string();
    bridge
        .execute_request(
            json!({"type":"tool.check-update","operationId":cached,"toolId":"com.example.update"}),
        )
        .await
        .unwrap();
    bridge.drain().await.unwrap();
    let cached_event = events
        .lock()
        .unwrap()
        .iter()
        .rev()
        .find(|event| event.kind == "tool.update-checked")
        .unwrap()
        .data
        .clone();
    assert_eq!(cached_event["cached"], true);
    assert_eq!(cached_event["updateCheck"], failure_event["updateCheck"]);
    assert_eq!(cached_event["updateAvailable"], Value::Null);
    assert!(
        !serde_json::to_string(&*events.lock().unwrap())
            .unwrap()
            .contains("FIXTURE_SECRET")
    );
    assert_eq!(
        serde_json::to_value(provider.directory_query().await.unwrap()).unwrap(),
        before
    );
    assert!(!home.join("releases/com.example.update/1.2.0").exists());
    assert!(
        !home.join("run/endpoint.json").exists(),
        "查询不能启动daemon"
    );
    println!(
        "PASS actual native query: unknown != current; sanitized failure cached; source identity change; no installation/start; fixture {}",
        root.display()
    );
}

#[test]
fn requests_reject_rpc_shell_paths_credentials_and_unknown_fields() {
    for request in [
        json!({"type":"rpc","method":"hub.admin.stop"}),
        json!({"type":"snapshot.refresh","token":"x"}),
        json!({"type":"shell","command":"calc"}),
    ] {
        assert!(serde_json::from_value::<Operation>(request).is_err());
    }
    for url in [
        "http://github.com/a/b",
        "https://secret@github.com/a/b",
        "https://github.com.evil/a/b",
        "https://github.com/a/b?token=secret",
        "https://github.com/a/b/tree/main",
    ] {
        assert!(
            InstallSource::Github {
                url: url.into(),
                revision: None,
                auth_mode: hub_plugins::source_github::GithubAuthMode::Auto,
            }
            .github_source()
            .is_err()
        );
    }
    assert_eq!(
        InstallSource::Github {
            url: "https://github.com/a/b".into(),
            revision: Some("feature/one".into()),
            auth_mode: hub_plugins::source_github::GithubAuthMode::Auto,
        }
        .github_source()
        .unwrap(),
        "https://github.com/a/b#feature/one"
    );
}

async fn wait_terminal(bridge: &DesktopBridge, id: &str) -> Value {
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            let snapshot = serde_json::to_value(bridge.snapshot().await.unwrap()).unwrap();
            if let Some(record) = snapshot["operations"]
                .as_array()
                .unwrap()
                .iter()
                .find(|record| record["id"] == id && !record["finishedAt"].is_null())
            {
                if record["type"] != "tool.invoke" {
                    assert_ne!(
                        snapshot["settings"]["reconciling"], true,
                        "事务终态可见时必须已释放锁，不能只返回旧目录缓存"
                    );
                }
                return record.clone();
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("native terminal deadline")
}
async fn exercise_calls(bridge: &DesktopBridge, events: &Arc<Mutex<Vec<UiEvent>>>) {
    let endpoint: hub_sdk_rust::EndpointInfo =
        serde_json::from_slice(&fs::read(bridge.home().join("run/endpoint.json")).unwrap())
            .unwrap();
    let observer = hub_sdk_rust::HubClient::connect(
        &format!("{}:{}", endpoint.host, endpoint.port),
        &endpoint.token,
        "com.hub.cli",
        endpoint.version,
    )
    .await
    .unwrap();
    let cancelled = Arc::new(Mutex::new(Vec::new()));
    let capture = cancelled.clone();
    observer
        .on_event("desktop.cancelled", move |event| {
            capture.lock().unwrap().push(event.data);
        })
        .await
        .unwrap();
    let slow = uuid::Uuid::new_v4().to_string();
    let receipt = bridge
        .execute(Operation::ToolInvoke {
            invocation_id: slow.clone(),
            capability: "com.example.bridge.run".into(),
            input: json!({"mode":"slow","probe":slow}),
            timeout_ms: Some(5000),
        })
        .await
        .unwrap();
    assert_eq!(receipt["cancellable"], true);
    // 有界握手：provider progress证明慢调用真实进入执行，再取消。
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            if events
                .lock()
                .unwrap()
                .iter()
                .any(|e| e.kind == "operation.progress" && e.data["operationId"] == slow)
            {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    let snapshot = serde_json::to_value(bridge.snapshot().await.unwrap()).unwrap();
    assert!(
        snapshot["activeCalls"]
            .as_array()
            .unwrap()
            .iter()
            .any(|call| call["id"] == slow)
    );
    let healthy = uuid::Uuid::new_v4().to_string();
    bridge
        .execute(Operation::ToolInvoke {
            invocation_id: healthy.clone(),
            capability: "com.example.bridge.run".into(),
            input: json!({"healthy":true}),
            timeout_ms: None,
        })
        .await
        .unwrap();
    assert_eq!(wait_terminal(bridge, &healthy).await["status"], "completed");
    assert_progress_order(events, &healthy, true);
    assert_eq!(
        events
            .lock()
            .unwrap()
            .iter()
            .filter(|event| event.kind == "operation.log" && event.data["operationId"] == healthy)
            .count(),
        1,
        "正常success保持2progress/1log合同"
    );
    let cancel = bridge
        .execute(Operation::CallCancel {
            invocation_id: slow.clone(),
        })
        .await
        .unwrap();
    assert_eq!(cancel["kind"], "cancel-requested");
    assert_eq!(wait_terminal(bridge, &slow).await["status"], "cancelled");
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if cancelled
                .lock()
                .unwrap()
                .iter()
                .any(|event: &Value| event["probe"] == slow)
            {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("provider cancellation event must actually arrive");
    observer.close().await;
    assert_eq!(
        bridge
            .execute(Operation::CallCancel {
                invocation_id: slow.clone()
            })
            .await
            .unwrap()["kind"],
        "terminal"
    );
    for (mode, timeout, status, code) in [
        ("error", 5000, "failed", "invalid_input"),
        ("slow", 150, "failed", "timeout"),
        ("logs", 10000, "completed", ""),
    ] {
        let id = uuid::Uuid::new_v4().to_string();
        bridge
            .execute(Operation::ToolInvoke {
                invocation_id: id.clone(),
                capability: "com.example.bridge.run".into(),
                input: json!({"mode":mode}),
                timeout_ms: Some(timeout),
            })
            .await
            .unwrap();
        let terminal = wait_terminal(bridge, &id).await;
        assert_eq!(
            terminal["status"], status,
            "mode={mode} terminal={terminal}"
        );
        assert_progress_order(events, &id, mode == "logs");
        if !code.is_empty() {
            assert_eq!(terminal["error"]["code"], code);
        }
        let logs = bridge
            .execute(Operation::CallLogs { invocation_id: id })
            .await
            .unwrap();
        assert!(!logs["entries"].as_array().unwrap().is_empty());
        if mode == "logs" {
            assert_eq!(logs["truncated"], true);
            assert!(logs["dropped"].as_u64().unwrap() > 0);
            assert!(logs["entries"].as_array().unwrap().len() <= 200);
            assert!(serde_json::to_vec(&logs["entries"]).unwrap().len() <= 256 * 1024 + 201);
            assert!(
                logs["entries"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|log| log["message"].as_str().unwrap().len() <= 16 * 1024)
            );
        }
    }
    let captured = events.lock().unwrap();
    assert!(captured.windows(2).all(
        |pair| pair[0].session_id == pair[1].session_id && pair[0].sequence < pair[1].sequence
    ));
    for event in captured
        .iter()
        .filter(|event| event.kind == "operation.completed")
    {
        let terminal_index = captured
            .iter()
            .position(|e| e.sequence == event.sequence)
            .unwrap();
        assert!(!captured[terminal_index + 1..].iter().any(|later| matches!(
            later.kind.as_str(),
            "operation.progress" | "operation.log"
        ) && later.data["operationId"]
            == event.data["operationId"]));
    }
    println!(
        "PASS UUID accepted/concurrent healthy caller/cancel/timeout/error/log quotas/session sequence/final notification order"
    );
}

fn assert_progress_order(events: &Arc<Mutex<Vec<UiEvent>>>, id: &str, completed: bool) {
    let events = events.lock().unwrap();
    let own: Vec<_> = events
        .iter()
        .filter(|event| event.data["operationId"] == id)
        .collect();
    let progress: Vec<_> = own
        .iter()
        .filter(|event| event.kind == "operation.progress")
        .map(|event| {
            (
                event.data["progress"].clone(),
                event.data["message"].clone(),
            )
        })
        .collect();
    let expected = if completed {
        vec![
            (json!(0.25), json!("started")),
            (json!(1.0), json!("finished")),
        ]
    } else {
        vec![(json!(0.25), json!("started"))]
    };
    assert_eq!(
        progress, expected,
        "GUI4 native进度必须保持provider源顺序：id={id}"
    );
    let terminal = own
        .iter()
        .position(|event| {
            matches!(
                event.kind.as_str(),
                "operation.completed" | "operation.failed" | "operation.cancelled"
            )
        })
        .unwrap();
    assert!(
        own[terminal + 1..]
            .iter()
            .all(|event| !matches!(event.kind.as_str(), "operation.progress" | "operation.log"))
    );
    println!(
        "GUI4_NATIVE_PROGRESS id={id} ordered={progress:?} terminal_seq={}",
        own[terminal].sequence
    );
}

struct OwnedDesktop(DesktopBridge);
#[derive(Clone, Default)]
struct TerminalObserver {
    events: Arc<Mutex<Vec<UiEvent>>>,
    changed: Arc<tokio::sync::Notify>,
}
impl TerminalObserver {
    fn sink(&self) -> hub_app::EventSink {
        let observer = self.clone();
        Arc::new(move |event| {
            observer.events.lock().unwrap().push(event);
            observer.changed.notify_one();
        })
    }
    async fn committed_snapshots(
        &self,
        bridge: &DesktopBridge,
        id: &str,
        version: Option<&str>,
    ) -> Value {
        let terminal = tokio::time::timeout(Duration::from_secs(20), async {
            loop {
                let terminal = self
                    .events
                    .lock()
                    .unwrap()
                    .iter()
                    .find(|event| {
                        event.data["operationId"] == id
                            && matches!(
                                event.kind.as_str(),
                                "operation.completed" | "operation.failed"
                            )
                    })
                    .cloned();
                if let Some(terminal) = terminal {
                    break terminal;
                }
                self.changed.notified().await;
            }
        })
        .await
        .unwrap();
        assert_eq!(terminal.kind, "operation.completed", "{terminal:?}");
        // 第一读取在真实TCP握手处让出；第二个必须读同一已提交目录，不能借旧cache。
        let (first, second) = tokio::join!(bridge.snapshot(), bridge.snapshot());
        for view in [first.unwrap(), second.unwrap()] {
            let view = serde_json::to_value(view).unwrap();
            assert!(view["sequence"].as_u64().unwrap() >= terminal.sequence);
            let tool = view["tools"]
                .as_array()
                .unwrap()
                .iter()
                .find(|tool| tool["id"] == "com.example.owned");
            assert_eq!(
                tool.and_then(|tool| tool["version"].as_str()),
                version,
                "终态后并发快照不能返回旧目录：{view}"
            );
            assert_ne!(
                view["settings"]["reconciling"], true,
                "非事务读取不能误回退缓存"
            );
        }
        terminal.data
    }
}
impl Drop for OwnedDesktop {
    fn drop(&mut self) {
        let bridge = self.0.clone();
        // 只关闭本测试bridge记录的Child；失败时不按PID/进程名扩大处理。
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Runtime::new().unwrap();
            runtime
                .block_on(bridge.stop_owned_daemon())
                .expect("only owned desktop daemon must stop and be reaped");
            println!("OWNED_DESKTOP_REAPED");
        })
        .join()
        .unwrap();
    }
}
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn owned_daemon_refreshes_new_install_and_reused_bridge_cannot_stop_it() {
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let target = workspace.join("target");
    let bin = PathBuf::from(std::env::var_os("CARGO_TARGET_DIR").unwrap()).join("debug");
    let root = target
        .join("test-tmp")
        .join(format!("personal-owned-{}", uuid::Uuid::new_v4()));
    let home = root.join("home");
    let package = root.join("package");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&package).unwrap();
    isolated(&home, &target);
    assert!(bin.canonicalize().unwrap().starts_with(&target));
    let suffix = std::env::consts::EXE_SUFFIX;
    fs::hard_link(
        bin.join("examples")
            .join(format!("desktop_provider{suffix}")),
        package.join(format!("provider{suffix}")),
    )
    .unwrap();
    fs::write(package.join("schema.json"), r#"{"type":"object"}"#).unwrap();
    fs::write(
        package.join("hub.tool.toml"),
        format!(
            r#"
[tool]
id="com.example.owned"
name="Owned"
version="1.0.0"
[runtime]
kind="exe"
entry="provider{suffix}"
mode="daemon"
[events]
publishes=["desktop.cancelled"]
[[provides]]
name="run"
input="schema.json"
output="schema.json"
"#
        ),
    )
    .unwrap();
    let hub = bin.join(format!("hub{suffix}"));
    let observer = TerminalObserver::default();
    let owner = OwnedDesktop(DesktopBridge::new(
        home.clone(),
        hub.clone(),
        observer.sink(),
    ));
    owner.0.ensure_daemon().await.unwrap();
    let before = owner.0.daemon_info().await;
    assert_eq!(before["ownership"], "owned");
    println!(
        "OWNED_PID_BEFORE {} FIXTURE {}",
        before["processId"],
        root.display()
    );
    let reused = DesktopBridge::new(home.clone(), hub.clone(), Arc::new(|_| {}));
    reused.ensure_daemon().await.unwrap();
    assert_eq!(reused.daemon_info().await["canStop"], false);
    assert_eq!(
        reused.stop_owned_daemon().await.unwrap_err().code,
        "permission"
    );
    fs::write(
        home.join("trusted-keys.json"),
        r#"{"trusted_keys":{},"require_signature":true}"#,
    )
    .unwrap();
    let denied = uuid::Uuid::new_v4().to_string();
    owner
        .0
        .execute(Operation::ToolInstall {
            operation_id: denied.clone(),
            source: InstallSource::Local {
                path: package.to_string_lossy().into(),
            },
        })
        .await
        .unwrap();
    let rejected = wait_terminal(&owner.0, &denied).await;
    assert_eq!(rejected["status"], "failed");
    assert_eq!(rejected["error"]["code"], "signature_error");
    assert!(!home.join("releases/com.example.owned").exists());
    let provider =
        hub_plugins::data_local::SqliteDataProvider::open(home.join("data/hub.sqlite3")).unwrap();
    assert!(provider.current_versions().await.unwrap().is_empty());
    fs::write(
        home.join("trusted-keys.json"),
        r#"{"trusted_keys":{},"require_signature":false}"#,
    )
    .unwrap();
    assert!(
        serde_json::to_value(owner.0.snapshot().await.unwrap()).unwrap()["tools"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    let id = uuid::Uuid::new_v4().to_string();
    owner
        .0
        .execute(Operation::ToolInstall {
            operation_id: id.clone(),
            source: InstallSource::Local {
                path: package.to_string_lossy().into(),
            },
        })
        .await
        .unwrap();
    // 只通过事件等提交，避免等待助手先刷新cache而掩盖竞态。
    let installed = observer
        .committed_snapshots(&owner.0, &id, Some("1.0.0"))
        .await;
    assert_eq!(installed["status"], "completed", "{installed}");
    assert_eq!(installed["output"]["restartRequired"], false);
    let after = owner.0.daemon_info().await;
    assert_eq!(after["ownership"], "owned");
    assert_ne!(before["processId"], after["processId"]);
    println!(
        "OWNED_PID_AFTER {} old owned Child waited/reaped",
        after["processId"]
    );
    let call = uuid::Uuid::new_v4().to_string();
    owner
        .0
        .execute(Operation::ToolInvoke {
            invocation_id: call.clone(),
            capability: "com.example.owned.run".into(),
            input: json!({"liveInstall":true}),
            timeout_ms: None,
        })
        .await
        .unwrap();
    assert_eq!(
        wait_terminal(&owner.0, &call).await["output"]["echo"]["liveInstall"],
        true
    );
    let manifest = package.join("hub.tool.toml");
    fs::write(
        &manifest,
        fs::read_to_string(&manifest)
            .unwrap()
            .replace("version=\"1.0.0\"", "version=\"1.1.0\""),
    )
    .unwrap();
    for (operation, expected) in [
        (
            Operation::ToolUpgrade {
                operation_id: uuid::Uuid::new_v4().to_string(),
                tool_id: "com.example.owned".into(),
            },
            Some("1.1.0"),
        ),
        (
            Operation::ToolRollback {
                operation_id: uuid::Uuid::new_v4().to_string(),
                tool_id: "com.example.owned".into(),
            },
            Some("1.0.0"),
        ),
    ] {
        let receipt = owner.0.execute(operation).await.unwrap();
        let terminal = observer
            .committed_snapshots(&owner.0, receipt["operationId"].as_str().unwrap(), expected)
            .await;
        assert_eq!(terminal["status"], "completed", "{terminal}");
        assert_eq!(terminal["output"]["restartRequired"], false);
    }
    let call = uuid::Uuid::new_v4().to_string();
    owner
        .0
        .execute(Operation::ToolInvoke {
            invocation_id: call.clone(),
            capability: "com.example.owned.run".into(),
            input: json!({"afterRollback":true}),
            timeout_ms: None,
        })
        .await
        .unwrap();
    assert_eq!(wait_terminal(&owner.0, &call).await["status"], "completed");
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // 本测试显式持有无FILE_SHARE_DELETE的目录句柄，确定性阻止卸载的rename。
        let held_directory = fs::OpenOptions::new()
            .read(true)
            .share_mode(3)
            .custom_flags(0x0200_0000)
            .open(home.join("releases/com.example.owned"))
            .unwrap();
        let blocked = uuid::Uuid::new_v4().to_string();
        owner
            .0
            .execute(Operation::ToolUninstall {
                operation_id: blocked.clone(),
                tool_id: "com.example.owned".into(),
            })
            .await
            .unwrap();
        let rejected = wait_terminal(&owner.0, &blocked).await;
        println!("NB1_HELD_DIRECTORY_FAILURE {rejected}");
        assert_eq!(rejected["status"], "unknown", "{rejected}");
        assert_eq!(rejected["error"]["code"], "storage_error");
        let message = rejected["error"]["message"].as_str().unwrap();
        assert!(
            message.contains("stage=uninstall") && message.contains("os_code="),
            "缺少安全诊断：{message}"
        );
        assert_eq!(
            provider
                .current_version("com.example.owned")
                .await
                .unwrap()
                .as_deref(),
            Some("1.0.0")
        );
        assert!(
            home.join("releases/com.example.owned/1.0.0/provider.exe")
                .exists()
        );
        assert!(
            provider
                .pending_install_operations()
                .await
                .unwrap()
                .is_empty(),
            "本壳重启应已按prepared journal保留旧版本并清退日志"
        );
        assert_eq!(owner.0.daemon_info().await["ownership"], "owned");
        drop(held_directory);
        // 释放本测试句柄后由用户发起全新操作；不是后台自动重试/改写unknown。
        // 重新真实拉起provider，恢复最初“刚完成调用即卸载”的条件，不能只卸载空闲daemon。
        let resumed = uuid::Uuid::new_v4().to_string();
        owner
            .0
            .execute(Operation::ToolInvoke {
                invocation_id: resumed.clone(),
                capability: "com.example.owned.run".into(),
                input: json!({"afterHeldDirectoryRecovery":true}),
                timeout_ms: None,
            })
            .await
            .unwrap();
        assert_eq!(
            wait_terminal(&owner.0, &resumed).await["status"],
            "completed"
        );
    }
    let uninstall = uuid::Uuid::new_v4().to_string();
    owner
        .0
        .execute(Operation::ToolUninstall {
            operation_id: uninstall.clone(),
            tool_id: "com.example.owned".into(),
        })
        .await
        .unwrap();
    let removed = observer
        .committed_snapshots(&owner.0, &uninstall, None)
        .await;
    assert_eq!(removed["status"], "completed", "{removed}");
    assert_eq!(removed["output"]["restartRequired"], false);
    assert!(provider.current_versions().await.unwrap().is_empty());
    assert!(!home.join("releases/com.example.owned").exists());
    owner.0.drain().await.unwrap();
    let error = owner
        .0
        .execute_request(json!({"type":"shell","command":"calc"}))
        .await
        .unwrap_err();
    assert_eq!(error.code, "unavailable");
    assert_eq!(error.operation, "shell");
    assert_eq!(
        owner
            .0
            .execute_request(json!({"type":"snapshot.refresh","token":"fake"}))
            .await
            .unwrap_err()
            .code,
        "invalid_input"
    );
    // Drop守卫关闭本壳拥有的新daemon；不会停止reused所指的任何其它实例。
    println!(
        "PASS owned daemon PID/endpoint identity/refresh/reused stop refusal/live newly installed invoke"
    );
}
