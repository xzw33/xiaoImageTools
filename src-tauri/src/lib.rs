mod commands;
mod state;

use state::{CaptureOverlayState, CloseBehaviorState, DownloadState, JobRegistry};

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, WindowEvent};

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
    tauri::Builder::default()
        .manage(JobRegistry::default())
        .manage(DownloadState::default())
        .manage(CaptureOverlayState::default())
        .manage(CloseBehaviorState::default())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            setup_tray(app)?;

            // 延迟在主线程预创建隐藏截图窗口，把 WebView2 冷启动移出快捷键路径。
            // WebView2 控件创建必须在主线程，故经 run_on_main_thread 派发。
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(1500));
                let h = handle.clone();
                let _ = handle.run_on_main_thread(move || {
                    if let Err(e) = commands::prewarm_capture_overlay(h) {
                        eprintln!("[capture] prewarm failed: {e}");
                    }
                });
            });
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
            } else if window.label() == "capture-overlay" {
                // 拦截 Alt+F4 等关闭请求，改为隐藏复用，避免销毁已预热的 WebView2
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::composite_images,
            commands::cancel_composite,
            commands::capture_screen,
            commands::prewarm_capture_overlay,
            commands::start_capture_selection,
            commands::get_capture_overlay_context,
            commands::show_capture_overlay,
            commands::crop_capture_selection,
            commands::close_capture_overlay,
            commands::set_close_behavior,
            commands::sync_window_chrome,
            commands::load_roster,
            commands::save_roster,
            commands::import_roster_photo,
            commands::remove_roster_photo,
            commands::resolve_roster_source_dir,
            commands::list_roster_source_images,
            commands::generate_roster,
            commands::load_script_library,
            commands::upload_script,
            commands::replace_script,
            commands::update_script_metadata,
            commands::remove_script,
            commands::run_script,
            commands::check_download_target,
            commands::start_download,
            commands::cancel_download,
            commands::list_source_folders,
            commands::create_source_folder,
            commands::open_source_folder,
            commands::open_download_scripts_dir,
        ])
        .run(tauri::generate_context!())
        .expect("error while running xiaoImageTools");
}
