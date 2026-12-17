mod commands;
mod screenshot;
mod state;

use screenshot::service::ScreenshotService;
use screenshot::types::ShotConfig;
use state::{CloseBehaviorState, JobRegistry};

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, WindowEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn setup_tray(app: &tauri::App) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "显示主窗口", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &quit])?;
    let icon = app.default_window_icon().cloned().ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "missing default window icon",
        )
    })?;

    TrayIconBuilder::new()
        .icon(icon)
        .tooltip("xiaoImageTools")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => show_main_window(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        })
        .build(app)?;

    Ok(())
}

pub fn run() {
    let screenshot_service = ScreenshotService::new(ShotConfig {
        shortcut: "ctrl+shift+a".to_string(),
        output_dir: xiaotools_core::app_data_root().join("capture-tmp"),
    });

    tauri::Builder::default()
        .manage(JobRegistry::default())
        .manage(screenshot_service)
        .manage(CloseBehaviorState::default())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            setup_tray(app)?;

            let service = app.state::<ScreenshotService>().inner().clone();
            service.prewarm()?;
            let shortcut = service.config().shortcut.as_str();
            let registered = app.global_shortcut().on_shortcut(shortcut, move |app, _, event| {
                if event.state == ShortcutState::Pressed {
                    let service = app.state::<ScreenshotService>().inner().clone();
                    if let Err(error) = service.request_capture(app.clone()) {
                        eprintln!("screenshot shortcut failed: {error}");
                    }
                }
            });
            service.set_shortcut_active(registered.is_ok());
            if let Err(error) = registered {
                eprintln!("register screenshot shortcut failed: {error}");
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    let close_to_tray = window
                        .app_handle()
                        .state::<CloseBehaviorState>()
                        .close_to_tray();
                    if close_to_tray {
                        api.prevent_close();
                        let _ = window.hide();
                    } else {
                        window.app_handle().exit(0);
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::composite_images,
            commands::cancel_composite,
            commands::screenshot::shot_prewarm,
            commands::screenshot::shot_capture,
            commands::screenshot::shot_cancel,
            commands::set_close_behavior,
            commands::sync_window_chrome,
            commands::load_roster,
            commands::save_roster,
            commands::import_roster_photo,
            commands::remove_roster_photo,
            commands::generate_roster,
        ])
        .run(tauri::generate_context!())
        .expect("error while running xiaoImageTools");
}
