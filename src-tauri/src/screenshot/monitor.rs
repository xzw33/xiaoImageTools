use crate::screenshot::platform;
use crate::screenshot::types::ShotError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonitorInfo {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl MonitorInfo {
    pub fn contains(&self, x: i32, y: i32) -> bool {
        let right = self.x as i64 + self.width as i64;
        let bottom = self.y as i64 + self.height as i64;
        (x as i64) >= self.x as i64
            && (x as i64) < right
            && (y as i64) >= self.y as i64
            && (y as i64) < bottom
    }
}

/// 枚举显示器并返回鼠标所在的显示器（多屏时只截取目标显示器）。
pub fn monitor_under_cursor() -> Result<(MonitorInfo, xcap::Monitor), ShotError> {
    let (cursor_x, cursor_y) = platform::cursor_position()?;
    let monitors = xcap::Monitor::all()
        .map_err(|e| ShotError::capture(format!("enumerate monitors: {e}")))?;
    for monitor in monitors {
        let info = MonitorInfo {
            x: monitor
                .x()
                .map_err(|e| ShotError::capture(format!("monitor x: {e}")))?,
            y: monitor
                .y()
                .map_err(|e| ShotError::capture(format!("monitor y: {e}")))?,
            width: monitor
                .width()
                .map_err(|e| ShotError::capture(format!("monitor width: {e}")))?,
            height: monitor
                .height()
                .map_err(|e| ShotError::capture(format!("monitor height: {e}")))?,
        };
        if info.contains(cursor_x, cursor_y) {
            return Ok((info, monitor));
        }
    }
    Err(ShotError::capture("no monitor under cursor"))
}
