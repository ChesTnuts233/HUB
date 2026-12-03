//! 可安装目录真实CLI/SQLite链；只用target新fixture，不启动daemon或触系统store。
use hub_app::{DesktopBridge, UiEvent};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

fn package(root: &Path, name: &str, version: &str, category: &str) {
    let package = root.join(name);
    fs::create_dir_all(&package).unwrap();
    fs::write(
        package.join("tool.bin"),
        format!("fixture-{name}-{version}"),
    )
    .unwrap();
    fs::write(package.join("schema.json"), r#"{"type":"object"}"#).unwrap();
    fs::write(package.join("hub.tool.toml"),format!("[tool]\nid='com.example.{name}'\nname='{name}'\nversion='{version}'\ncategory='{category}'\n[runtime]\nkind='exe'\nentry='tool.bin'\nmode='oneshot'\n[[provides]]\nname='run'\ninput='schema.json'\noutput='schema.json'\n")).unwrap();
}
async fn accepted(
    bridge: &DesktopBridge,
    events: &Arc<Mutex<Vec<UiEvent>>>,
    mut request: Value,
) -> Value {
    let id = uuid::Uuid::new_v4().to_string();
    request["operationId"] = json!(id);
    let receipt = bridge.execute_request(request).await.unwrap();
    assert_eq!(receipt["kind"], "accepted");
    tokio::time::timeout(Duration::from_secs(45), async {
        loop {
            if let Some(event) = events
                .lock()
                .unwrap()
                .iter()
                .find(|event| {
                    matches!(
                        event.kind.as_str(),
                        "operation.completed" | "operation.failed"
                    ) && event.data["operationId"] == id
                })
                .cloned()
            {
                return json!({"type":event.kind,"data":event.data});
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("catalog terminal deadline")
}

type Events = Arc<Mutex<Vec<UiEvent>>>;
async fn observe(
    bridge: &DesktopBridge,
    events: &Events,
    home: &Path,
    source: &Path,
) -> (String, Value) {
    let empty = bridge
        .execute_request(json!({"type":"catalog.get"}))
        .await
        .unwrap();
    assert!(empty["sources"].as_array().unwrap().is_empty());
    let added=accepted(bridge,events,json!({"type":"catalog.source.add","source":{"kind":"local","location":source.canonicalize().unwrap().to_str().unwrap()}})).await;
    assert_eq!(added["type"], "operation.completed", "{added}");
    let initial = bridge
        .execute_request(json!({"type":"catalog.get"}))
        .await
        .unwrap();
    let source_id = initial["sources"][0]["sourceId"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(initial["sources"][0]["status"], "not-refreshed");
    assert!(
        initial["items"].as_array().unwrap().is_empty(),
        "添加来源不暗刷"
    );
    let fresh = accepted(
        bridge,
        events,
        json!({"type":"catalog.refresh","sourceId":source_id}),
    )
    .await;
    assert_eq!(fresh["type"], "operation.completed", "{fresh}");
    assert_eq!(fresh["data"]["output"]["status"], "ready", "{fresh}");
    let directory = bridge
        .execute_request(json!({"type":"catalog.get"}))
        .await
        .unwrap();
    assert_eq!(
        directory["items"].as_array().unwrap().len(),
        2,
        "不是已安装SQLite目录"
    );
    assert_eq!(directory["items"][0]["category"], "media");
    assert!(
        directory["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|item| item["installed"] == false && item["installable"] == true)
    );
    assert!(
        !home.join("releases/com.example.cataloga").exists(),
        "刷新不安装"
    );
    let saved=accepted(bridge,events,json!({"type":"catalog.set-preferences","toolId":"com.example.cataloga","preference":{"pinned":true,"visible":false,"order":7}})).await;
    assert_eq!(saved["type"], "operation.completed", "{saved}");
    let sorted = bridge
        .execute_request(json!({"type":"catalog.get"}))
        .await
        .unwrap();
    assert_eq!(sorted["items"][0]["toolId"], "com.example.cataloga");
    assert_eq!(
        sorted["items"][0]["preference"]["visible"], false,
        "隐藏不丢项"
    );

    (source_id, sorted)
}
async fn install_selected(
    bridge: &DesktopBridge,
    events: &Events,
    home: &Path,
    sorted: &Value,
    source_id: &str,
) -> Value {
    let item = &sorted["items"][0];
    let selection = json!({"kind":"catalog","sourceId":source_id,"observationId":item["observationId"],"toolId":item["toolId"],"version":item["version"]});
    let wrong=accepted(bridge,events,json!({"type":"tool.install","source":{"kind":"catalog","sourceId":source_id,"observationId":uuid::Uuid::new_v4(),"toolId":item["toolId"],"version":item["version"]}})).await;
    assert_eq!(wrong["type"], "operation.failed");
    let installed = accepted(
        bridge,
        events,
        json!({"type":"tool.install","source":selection}),
    )
    .await;
    assert_eq!(installed["type"], "operation.completed", "{installed}");
    assert!(
        home.join("releases/com.example.cataloga/1.0.0/hub.artifact.json")
            .is_file()
    );
    assert!(
        !home.join("releases/com.example.catalogb").exists(),
        "只装明确选择的候选"
    );
    // 新目录安装入口不能绕过既有签名策略；只改本轮新home。
    fs::write(
        home.join("trusted-keys.json"),
        r#"{"trusted_keys":{},"require_signature":true}"#,
    )
    .unwrap();
    let second = sorted["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["toolId"] == "com.example.catalogb")
        .unwrap();
    let unsigned=accepted(bridge,events,json!({"type":"tool.install","source":{"kind":"catalog","sourceId":source_id,"observationId":second["observationId"],"toolId":second["toolId"],"version":second["version"]}})).await;
    assert_eq!(
        unsigned["type"], "operation.failed",
        "未签名候选不能借目录身份安装：{unsigned}"
    );
    assert!(!home.join("releases/com.example.catalogb/2.0.0").exists());
    let classified = bridge
        .execute_request(json!({"type":"catalog.get"}))
        .await
        .unwrap();
    assert_eq!(classified["items"][0]["installed"], true);
    assert_eq!(classified["items"][0]["installable"], false);
    assert_eq!(classified["items"][0]["currentVersion"], "1.0.0");

    classified
}
async fn secondary_source(
    bridge: &DesktopBridge,
    events: &Events,
    source: &Path,
    source_id: &str,
) -> (Value, PathBuf) {
    // 同一来源根如果本身是一个包，不越界扫描兄弟包。
    let child = source.join("catalogb").canonicalize().unwrap();
    let added=accepted(bridge,events,json!({"type":"catalog.source.add","source":{"kind":"local","location":child.to_str().unwrap()}})).await;
    assert_eq!(added["type"], "operation.completed");
    let all = bridge
        .execute_request(json!({"type":"catalog.get"}))
        .await
        .unwrap();
    let second_id = all["sources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["sourceId"] != source_id)
        .unwrap()["sourceId"]
        .clone();
    let refreshed = accepted(
        bridge,
        events,
        json!({"type":"catalog.refresh","sourceId":second_id}),
    )
    .await;
    assert_eq!(refreshed["type"], "operation.completed");
    let all = bridge
        .execute_request(json!({"type":"catalog.get"}))
        .await
        .unwrap();
    assert_eq!(
        all["items"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|item| item["sourceId"] == second_id)
            .count(),
        1
    );

    (second_id, child)
}
async fn observe_real_failure(
    bridge: &DesktopBridge,
    events: &Events,
    second_id: &Value,
    child: &Path,
) -> Value {
    // 删除真实清单后立即刷新命中15s节流，不能暗中重试。
    fs::write(child.join("hub.tool.toml"), "broken").unwrap();
    let throttled = accepted(
        bridge,
        events,
        json!({"type":"catalog.refresh","sourceId":second_id}),
    )
    .await;
    assert_eq!(throttled["type"], "operation.completed");
    assert_eq!(throttled["data"]["output"]["cached"], true);
    // 真实等待节流到期后观察失败；旧候选保留并明确stale，不伪装空目录。
    tokio::time::sleep(Duration::from_secs(16)).await;
    let failed = accepted(
        bridge,
        events,
        json!({"type":"catalog.refresh","sourceId":second_id}),
    )
    .await;
    assert_eq!(
        failed["type"], "operation.completed",
        "失败状态已持久，回执不谎称空目录：{failed}"
    );
    let failed_view = bridge
        .execute_request(json!({"type":"catalog.get"}))
        .await
        .unwrap();
    let failed_source = failed_view["sources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["sourceId"] == *second_id)
        .unwrap();
    assert_eq!(failed_source["status"], "error");
    let stale = failed_view["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["sourceId"] == *second_id)
        .unwrap();
    assert_eq!(stale["stale"], true);
    assert_eq!(stale["installable"], false);

    failed_view
}

async fn old_observation_cannot_authorize_new_install(
    bridge: &DesktopBridge,
    events: &Events,
    source: &Path,
    source_id: &str,
    old: &Value,
) -> Value {
    package(source, "catalogb", "3.0.0", "media");
    let refreshed = accepted(
        bridge,
        events,
        json!({"type":"catalog.refresh","sourceId":source_id}),
    )
    .await;
    assert_eq!(
        refreshed["data"]["output"]["status"], "ready",
        "{refreshed}"
    );
    assert_eq!(refreshed["data"]["output"]["cached"], false);
    let item = old["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["toolId"] == "com.example.catalogb")
        .unwrap();
    let rejected = accepted(
        bridge,
        events,
        json!({"type":"tool.install","source":{"kind":"catalog","sourceId":source_id,
        "observationId":item["observationId"],"toolId":item["toolId"],"version":item["version"]}}),
    )
    .await;
    assert_eq!(rejected["type"], "operation.failed");
    assert_eq!(rejected["data"]["error"]["code"], "conflict");
    bridge
        .execute_request(json!({"type":"catalog.get"}))
        .await
        .unwrap()
}
async fn remove_preserves_installed(
    bridge: &DesktopBridge,
    events: &Events,
    home: &Path,
    source_id: &str,
    failed_view: &Value,
) {
    let removed=accepted(bridge,events,json!({"type":"catalog.source.remove","sourceId":source_id,"revision":failed_view["sources"].as_array().unwrap().iter().find(|row|row["sourceId"]==source_id).unwrap()["revision"]})).await;
    assert_eq!(removed["type"], "operation.completed", "{removed}");
    assert!(
        home.join("releases/com.example.cataloga/1.0.0").is_dir(),
        "删源不卸载"
    );
    assert!(
        !home.join("run/endpoint.json").exists(),
        "目录全过程不启动daemon"
    );
}
#[tokio::test]
async fn catalog_real_explicit_multisource_directory_install_refresh_and_persistent_classification()
{
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test-tmp")
        .join(format!("catalog-real-{}", uuid::Uuid::new_v4()));
    let source = root.join("source");
    package(&source, "cataloga", "1.0.0", "utility");
    package(&source, "catalogb", "2.0.0", "media");
    let home = root.join("home");
    fs::create_dir_all(home.join("data")).unwrap();
    let cli = PathBuf::from(std::env::var_os("CARGO_TARGET_DIR").expect("explicit target"))
        .join("debug")
        .join(format!("hub{}", std::env::consts::EXE_SUFFIX));
    assert!(
        cli.canonicalize().unwrap().starts_with(
            root.parent()
                .unwrap()
                .parent()
                .unwrap()
                .join("reviewer-target")
                .canonicalize()
                .unwrap()
        ),
        "本测试只引用本轮reviewer-target CLI"
    );
    let events = Arc::new(Mutex::new(Vec::<UiEvent>::new()));
    let capture = events.clone();
    let bridge = DesktopBridge::new(
        home.clone(),
        cli.clone(),
        Arc::new(move |event| capture.lock().unwrap().push(event)),
    );
    let (source_id, sorted) = observe(&bridge, &events, &home, &source).await;
    let classified = install_selected(&bridge, &events, &home, &sorted, &source_id).await;
    let reopened = DesktopBridge::new(home.clone(), cli.clone(), Arc::new(|_| {}));
    let persisted = reopened
        .execute_request(json!({"type":"catalog.get"}))
        .await
        .unwrap();
    assert_eq!(persisted["items"], classified["items"]);
    let (second_id, child) = secondary_source(&bridge, &events, &source, &source_id).await;
    let failed_view = observe_real_failure(&bridge, &events, &second_id, &child).await;
    assert_eq!(
        failed_view["items"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|item| item["sourceId"] == second_id)
            .count(),
        1
    );
    let failed_view = old_observation_cannot_authorize_new_install(
        &bridge, &events, &source, &source_id, &sorted,
    )
    .await;
    remove_preserves_installed(&bridge, &events, &home, &source_id, &failed_view).await;
    bridge.drain().await.unwrap();
    println!(
        "CATALOG_REAL cli={} home={} children=drained",
        cli.display(),
        home.display()
    );
}
