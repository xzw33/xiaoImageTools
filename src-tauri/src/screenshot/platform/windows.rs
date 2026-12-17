use crate::screenshot::types::ShotError;

#[cfg(windows)]
use windows::Win32::Foundation::POINT;
#[cfg(windows)]
use windows::Win32::UI::HiDpi::{
    SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

/// 当前鼠标所在的物理屏幕像素坐标。
#[cfg(windows)]
pub fn cursor_position() -> Result<(i32, i32), ShotError> {
    let mut point = POINT::default();
    unsafe { GetCursorPos(&mut point) }
        .map_err(|e| ShotError::capture(format!("get cursor position: {e}")))?;
    Ok((point.x, point.y))
}

/// 原生选区和绘制线程按 Per-Monitor V2 处理，保证坐标与截图像素 1:1。
#[cfg(windows)]
pub fn prepare_overlay_thread() {
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}
