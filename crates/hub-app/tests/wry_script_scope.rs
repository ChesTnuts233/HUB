//! 执行实际vendor生产函数生成的JS；Node虚拟机不代表浏览器隔离验收。
#[path = "../../../vendor/wry-0.53.5/src/webview2/script_scope.rs"]
#[rustfmt::skip]
mod script_scope;

#[tokio::test]
async fn actual_patch_js_main_child_and_explicit_all_frames() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let script = "window.marker = (window.marker || 0) + 1; // trailing comment";
    let main = script_scope::for_frame(script.into(), true);
    let all = script_scope::for_frame(script.into(), false);
    assert_eq!(all, script);
    let source = format!(
        r"
const vm = require('node:vm');
const assert = require('node:assert/strict');
const main = {};
const all = {};
for (const top of [true, false]) {{
 for (const location of [{{protocol:'http:',host:'tauri.localhost'}}, {{protocol:'http:',host:'hub-ui.known-other-context.localhost'}}, {{protocol:'about:',host:''}}, {{protocol:'data:',host:''}}, {{protocol:'blob:',host:''}}, {{protocol:'http:',host:'tauri.localhost.evil'}}]) {{
  const allowed = top && location.host === 'tauri.localhost';
  const window = {{location}};
  Object.defineProperty(window, 'top', {{value: top ? window : Object.freeze({{}})}});
  const context = vm.createContext({{window}});
  vm.runInContext(main, context, {{timeout: 500}});
  assert.equal(window.marker, allowed ? 1 : undefined);
  vm.runInContext(all, context, {{timeout: 500}});
  assert.equal(window.marker, allowed ? 2 : 1);
 }}
}}
console.log('actual vendor helper: main executes; child skips; explicit all-frame unchanged; trailing comment valid');
",
        serde_json::to_string(&main).unwrap(),
        serde_json::to_string(&all).unwrap()
    );
    let output = tokio::time::timeout(
        std::time::Duration::from_secs(5),
        tokio::process::Command::new(
            root.join("target/06-runtime-node2214/node-v22.14.0-win-x64/node.exe"),
        )
        .args(["--eval", &source])
        .current_dir(root.join("target/test-tmp"))
        .env("TEMP", root.join("target/test-tmp"))
        .env("TMP", root.join("target/test-tmp"))
        .kill_on_drop(true)
        .output(),
    )
    .await
    .unwrap()
    .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    println!("{}", String::from_utf8_lossy(&output.stdout));
}

#[test]
fn native_source_allowlist_is_not_an_authority_prefix_match() {
    for source in [
        "http://tauri.localhost/",
        "tauri://localhost/index.html",
        "http://tauri.localhost/?lang=zh#main",
    ] {
        assert!(script_scope::trusted_source(source));
    }
    for source in [
        "about:blank",
        "about:srcdoc",
        "data:text/html,test",
        "blob:http://tauri.localhost/test",
        "http://hub-ui.any.localhost/",
        "http://tauri.localhost.evil/",
        "http://tauri.localhost@evil/",
        "http://tauri.localhost:8000/",
        "https://tauri.localhost/",
    ] {
        assert!(!script_scope::trusted_source(source), "{source}");
    }
}
