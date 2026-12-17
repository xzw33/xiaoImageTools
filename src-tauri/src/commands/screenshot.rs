use tauri::State;

use crate::screenshot::service::ScreenshotService;
use crate::screenshot::types::ShotError;

/// 预热截图服务并返回全局快捷键是否注册成功。
#[tauri::command]
pub fn shot_prewarm(service: State<'_, ScreenshotService>) -> Result<bool, ShotError> {
    service.prewarm()?;
    Ok(service.shortcut_active())
}

/// 发起原生选区截图（异步在后台线程执行，结果通过事件返回）。
#[tauri::command]
pub fn shot_capture(
    app: tauri::AppHandle,
    service: State<'_, ScreenshotService>,
) -> Result<(), ShotError> {
    service.request_capture(app)
}

/// 取消当前进行中的选区截图。
#[tauri::command]
pub fn shot_cancel(service: State<'_, ScreenshotService>) -> Result<(), ShotError> {
    service.cancel()
}
