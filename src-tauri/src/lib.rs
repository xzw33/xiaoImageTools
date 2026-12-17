mod commands;
mod state;

use state::{CaptureOverlayState, JobRegistry};

pub fn run() {
    tauri::Builder::default()
        .manage(JobRegistry::default())
        .manage(CaptureOverlayState::default())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .invoke_handler(tauri::generate_handler![
            commands::composite_images,
            commands::cancel_composite,
            commands::capture_screen,
            commands::start_capture_selection,
            commands::get_capture_overlay_context,
            commands::show_capture_overlay,
            commands::crop_capture_selection,
            commands::close_capture_overlay,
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