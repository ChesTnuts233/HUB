//! 按 desktop feature 生成 Tauri 平台资源，并根据构建 profile 区分正式版图标与 Debug 黄色蒙版图标。
fn main() {
    #[cfg(feature = "desktop")]
    {
        for icon in [
            "icons/icon.ico",
            "icons/icon-debug.ico",
            "icons/icon.icns",
            "icons/icon-debug.icns",
            "icons/icon.png",
            "icons/icon-debug.png",
        ] {
            println!("cargo:rerun-if-changed={icon}");
        }
        let is_debug = std::env::var("PROFILE").as_deref() == Ok("debug");
        let ico_path = if is_debug {
            "icons/icon-debug.ico"
        } else {
            "icons/icon.ico"
        };
        let windows = tauri_build::WindowsAttributes::new().window_icon_path(ico_path);
        tauri_build::try_build(
            tauri_build::Attributes::new()
                .windows_attributes(windows)
                .app_manifest(
                    tauri_build::AppManifest::new()
                        .commands(&["hub_ui_snapshot", "hub_ui_execute"]),
                ),
        )
        .expect("Tauri原生权限清单生成失败");
    }
}
