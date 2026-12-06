//! HUB Tauri外壳；关闭窗口隐藏，独立hubd继续运行。
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// Tauri 2.8命令宏以返回类型span生成内部下划线绑定；函数级allow不会传递到宏生成项。
#![allow(clippy::used_underscore_binding)]
use hub_app::{BridgeError, DesktopBridge};
use std::sync::Arc;
use tauri::{Emitter, Manager};
mod tray_text;
use hub_app::desktop_language;
use tray_text::{Connection, TrayText, Updates};

struct NativeTray {
    status: tauri::menu::MenuItem<tauri::Wry>,
    updates: tauri::menu::MenuItem<tauri::Wry>,
    open: tauri::menu::MenuItem<tauri::Wry>,
    quit: tauri::menu::MenuItem<tauri::Wry>,
    _menu: tauri::menu::Menu<tauri::Wry>,
    tray: tauri::tray::TrayIcon<tauri::Wry>,
    text: std::sync::Mutex<TrayText>,
}
impl NativeTray {
    fn update(&self, change: impl FnOnce(&mut TrayText)) {
        let mut text = self
            .text
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        change(&mut text);
        // 同一锁覆盖状态和原生文本写入，语言事件与startup/snapshot不会倒序覆盖。
        let _ = self.status.set_text(text.status());
        let _ = self.updates.set_text(text.update());
        let _ = self.open.set_text(text.open());
        let _ = self.quit.set_text(text.quit());
    }
}
fn update_tray_event(app: &tauri::AppHandle, event: &hub_app::UiEvent) {
    if !matches!(
        event.kind.as_str(),
        "settings.language-changed" | "tool.update-checked" | "tool.updates-invalidated"
    ) {
        return;
    }
    let Some(tray) = app.try_state::<NativeTray>() else {
        return;
    };
    tray.update(|text| match event.kind.as_str() {
        "settings.language-changed" => {
            if let Some(language) = event.data["language"]
                .as_str()
                .and_then(desktop_language::Language::parse)
            {
                text.language = language;
            }
        }
        "tool.update-checked" => {
            let count = event.data["availableCount"].as_u64().unwrap_or(0);
            text.updates = if count > 0 {
                Updates::Available(count)
            } else {
                match event.data["updateCheck"]["status"].as_str() {
                    Some("current") => Updates::Current,
                    Some("error") => Updates::Failed,
                    _ => Updates::Unknown,
                }
            };
        }
        "tool.updates-invalidated" => text.updates = Updates::Invalidated,
        _ => {}
    });
}
fn trusted_app_origin(url: &url::Url) -> bool {
    url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && ((url.scheme() == "tauri" && url.host_str() == Some("localhost"))
            || (url.scheme() == "http" && url.host_str() == Some("tauri.localhost")))
}

fn authorize(window: &tauri::WebviewWindow) -> Result<(), BridgeError> {
    let url = window
        .url()
        .map_err(|_| BridgeError::new("permission", "窗口来源不可读"))?;
    if window.label() != "main" || !trusted_app_origin(&url) {
        return Err(BridgeError::new("permission", "仅主应用窗口可访问原生桥"));
    }
    Ok(())
}
#[tauri::command]
async fn hub_ui_snapshot(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    bridge: tauri::State<'_, Arc<DesktopBridge>>,
) -> Result<serde_json::Value, BridgeError> {
    authorize(&window)?;
    let view = serde_json::to_value(bridge.snapshot().await?)
        .map_err(|_| BridgeError::new("invalid_response", "快照序列化失败"))?;
    if let Some(tray) = app.try_state::<NativeTray>() {
        tray.update(|text| {
            text.connection = if view["status"] == "connected" {
                Connection::Connected
            } else {
                Connection::Offline
            };
            // snapshot只更新观察状态；语言由持久文件初始化/保存成功事件更新，
            // 防止事务期间旧snapshot缓存把刚保存的新语言覆盖回去。
            let tools = view["tools"].as_array();
            text.updates = Updates::Counts {
                available: tools.map_or(0, |tools| {
                    tools
                        .iter()
                        .filter(|tool| tool["updateAvailable"] == true)
                        .count()
                }),
                unknown: tools.map_or(0, |tools| {
                    tools
                        .iter()
                        .filter(|tool| tool["updateAvailable"].is_null())
                        .count()
                }),
            };
        });
    }
    Ok(view)
}
#[tauri::command]
async fn hub_ui_execute(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    bridge: tauri::State<'_, Arc<DesktopBridge>>,
    request: serde_json::Value,
) -> Result<serde_json::Value, BridgeError> {
    authorize(&window)?;
    let exit = request["type"] == "app.exit";
    let result = bridge.execute_request(request).await?;
    if exit && result["kind"] == "exit-ready" {
        app.exit(0);
    }
    Ok(result)
}
fn ui_scheme(
    context: &tauri::UriSchemeContext<'_, tauri::Wry>,
    request: &tauri::http::Request<Vec<u8>>,
    responder: tauri::UriSchemeResponder,
) {
    let bridge = if context.webview_label() == "main" {
        context
            .app_handle()
            .try_state::<Arc<DesktopBridge>>()
            .map(|state| state.inner().clone())
    } else {
        None
    };
    let method = request.method().as_str().to_owned();
    let uri = request.uri().to_string();
    tauri::async_runtime::spawn(async move {
        let result = match bridge {
            Some(bridge) => bridge.ui_resource(&method, &uri).await,
            None => Err(BridgeError::new("permission", "资源窗口被拒绝")),
        };
        let (status, mime, bytes) = match result {
            Ok(resource) => (
                200,
                resource.mime,
                if method == "HEAD" {
                    Vec::new()
                } else {
                    resource.bytes
                },
            ),
            Err(_) => (
                403,
                "text/plain; charset=utf-8",
                if method == "HEAD" {
                    Vec::new()
                } else {
                    "工具界面资源被拒绝".as_bytes().to_vec()
                },
            ),
        };
        let response = tauri::http::Response::builder()
            .status(status)
            .header("Content-Type", mime)
            .header(
                "Content-Security-Policy",
                format!(
                    "{}; frame-ancestors http://tauri.localhost tauri://localhost",
                    hub_plugins::ui_resource::RESOURCE_CSP
                ),
            )
            .header("X-Content-Type-Options", "nosniff")
            .header("Cross-Origin-Resource-Policy", "same-origin")
            .header("Referrer-Policy", "no-referrer")
            .header("Cache-Control", "no-store")
            .body(bytes)
            .expect("固定UI资源响应头有效");
        responder.respond(response);
    });
}
fn app_icon() -> tauri::image::Image<'static> {
    #[cfg(debug_assertions)]
    {
        tauri::include_image!("icons/icon-debug.png")
    }
    #[cfg(not(debug_assertions))]
    {
        tauri::include_image!("icons/icon.png")
    }
}

