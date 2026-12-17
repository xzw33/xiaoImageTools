use image::{imageops, RgbaImage};

use crate::screenshot::monitor::{self, MonitorInfo};
use crate::screenshot::types::{ScreenWindow, ShotError};

#[derive(Debug)]
pub struct CapturedFrame {
    pub image: RgbaImage,
    pub monitor: MonitorInfo,
    /// 目标显示器内可见窗口，供选区悬浮吸附与独立窗口捕获使用
    pub windows: Vec<ScreenWindow>,
}

/// 捕获单个应用窗口自身的内容，避免选区中混入遮挡在它前面的其他窗口。
/// 不支持的窗口返回 None，调用方回退到冻结的全屏画面裁剪。
pub fn capture_window_by_id(id: u32) -> Option<RgbaImage> {
    let windows = xcap::Window::all().ok()?;
    let window = windows.into_iter().find(|window| window.id().ok() == Some(id))?;
    window.capture_image().ok()
}

/// 冻结目标显示器的当前画面（xcap 优先，失败时 GDI 回退）。
pub fn capture_monitor_under_cursor() -> Result<CapturedFrame, ShotError> {
    let (monitor, source) = monitor::monitor_under_cursor()?;
    let image = match source.capture_image() {
        Ok(image) => image,
        Err(_) => capture_gdi_monitor(&monitor)?,
    };
    let windows = monitor::visible_window_regions(&monitor);
    Ok(CapturedFrame {
        image,
        monitor,
        windows,
    })
}

#[cfg(windows)]
fn capture_gdi_monitor(monitor: &MonitorInfo) -> Result<RgbaImage, ShotError> {
    use windows::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC,
        GetDIBits, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
        HGDIOBJ, SRCCOPY,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
        SM_YVIRTUALSCREEN,
    };

    unsafe {
        let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let width = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let height = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        if width <= 0 || height <= 0 {
            return Err(ShotError::capture("invalid virtual screen size"));
        }

        let screen_dc = GetDC(None);
        if screen_dc.is_invalid() {
            return Err(ShotError::capture("GetDC failed"));
        }
        let mem_dc = CreateCompatibleDC(Some(screen_dc));
        if mem_dc.is_invalid() {
            ReleaseDC(None, screen_dc);
            return Err(ShotError::capture("CreateCompatibleDC failed"));
        }
        let bitmap = CreateCompatibleBitmap(screen_dc, width, height);
        if bitmap.is_invalid() {
            let _ = DeleteDC(mem_dc);
            ReleaseDC(None, screen_dc);
            return Err(ShotError::capture("CreateCompatibleBitmap failed"));
        }
        let old = SelectObject(mem_dc, HGDIOBJ(bitmap.0));

        let blt = BitBlt(mem_dc, 0, 0, width, height, Some(screen_dc), vx, vy, SRCCOPY);
        let result = if blt.is_err() {
            Err(ShotError::capture("BitBlt failed"))
        } else {
            let mut bmi = BITMAPINFO::default();
            bmi.bmiHeader = BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            };
            let mut buffer = vec![0u8; (width as usize) * (height as usize) * 4];
            let lines = GetDIBits(
                mem_dc,
                bitmap,
                0,
                height as u32,
                Some(buffer.as_mut_ptr() as *mut core::ffi::c_void),
                &mut bmi,
                DIB_RGB_COLORS,
            );
            if lines == 0 {
                Err(ShotError::capture("GetDIBits failed"))
            } else {
                for px in buffer.chunks_exact_mut(4) {
                    px.swap(0, 2);
                }
                let offset_x = monitor.x - vx;
                let offset_y = monitor.y - vy;
                if offset_x < 0
                    || offset_y < 0
                    || offset_x as u64 + monitor.width as u64 > width as u64
                    || offset_y as u64 + monitor.height as u64 > height as u64
                {
                    Err(ShotError::capture(
                        "target monitor is outside virtual screen bounds",
                    ))
                } else {
                    match RgbaImage::from_raw(width as u32, height as u32, buffer) {
                        None => Err(ShotError::capture("invalid capture buffer")),
                        Some(full) => Ok(imageops::crop_imm(
                            &full,
                            offset_x as u32,
                            offset_y as u32,
                            monitor.width,
                            monitor.height,
                        )
                        .to_image()),
                    }
                }
            }
        };

        SelectObject(mem_dc, old);
        let _ = DeleteObject(HGDIOBJ(bitmap.0));
        let _ = DeleteDC(mem_dc);
        ReleaseDC(None, screen_dc);
        result
    }
}

#[cfg(not(windows))]
fn capture_gdi_monitor(_monitor: &MonitorInfo) -> Result<RgbaImage, ShotError> {
    Err(ShotError::capture("GDI fallback is only available on Windows"))
}
