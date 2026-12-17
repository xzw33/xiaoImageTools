use crate::screenshot::platform;
use crate::screenshot::selection::RectPx;
use crate::screenshot::types::{ScreenWindow, ShotError};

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

/// 目标显示器内可见顶层窗口的矩形（相对于截图左上角，Z 序从前到后）。
pub fn visible_window_regions(monitor: &MonitorInfo) -> Vec<ScreenWindow> {
    #[cfg(windows)]
    {
        use windows::core::BOOL;
        use windows::Win32::Foundation::{HWND, LPARAM, RECT, TRUE};
        use windows::Win32::Graphics::Dwm::{
            DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS,
        };
        use windows::Win32::UI::WindowsAndMessaging::{
            EnumWindows, GetClassNameW, GetWindowRect, IsIconic, IsWindowVisible,
        };

        struct SnapState<'a> {
            monitor: &'a MonitorInfo,
            regions: Vec<ScreenWindow>,
        }

        unsafe extern "system" fn enum_windows_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let state = &mut *(lparam.0 as *mut SnapState<'_>);
            if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
                return TRUE;
            }

            let mut class_buf = [0u16; 256];
            let class_len = GetClassNameW(hwnd, &mut class_buf).max(0) as usize;
            let class_name = String::from_utf16_lossy(&class_buf[..class_len]);
            if matches!(
                class_name.as_str(),
                "Progman"
                    | "WorkerW"
                    | "Shell_TrayWnd"
                    | "Shell_SecondaryTrayWnd"
                    | "Tao Thread Event Target"
                    | "PseudoConsoleWindow"
                    | "XamlExplorerHostIslandWindow_WASDK"
                    | "ThumbnailDeviceHelperWnd"
                    | "DummyDWMListenerWindow"
                    | "EdgeUiInputTopWndClass"
                    | "Windows.UI.Core.CoreWindow"
            ) {
                return TRUE;
            }

            let mut cloaked = 0u32;
            if DwmGetWindowAttribute(
                hwnd,
                DWMWA_CLOAKED,
                &mut cloaked as *mut u32 as *mut core::ffi::c_void,
                std::mem::size_of::<u32>() as u32,
            )
            .is_ok()
                && cloaked != 0
            {
                return TRUE;
            }

            let mut rect = RECT::default();
            let extended = DwmGetWindowAttribute(
                hwnd,
                DWMWA_EXTENDED_FRAME_BOUNDS,
                &mut rect as *mut RECT as *mut core::ffi::c_void,
                std::mem::size_of::<RECT>() as u32,
            )
            .is_ok();
            if !extended && GetWindowRect(hwnd, &mut rect).is_err() {
                return TRUE;
            }

            let monitor = state.monitor;
            let mon_right = monitor.x as i64 + monitor.width as i64;
            let mon_bottom = monitor.y as i64 + monitor.height as i64;
            let left = (rect.left as i64).max(monitor.x as i64);
            let top = (rect.top as i64).max(monitor.y as i64);
            let right = (rect.right as i64).min(mon_right);
            let bottom = (rect.bottom as i64).min(mon_bottom);
            if right <= left || bottom <= top {
                return TRUE;
            }
            state.regions.push(ScreenWindow {
                rect: RectPx {
                    x: (left - monitor.x as i64) as i32,
                    y: (top - monitor.y as i64) as i32,
                    width: (right - left) as u32,
                    height: (bottom - top) as u32,
                },
                id: hwnd.0 as usize as u32,
            });
            TRUE
        }

        let mut state = SnapState {
            monitor,
            regions: Vec::new(),
        };
        unsafe {
            let _ = EnumWindows(
                Some(enum_windows_proc),
                LPARAM(&mut state as *mut SnapState<'_> as isize),
            );
        }
        state.regions
    }
    #[cfg(not(windows))]
    {
        let _ = monitor;
        Vec::new()
    }
}