fn install_tray(app: &tauri::App, language: desktop_language::Language) -> tauri::Result<()> {
    let icon = app_icon();
    let tooltip = if cfg!(debug_assertions) {
        "HUB (Debug)"
    } else {
        "HUB"
    };
    let text = TrayText {
        language,
        ..TrayText::default()
    };
    let open = tauri::menu::MenuItem::with_id(app, "open", text.open(), true, None::<&str>)?;
    let quit = tauri::menu::MenuItem::with_id(app, "quit", text.quit(), true, None::<&str>)?;
    let status = tauri::menu::MenuItem::with_id(app, "status", text.status(), false, None::<&str>)?;
    let updates =
        tauri::menu::MenuItem::with_id(app, "updates", text.update(), true, None::<&str>)?;
    let menu = tauri::menu::Menu::with_items(app, &[&status, &updates, &open, &quit])?;
    let tray = tauri::tray::TrayIconBuilder::with_id("hub-tray")
        .icon(icon)
        .tooltip(tooltip)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| {
            if matches!(event.id.as_ref(), "open" | "updates") {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.unminimize();
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            } else if event.id.as_ref() == "quit" {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.hide();
                }
                if let Some(native_tray) = app.try_state::<NativeTray>() {
                    let _ = native_tray.tray.set_visible(false);
                }
                let app_handle = app.clone();
                let bridge = app.state::<Arc<DesktopBridge>>().inner().clone();
                let run_dir = bridge.home().join("run");
                if run_dir.join("endpoint.json").is_file() {
                    let _ = std::fs::write(run_dir.join("stop"), b"quit\n");
                }
                // 独立硬超时保底线程，防止任何阻塞导致托盘右键退出无响应。
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_secs(3));
                    std::process::exit(0);
                });
                tauri::async_runtime::spawn(async move {
                    let _ = tokio::time::timeout(
                        std::time::Duration::from_millis(2500),
                        bridge.quit_immediately(),
                    )
                    .await;
                    app_handle.exit(0);
                });
            }
        })
        .on_tray_icon_event(|tray, event| {
            let should_open = matches!(
                event,
                tauri::tray::TrayIconEvent::Click {
                    button: tauri::tray::MouseButton::Left,
                    button_state: tauri::tray::MouseButtonState::Up,
                    ..
                } | tauri::tray::TrayIconEvent::DoubleClick {
                    button: tauri::tray::MouseButton::Left,
                    ..
                }
            );
            if should_open {
                if let Some(window) = tray.app_handle().get_webview_window("main") {
                    let _ = window.unminimize();
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
        })
        .build(app)?;
    app.manage(NativeTray {
        status,
        updates,
        open,
        quit,
        _menu: menu,
        tray,
        text: std::sync::Mutex::new(text),
    });
    Ok(())
}
fn main() {
    let home = match hub_app::desktop_home(std::env::args_os().skip(1)) {
        Ok(home) => home,
        Err(error) => {
            eprintln!("桌面启动失败：{error}");
            std::process::exit(2);
        }
    };
    tauri::Builder::default()
        .register_asynchronous_uri_scheme_protocol("hub-ui", |context, request, responder| {
            ui_scheme(&context, &request, responder);
        })
        .setup(move |app| {
            let app_handle = app.handle().clone();
            let cli = std::env::current_exe()?.with_file_name(if cfg!(windows) {
                "hub.exe"
            } else {
                "hub"
            });
            let language = desktop_language::read(&home).unwrap_or_default();
            let bridge = Arc::new(DesktopBridge::new(
                home,
                cli,
                Arc::new(move |event| {
                    update_tray_event(&app_handle, &event);
                    let _ = app_handle.emit_to("main", "hub-ui-event", event);
                }),
            ));
            // 显式指定WebView缓存与构建对应图标（正式版蓝色/Debug黄色蒙版）。
            tauri::WebviewWindowBuilder::from_config(app, &app.config().app.windows[0])?
                .icon(app_icon())?
                .data_directory(bridge.home().join("desktop/webview"))
                .on_navigation(trusted_app_origin)
                .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny)
                .build()?;
            app.manage(bridge.clone());
            install_tray(app, language)?;
            let startup_app = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let result = bridge.startup().await;
                if let Some(tray) = startup_app.try_state::<NativeTray>() {
                    tray.update(|text| {
                        text.connection = if result.is_ok() {
                            Connection::Connected
                        } else {
                            Connection::Offline
                        }
                    });
                }
                if let Err(error) = result {
                    eprintln!("桌面连接失败：{error}");
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![hub_ui_snapshot, hub_ui_execute])
        .run(tauri::generate_context!())
        .expect("HUB桌面运行失败");
}
