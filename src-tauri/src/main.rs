#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::sync::Mutex;
use std::time::Duration;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Manager, RunEvent, WindowEvent};
use url::Url;

const PORT: u16 = 3080;

/// Default `dsh` CLI entry script. Override with the `DSH_BIN` environment
/// variable (see `which_dsh_bin`). The built-in value below is an example
/// path for this platform — adjust to your local checkout or set `DSH_BIN`.
#[cfg(target_os = "macos")]
const DSH_BIN: &str =
    "/Users/r/DataSpace/Development/AI/deepseek-harness/deepseek-harness/apps/cli/lib/bin.js";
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
    let fallback = "/Users/r/.nvm/versions/node/v26.15.0/bin/node";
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

/// Parse the local root URL out of a `dsh web` readiness line. Older dsh
/// versions print a bare root URL, while newer versions append a launch token
/// that establishes the webview's authenticated browser session.
fn parse_ready_url(line: &str) -> Option<Url> {
    let rest = line.strip_prefix("dsh web: ")?;
    let candidate = rest.split_whitespace().next()?;
    let url = Url::parse(candidate).ok()?;
    (url.scheme() == "http"
        && url.host_str() == Some("127.0.0.1")
        && url.port_or_known_default() == Some(PORT)
        && url.path() == "/")
        .then_some(url)
}

/// Spawn `dsh web` and extract its root URL on a reader thread. Closes the
/// channel when the process ends without printing one.
fn spawn_dsh_web(node_cmd: &str, dsh_bin: &str) -> (Child, mpsc::Receiver<Url>) {
    let (url_tx, url_rx) = mpsc::channel::<Url>();
    let mut command = Command::new(node_cmd);
    // Finder may omit Node from PATH. Native plugin builds invoke it by name.
    #[cfg(target_os = "macos")]
    if let Some(bin) = std::path::Path::new(node_cmd).parent().filter(|p| p.is_absolute()) {
        let path = std::env::var_os("PATH").unwrap_or_else(|| "/usr/bin:/bin:/usr/sbin:/sbin".into());
        if !std::env::split_paths(&path).any(|p| p == bin) {
            let mut child_path = bin.as_os_str().to_owned();
            child_path.push(":");
            child_path.push(path);
            command.env("PATH", child_path);
        }
    }
    command
        .arg(dsh_bin) // DSH_BIN 环境变量可覆盖默认路径
        .arg("web")
        .arg("--no-open") // dsh web 默认自动打开浏览器;桌面程序自带窗口,禁用之
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = command.spawn().expect("failed to start dsh web");
    if let Some(stdout) = child.stdout.take() {
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                if let Some(url) = parse_ready_url(&line) {
                    let _ = url_tx.send(url);
                    break;
                }
            }
        });
    }
    (child, url_rx)
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            // If something is already serving 3080 (e.g. an existing `dsh web`),
            // reuse it instead of spawning a second server that would fail on the port.
            let (child, auth_url_rx) = if port_ready() {
                (None, None)
            } else {
                // Try `node` from PATH first (works when launched from terminal),
                // fall back to the known nvm absolute path (needed when launched from
                // Finder/Dock where PATH doesn't include nvm).
                let node_cmd = which_node().unwrap_or_else(|| {
                    eprintln!("node not found on PATH; cannot start dsh web");
                    std::process::exit(1);
                });
                let (spawned, auth_url_rx) = spawn_dsh_web(&node_cmd, &which_dsh_bin());
                (Some(spawned), Some(auth_url_rx))
            };

            app.manage(DshProcess(Mutex::new(child)));

            // Newer dsh versions require the launch-token URL to establish the
            // webview's authenticated session. Older versions print the bare
            // root URL. In both cases wait on a background thread so setup does
            // not block the macOS main event loop.
            let window = app.get_webview_window("main");
            if let Some(window) = window.as_ref() {
                if let Some(auth_url_rx) = auth_url_rx {
                    let window = window.clone();
                    std::thread::spawn(move || {
                        match auth_url_rx.recv_timeout(Duration::from_secs(20)) {
                            Ok(url) => {
                                let navigation_window = window.clone();
                                let _ = window.run_on_main_thread(move || {
                                    if let Err(error) = navigation_window.navigate(url) {
                                        eprintln!("could not navigate to dsh web: {error}");
                                    }
                                });
                            }
                            Err(mpsc::RecvTimeoutError::Timeout) => {
                                eprintln!("dsh web did not print a ready URL within 20s");
                            }
                            Err(mpsc::RecvTimeoutError::Disconnected) => {
                                eprintln!("dsh web exited without printing a ready URL");
                            }
                        }
                    });
                }
                let _ = window.show();
                let _ = window.set_focus();
            }

            // --- System Tray Setup ---
            // Create menu items
            let show_item =
                MenuItem::with_id(app, "show", "显示 DeepSeek Harness", true, None::<&str>)?;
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

#[cfg(test)]
mod tests {
    use super::parse_ready_url;

    #[test]
    fn parses_legacy_root_url() {
        let url = parse_ready_url("dsh web: http://127.0.0.1:3080").unwrap();
        assert_eq!(url.as_str(), "http://127.0.0.1:3080/");
    }

    #[test]
    fn parses_token_url_and_ignores_lan_suffix() {
        let url = parse_ready_url(
            "dsh web: http://127.0.0.1:3080/?token=launch-token (LAN: http://192.168.1.10:3080)",
        )
        .unwrap();
        assert_eq!(url.query(), Some("token=launch-token"));
    }

    #[test]
    fn rejects_non_local_or_non_root_urls() {
        assert!(parse_ready_url("dsh web: http://localhost:3080/").is_none());
        assert!(parse_ready_url("dsh web: http://127.0.0.1:3081/").is_none());
        assert!(parse_ready_url("dsh web: http://127.0.0.1:3080/plugins").is_none());
    }
}
