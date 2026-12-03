//! 按desktop feature生成Tauri平台资源。
fn main() {
    #[cfg(feature = "desktop")]
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&["hub_ui_snapshot", "hub_ui_execute"]),
    ))
    .expect("Tauri原生权限清单生成失败");
}
