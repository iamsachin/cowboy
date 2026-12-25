use tauri::{
    image::Image,
    menu::{MenuBuilder, MenuItemBuilder, SubmenuBuilder},
    tray::{TrayIconBuilder, TrayIconEvent},
    Emitter, Manager, PhysicalPosition, WindowEvent,
};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_updater::{Update, UpdaterExt};

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

static TRAY_PANEL_PINNED: AtomicBool = AtomicBool::new(false);

#[tauri::command]
fn quit_app(app: tauri::AppHandle) {
    app.exit(0);
}

#[tauri::command]
fn set_tray_pinned(pinned: bool) {
    TRAY_PANEL_PINNED.store(pinned, Ordering::Relaxed);
}

/// The menu bar panel is only as high as its content, so clicks below it reach the apps behind it.
#[tauri::command]
fn fit_tray_panel(app: tauri::AppHandle, height: f64) {
    if let Some(panel) = app.get_webview_window("tray-panel") {
        let _ = panel.set_size(tauri::LogicalSize::new(420.0, height));
    }
}

fn bring_forward(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// Brings the main window forward, on `path` if one is given. Done here because the menu bar panel
/// has no permission to control other windows.
#[tauri::command]
fn show_main_window(app: tauri::AppHandle, path: Option<String>) {
    if let Some(panel) = app.get_webview_window("tray-panel") {
        let _ = panel.hide();
    }
    bring_forward(&app);
    if let Some(path) = path {
        let _ = app.emit_to("main", "navigate", path);
    }
}

#[tauri::command]
fn notify(app: tauri::AppHandle, title: String, body: String) -> Result<(), String> {
    app.notification()
        .builder()
        .title(title)
        .body(body)
        .show()
        .map_err(|e| e.to_string())
}

/// Opens the download page in the default browser. The address is fixed so the webview can't pass its own.
#[tauri::command]
fn open_release_page() -> Result<(), String> {
    std::process::Command::new("open")
        .arg("https://github.com/iamsachin/cowboy/releases/latest")
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

async fn find_update(app: &tauri::AppHandle) -> Result<Option<Update>, String> {
    // GitHub has several addresses and one may not answer. The connect limit is shared between
    // them, so the next one gets its turn after 3 seconds instead of macOS's 75.
    let updater = app
        .updater_builder()
        .configure_client(|c| c.connect_timeout(Duration::from_secs(12)).read_timeout(Duration::from_secs(30)))
        .build()
        .map_err(|e| e.to_string())?;
    updater.check().await.map_err(|e| e.to_string())
}

#[derive(serde::Serialize)]
struct UpdateInfo {
    version: String,
    notes: Option<String>,
}

/// Returns the newer version, if there is one.
#[tauri::command]
async fn check_update(app: tauri::AppHandle) -> Result<Option<UpdateInfo>, String> {
    Ok(find_update(&app).await?.map(|u| UpdateInfo { version: u.version, notes: u.body }))
}

/// Downloads the update, checks its signature, replaces the app and restarts it.
/// Sends the download progress in percent.
#[tauri::command]
async fn install_update(
    app: tauri::AppHandle,
    on_progress: tauri::ipc::Channel<u64>,
) -> Result<(), String> {
    let update = find_update(&app).await?.ok_or("No update found")?;
    let (mut downloaded, mut sent) = (0u64, 0u64);
    update
        .download_and_install(
            |chunk, total| {
                downloaded += chunk as u64;
                let percent = total.filter(|t| *t > 0).map_or(0, |t| downloaded * 100 / t);
                if percent > sent {
                    sent = percent;
                    let _ = on_progress.send(percent);
                }
            },
            || {},
        )
        .await
        .map_err(|e| e.to_string())?;
    app.restart()
}

mod accounts;
mod analytics;
mod conversations;
mod db;
mod error;
mod file_changes;
mod extractors;
mod ingestion;
mod limits;
mod plans;
mod pricing;
mod rereads;
mod server;
mod context;
mod memory;
mod settings;
mod today;
mod tray;
mod watcher;
mod websocket;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            // Get the macOS app data directory: ~/Library/Application Support/cowboy/
            let app_data_dir = app.path().app_data_dir().expect("failed to resolve app data dir");
            let db_path = app_data_dir.join("cowboy.db");

            // Initialize database synchronously in setup hook (setup is sync)
            let db = tauri::async_runtime::block_on(db::init_database(db_path))
                .expect("failed to initialize database");

            // -- Native menu bar --
            let check_updates =
                MenuItemBuilder::with_id("check-for-updates", "Check for Updates…").build(app)?;
            let settings = MenuItemBuilder::with_id("settings", "Settings…")
                .accelerator("CmdOrCtrl+,")
                .build(app)?;
            let app_menu = SubmenuBuilder::new(app, "Cowboy")
                .about(None::<tauri::menu::AboutMetadata>)
                .item(&check_updates)
                .separator()
                .item(&settings)
                .separator()
                .quit()
                .build()?;
            let edit_menu = SubmenuBuilder::new(app, "Edit")
                .undo()
                .redo()
                .separator()
                .cut()
                .copy()
                .paste()
                .select_all()
                .build()?;
            let menu = MenuBuilder::new(app)
                .items(&[&app_menu, &edit_menu])
                .build()?;
            app.set_menu(menu)?;
            app.on_menu_event(|app, event| {
                if event.id() == "settings" {
                    show_main_window(app.clone(), Some("/settings".into()));
                } else if event.id() == "check-for-updates" {
                    show_main_window(app.clone(), None);
                    let _ = app.emit_to("main", "check-for-updates", ());
                }
            });

            // -- System tray (no native menu — panel acts as the dropdown) --
            let tray_icon = Image::from_bytes(include_bytes!("../icons/tray-icon.png"))?;
            let tray = TrayIconBuilder::new()
                .icon_templated(tray_icon)
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click { button, button_state, position, .. } = &event {
                        if *button == tauri::tray::MouseButton::Left
                            && *button_state == tauri::tray::MouseButtonState::Up
                        {
                            let app = tray.app_handle();
                            if let Some(panel) = app.get_webview_window("tray-panel") {
                                if panel.is_visible().unwrap_or(false) {
                                    let _ = panel.hide();
                                } else {
                                    // Position panel centered below the tray icon
                                    // position is in physical pixels; panel_width is logical (420)
                                    let scale = panel.current_monitor()
                                        .ok().flatten()
                                        .map(|m| m.scale_factor())
                                        .unwrap_or(2.0);
                                    let physical_panel_width = 420.0 * scale;
                                    let x = position.x - (physical_panel_width / 2.0);
                                    let y = position.y + 4.0;
                                    let _ = panel.set_position(tauri::Position::Physical(
                                        PhysicalPosition::new(x as i32, y as i32),
                                    ));
                                    let _ = panel.show();
                                    let _ = panel.set_focus();
                                }
                            }
                        }
                    }
                })
                .build(app)?;

            let tray_db = db.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(e) = tray::keep_current(tray, tray_db).await {
                    eprintln!("Menu bar icon: {e}");
                }
            });

            // Spawn the axum HTTP server; without it the window has no data, so explain and quit
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                if let Err(e) = server::start(db).await {
                    eprintln!("Server error: {e}");
                    let message = if e.kind() == std::io::ErrorKind::AddrInUse {
                        format!(
                            "Port {} is already in use. Another copy of Cowboy may be running. Quit it, or the app using that port, then open Cowboy again.",
                            server::PORT
                        )
                    } else {
                        format!("Cowboy's background service stopped: {e}")
                    };
                    let app = handle.clone();
                    handle
                        .dialog()
                        .message(message)
                        .title("Cowboy can't start")
                        .kind(MessageDialogKind::Error)
                        .show(move |_| app.exit(1));
                }
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            quit_app,
            show_main_window,
            notify,
            set_tray_pinned,
            fit_tray_panel,
            open_release_page,
            check_update,
            install_update
        ])
        // Window events: close-to-tray + tray panel auto-hide on blur
        .on_window_event(|window, event| {
            match event {
                WindowEvent::CloseRequested { api, .. } => {
                    let _ = window.hide();
                    api.prevent_close();
                }
                WindowEvent::Focused(false) => {
                    if window.label() == "tray-panel"
                        && !TRAY_PANEL_PINNED.load(Ordering::Relaxed)
                    {
                        let _ = window.hide();
                    }
                }
                _ => {}
            }
        })
        .build(tauri::generate_context!())
        .expect("error while running tauri application")
        .run(|_app, _event| {
            // Closing the window only hides it, so a click on the Dock icon has to show it again
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = _event {
                bring_forward(_app);
            }
        });
}
