//! 外部插件生产启动和扩展调用的子进程集成测试。
use hub_core::{InvocationContext, Middleware};
use hub_plugins::{
    external_extensions::ExternalMiddlewareAdapter, external_host::start_external_plugin,
};
use std::{fs, path::PathBuf};

#[tokio::test]
async fn external_plugin_process_handshakes_starts_invokes_and_stops() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test-tmp")
        .canonicalize()
        .unwrap();
    let plugin_root = root.join(format!("external-host-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&plugin_root).unwrap();
    let entry_name = if cfg!(windows) {
        "plugin_fixture.exe"
    } else {
        "plugin_fixture"
    };
    fs::copy(
        env!("CARGO_BIN_EXE_external_plugin_fixture"),
        plugin_root.join(entry_name),
    )
    .unwrap();
    fs::write(
        plugin_root.join("hub.plugin.toml"),
        "runtime = \"exe\"\nentry = \"plugin_fixture\"\n\n[plugin]\nid = \"com.example.external-host\"\nname = \"External Host Fixture\"\nversion = \"1.0.0\"\n\n[[implements]]\nextension = \"middleware\"\nid = \"fixture\"\npriority = 7\n",
    )
    .unwrap();

    let mut process = start_external_plugin(&plugin_root).await.unwrap();
    assert_eq!(process.manifest.plugin.id, "com.example.external-host");
    let middleware = ExternalMiddlewareAdapter::new(process.session.clone(), "fixture").unwrap();
    middleware
        .before_invoke(&InvocationContext {
            caller_tool: "com.example.caller".into(),
            caller_session: "caller-session".into(),
            target_tool: "com.example.target".into(),
            capability: "com.example.target.run".into(),
            input: serde_json::json!({"value":1}),
        })
        .await
        .unwrap();
    process.stop().await.unwrap();
    assert!(process.try_wait().unwrap().is_some());
}
