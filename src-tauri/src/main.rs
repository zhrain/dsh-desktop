#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{Manager, RunEvent, WindowEvent};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{TrayIconBuilder, MouseButton, MouseButtonState, TrayIconEvent};

const PORT: u16 = 3080;

/// Default `dsh` CLI entry script. Override with the `DSH_BIN` environment
/// variable (see `which_dsh_bin`). The built-in value below is an example
/// path for this platform — adjust to your local checkout or set `DSH_BIN`.
#[cfg(target_os = "macos")]
const DSH_BIN: &str = "/Users/r/DataSpace/Development/AI/deepseek-harness/deepseek-harness/apps/cli/lib/bin.js";
#[cfg(target_os = "windows")]
const DSH_BIN: &str = r"C:\deepseek-harness\apps\cli\lib\bin.js";
#[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
const DSH_BIN: &str = "/opt/deepseek-harness/apps/cli/lib/bin.js";

/// Managed state holding the spawned `dsh web` child process, if we own it.
struct DshProcess(Mutex<Option<Child>>);

fn port_ready() -> bool {
    std::net::TcpStream::connect(("127.0.0.1", PORT)).is_ok()
}

/// Resolve a usable `node` binary. Prefers PATH; falls back to the user's
/// nvm-managed node (Finder/Dock launches don't inherit the shell PATH).
/// Returns `None` if neither is executable.
#[cfg(target_os = "macos")]
fn which_node() -> Option<String> {
    // PATH lookup via `which node` (portable across shells).
    if let Ok(out) = Command::new("which").arg("node").output() {
        if out.status.success() {
            let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !path.is_empty() {
                return Some(path);
            }
        }
    }
    // Fallback: known nvm install on this machine.
    let fallback = "/Users/r/.nvm/versions/node/v24.11.1/bin/node";
    if std::fs::metadata(fallback).is_ok() {
        return Some(fallback.to_string());
    }
    None
}

/// Non-macOS: let `Command` resolve `node` through PATH at spawn time.
/// (Windows has `where` instead of `which`, and other quirks vary per
/// shell — delegating resolution avoids per-platform lookup code.)
#[cfg(not(target_os = "macos"))]
fn which_node() -> Option<String> {
    Some("node".to_string())
}

/// Resolve the `dsh` CLI entry script. Prefers the `DSH_BIN` environment
/// variable (absolute path); falls back to the hardcoded default checkout.
fn which_dsh_bin() -> String {
    match std::env::var("DSH_BIN") {
        Ok(path) if !path.trim().is_empty() => path,
        _ => DSH_BIN.to_string(),
    }
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            // If something is already serving 3080 (e.g. an existing `dsh web`),
            // reuse it instead of spawning a second server that would fail on the port.
            let child = if port_ready() {
                None
            } else {
                // Try `node` from PATH first (works when launched from terminal),
                // fall back to the known nvm absolute path (needed when launched from
                // Finder/Dock where PATH doesn't include nvm).
                let node_cmd = which_node().unwrap_or_else(|| {
                    eprintln!("node not found on PATH; cannot start dsh web");
                    std::process::exit(1);
                });
                let spawned = Command::new(&node_cmd)
                    .arg(which_dsh_bin()) // DSH_BIN 环境变量可覆盖默认路径
                    .arg("web")
                    .arg("--no-open") // dsh web 默认自动打开浏览器;桌面程序自带窗口,禁用之
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                    .expect("failed to start dsh web");
                Some(spawned)
            };

            app.manage(DshProcess(Mutex::new(child)));

            // Wait (up to ~15s) for the server to accept connections.
            for _ in 0..30 {
                if port_ready() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(500));
            }

            // --- System Tray Setup ---
            // Create menu items
            let show_item = MenuItem::with_id(app, "show", "显示 DeepSeek Harness", true, None::<&str>)?;
            let separator = PredefinedMenuItem::separator(app)?;
            let quit_item = PredefinedMenuItem::quit(app, Some("退出 DeepSeek Harness"))?;

            // Build menu
            let menu = Menu::with_items(app, &[&show_item, &separator, &quit_item])?;

            // Build tray icon with black whale silhouette (32x32.png is already a black icon)
            let _tray = TrayIconBuilder::new()
                .icon(tauri::include_image!("icons/32x32.png"))
                .icon_as_template(true) // macOS template icon (auto-inverts for dark mode)
                .tooltip("DeepSeek Harness")
                .menu(&menu)
                .show_menu_on_left_click(false) // Left click shows window, right click shows menu
                .on_menu_event(|app, event| {
                    // Handle menu item clicks
                    if event.id.as_ref() == "show" {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                    }
                    // "quit" is handled by PredefinedMenuItem automatically
                })
                .on_tray_icon_event(|tray, event| {
                    // Handle tray icon clicks
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        // Left click: show and focus window
                        let app = tray.app_handle();
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                    }
                })
                .build(app)?;

            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app_handle, event| {
            match event {
                // Intercept window close: hide instead of quit
                RunEvent::WindowEvent {
                    label,
                    event: WindowEvent::CloseRequested { api, .. },
                    ..
                } => {
                    api.prevent_close();
                    if let Some(window) = app_handle.get_webview_window(&label) {
                        let _ = window.hide();
                    }
                }
                // macOS: click dock icon to show window when no windows are visible
                #[cfg(target_os = "macos")]
                RunEvent::Reopen {
                    has_visible_windows,
                    ..
                } => {
                    if !has_visible_windows {
                        if let Some(window) = app_handle.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                    }
                }
                // App is exiting: kill the dsh web child process
                RunEvent::Exit => {
                    if let Some(state) = app_handle.try_state::<DshProcess>() {
                        if let Ok(mut guard) = state.0.lock() {
                            if let Some(mut child) = guard.take() {
                                let _ = child.kill();
                            }
                        }
                    }
                }
                _ => {}
            }
        });
}
