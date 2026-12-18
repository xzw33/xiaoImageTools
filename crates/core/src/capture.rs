use std::path::{Path, PathBuf};

use image::{ImageFormat, RgbaImage};
use uuid::Uuid;

use crate::contract::{CaptureOverlayContext, ScreenRect};
use crate::error::CompositeError;

/// 捕获主显示器并写入 PNG 临时文件，返回文件路径。
/// Windows 上优先 xcap（Windows Graphics Capture），失败回退 GDI BitBlt。
pub fn capture_primary() -> Result<String, CompositeError> {
    #[cfg(windows)]
    {
        let img = match capture_with_xcap() {
            Ok(img) => img,
            Err(_) => capture_with_gdi()?,
        };
        return write_png(img);
    }
    #[cfg(not(windows))]
    {
        let img = capture_with_xcap()?;
        write_png(img)
    }
}

/// 捕获鼠标所在显示器并收集该显示器内可见窗口，供全屏框选窗口初始化。
pub fn capture_overlay_context() -> Result<CaptureOverlayContext, CompositeError> {
    #[cfg(windows)]
    {
        overlay_capture::capture_context()
    }
    #[cfg(not(windows))]
    {
        let img = capture_with_xcap()?;
        let width = img.width();
        let height = img.height();
        let source_path = write_png(img)?;
        Ok(CaptureOverlayContext {
            source_path,
            image_width: width,
            image_height: height,
            monitor_x: 0,
            monitor_y: 0,
            monitor_width: width,
            monitor_height: height,
            initial_rect: ScreenRect {
                x: 0,
                y: 0,
                width,
                height,
            },
            windows: Vec::new(),
        })
    }
}

fn write_png(img: RgbaImage) -> Result<String, CompositeError> {
    write_png_in(&capture_tmp_dir(), img)
}

fn write_png_in(dir: &Path, img: RgbaImage) -> Result<String, CompositeError> {
    std::fs::create_dir_all(dir).map_err(|e| CompositeError::io(e.to_string()))?;
    let path = dir.join(format!("{}.png", Uuid::new_v4()));
    img.save_with_format(&path, ImageFormat::Png)
        .map_err(|e| CompositeError::io(format!("save capture: {e}")))?;
    Ok(path.to_string_lossy().into_owned())
}

/// 按屏幕像素矩形裁剪整屏截图并写入 PNG 临时文件，返回裁剪结果路径。
pub fn crop_capture(
    source: &Path,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
) -> Result<String, CompositeError> {
    crop_capture_in(&capture_tmp_dir(), source, x, y, width, height)
}

pub fn crop_capture_in(
    dir: &Path,
    source: &Path,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
) -> Result<String, CompositeError> {
    if !source.is_file() {
        return Err(CompositeError::input_not_found(source.display().to_string()));
    }
    if width == 0 || height == 0 {
        return Err(CompositeError::invalid_input(
            "crop width and height must be > 0",
        ));
    }
    let img = image::open(source)
        .map_err(|e| CompositeError::decode_failed(format!("{}: {e}", source.display())))?
        .to_rgba8();
    let (img_w, img_h) = (img.width(), img.height());
    let right = x as u64 + width as u64;
    let bottom = y as u64 + height as u64;
    if x >= img_w || y >= img_h || right > img_w as u64 || bottom > img_h as u64 {
        return Err(CompositeError::invalid_input(
            "crop rectangle is outside capture bounds",
        ));
    }
    let cropped = image::imageops::crop_imm(&img, x, y, width, height).to_image();
    write_png_in(dir, cropped)
}

fn capture_with_xcap() -> Result<RgbaImage, CompositeError> {
    let monitors = xcap::Monitor::all()
        .map_err(|e| CompositeError::io(format!("enumerate monitors: {e}")))?;
    if monitors.is_empty() {
        return Err(CompositeError::io("no monitor found"));
    }
    let primary = monitors
        .iter()
        .find(|m| m.is_primary().unwrap_or(false))
        .unwrap_or(&monitors[0]);
    primary
        .capture_image()
        .map_err(|e| CompositeError::io(format!("xcap capture failed: {e}")))
}

pub fn capture_tmp_dir() -> PathBuf {
    crate::app_data_root().join("capture-tmp")
}

#[cfg(windows)]
mod overlay_capture {
    use super::*;
    use image::imageops;
    use image::RgbaImage;
    use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT, TRUE};
    use windows::Win32::Graphics::Dwm::{
        DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetClassNameW, GetCursorPos, GetSystemMetrics, GetWindowRect, IsIconic,
        IsWindowVisible, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
    };

    #[derive(Debug, Clone, Copy)]
    struct MonitorBounds {
        x: i32,
        y: i32,
        width: u32,
        height: u32,
    }

    impl MonitorBounds {
        fn contains(&self, x: i32, y: i32) -> bool {
            x >= self.x
                && x < self.x + self.width as i32
                && y >= self.y
                && y < self.y + self.height as i32
        }
    }

    pub(super) fn capture_context() -> Result<CaptureOverlayContext, CompositeError> {
        let mut cursor = POINT::default();
        unsafe { GetCursorPos(&mut cursor) }
            .map_err(|e| CompositeError::io(format!("cursor position: {e}")))?;

        let monitors = xcap::Monitor::all()
            .map_err(|e| CompositeError::io(format!("enumerate monitors: {e}")))?;

        let mut target = None;
        for monitor in &monitors {
            let bounds = MonitorBounds {
                x: monitor
                    .x()
                    .map_err(|e| CompositeError::io(format!("monitor x: {e}")))?,
                y: monitor
                    .y()
                    .map_err(|e| CompositeError::io(format!("monitor y: {e}")))?,
                width: monitor
                    .width()
                    .map_err(|e| CompositeError::io(format!("monitor width: {e}")))?,
                height: monitor
                    .height()
                    .map_err(|e| CompositeError::io(format!("monitor height: {e}")))?,
            };
            if bounds.contains(cursor.x, cursor.y) {
                target = Some((monitor, bounds));
                break;
            }
        }
        let (monitor, bounds) = target
            .ok_or_else(|| CompositeError::io("no monitor under cursor"))?;

        let image = match monitor.capture_image() {
            Ok(image) => image,
            Err(_) => {
                let full = capture_with_gdi()?;
                crop_gdi_monitor(&full, bounds)?
            }
        };
        let image_width = image.width();
        let image_height = image.height();
        let source_path = write_png(image)?;

        let windows = visible_windows_in_monitor(bounds, image_width, image_height)?;
        let sx = image_width as f64 / bounds.width as f64;
        let sy = image_height as f64 / bounds.height as f64;
        let cursor_x = ((cursor.x - bounds.x) as f64 * sx).round() as i32;
        let cursor_y = ((cursor.y - bounds.y) as f64 * sy).round() as i32;
        let initial_rect = windows
            .iter()
            .find(|rect| {
                cursor_x >= rect.x
                    && cursor_x < rect.x + rect.width as i32
                    && cursor_y >= rect.y
                    && cursor_y < rect.y + rect.height as i32
            })
            .copied()
            .unwrap_or(ScreenRect {
                x: 0,
                y: 0,
                width: image_width,
                height: image_height,
            });

        Ok(CaptureOverlayContext {
            source_path,
            image_width,
            image_height,
            monitor_x: bounds.x,
            monitor_y: bounds.y,
            monitor_width: bounds.width,
            monitor_height: bounds.height,
            initial_rect,
            windows,
        })
    }

    fn crop_gdi_monitor(
        full: &RgbaImage,
        bounds: MonitorBounds,
    ) -> Result<RgbaImage, CompositeError> {
        let vx = unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) };
        let vy = unsafe { GetSystemMetrics(SM_YVIRTUALSCREEN) };
        let offset_x = bounds.x - vx;
        let offset_y = bounds.y - vy;
        if offset_x < 0
            || offset_y < 0
            || offset_x as u64 + bounds.width as u64 > full.width() as u64
            || offset_y as u64 + bounds.height as u64 > full.height() as u64
        {
            return Err(CompositeError::io(
                "target monitor is outside virtual screen bounds",
            ));
        }
        Ok(imageops::crop_imm(
            full,
            offset_x as u32,
            offset_y as u32,
            bounds.width,
            bounds.height,
        )
        .to_image())
    }

    struct EnumState {
        bounds: MonitorBounds,
        image_width: u32,
        image_height: u32,
        windows: Vec<ScreenRect>,
    }

    fn visible_windows_in_monitor(
        bounds: MonitorBounds,
        image_width: u32,
        image_height: u32,
    ) -> Result<Vec<ScreenRect>, CompositeError> {
        let mut state = EnumState {
            bounds,
            image_width,
            image_height,
            windows: Vec::new(),
        };
        unsafe {
            EnumWindows(
                Some(enum_window_proc),
                LPARAM(&mut state as *mut EnumState as isize),
            )
        }
        .map_err(|e| CompositeError::io(format!("enumerate windows: {e}")))?;
        Ok(state.windows)
    }

    unsafe extern "system" fn enum_window_proc(hwnd: HWND, lparam: LPARAM) -> windows::core::BOOL {
        let state = unsafe { &mut *(lparam.0 as *mut EnumState) };
        if !unsafe { IsWindowVisible(hwnd) }.as_bool() || unsafe { IsIconic(hwnd) }.as_bool() {
            return TRUE;
        }

        let mut class_buf = [0u16; 256];
        let class_len = unsafe { GetClassNameW(hwnd, &mut class_buf) }.max(0) as usize;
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
        if unsafe {
            DwmGetWindowAttribute(
                hwnd,
                DWMWA_CLOAKED,
                &mut cloaked as *mut u32 as *mut core::ffi::c_void,
                std::mem::size_of::<u32>() as u32,
            )
        }
        .is_ok()
            && cloaked != 0
        {
            return TRUE;
        }

        let mut rect = RECT::default();
        let extended = unsafe {
            DwmGetWindowAttribute(
                hwnd,
                DWMWA_EXTENDED_FRAME_BOUNDS,
                &mut rect as *mut RECT as *mut core::ffi::c_void,
                std::mem::size_of::<RECT>() as u32,
            )
        }
        .is_ok();
        if !extended && unsafe { GetWindowRect(hwnd, &mut rect) }.is_err() {
            return TRUE;
        }
        if rect.right <= rect.left || rect.bottom <= rect.top {
            return TRUE;
        }

        let mon = state.bounds;
        let mon_right = mon.x + mon.width as i32;
        let mon_bottom = mon.y + mon.height as i32;
        if rect.right <= mon.x || rect.left >= mon_right || rect.bottom <= mon.y || rect.top >= mon_bottom {
            return TRUE;
        }
        let left = rect.left.max(mon.x);
        let top = rect.top.max(mon.y);
        let right = rect.right.min(mon_right);
        let bottom = rect.bottom.min(mon_bottom);
        if right <= left || bottom <= top {
            return TRUE;
        }

        let sx = state.image_width as f64 / mon.width as f64;
        let sy = state.image_height as f64 / mon.height as f64;
        let x1 = ((left - mon.x) as f64 * sx).round() as i32;
        let y1 = ((top - mon.y) as f64 * sy).round() as i32;
        let x2 = ((right - mon.x) as f64 * sx).round() as i32;
        let y2 = ((bottom - mon.y) as f64 * sy).round() as i32;
        if x2 <= x1 || y2 <= y1 {
            return TRUE;
        }
        state.windows.push(ScreenRect {
            x: x1,
            y: y1,
            width: (x2 - x1) as u32,
            height: (y2 - y1) as u32,
        });
        TRUE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_tmp_dir_ends_with_capture_tmp() {
        let dir = capture_tmp_dir();
        assert!(dir.ends_with("capture-tmp"));
        assert_eq!(dir.parent(), Some(crate::app_data_root().as_path()));
    }

    #[test]
    fn crop_capture_crops_region_and_validates_bounds() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("full.png");
        let mut img = RgbaImage::from_pixel(40, 30, image::Rgba([10, 20, 30, 255]));
        for y in 10..20 {
            for x in 5..15 {
                img.put_pixel(x, y, image::Rgba([200, 100, 50, 255]));
            }
        }
        img.save_with_format(&source, ImageFormat::Png).unwrap();

        let out = crop_capture_in(dir.path(), &source, 5, 10, 10, 10).unwrap();
        let out_path = Path::new(&out);
        assert_eq!(out_path.parent(), Some(dir.path()));
        assert!(out_path.is_file());
        let cropped = image::open(out_path).unwrap().to_rgba8();
        assert_eq!((cropped.width(), cropped.height()), (10, 10));
        assert_eq!(cropped.get_pixel(0, 0).0, [200, 100, 50, 255]);

        assert!(matches!(
            crop_capture_in(dir.path(), &source, 35, 0, 10, 10).unwrap_err(),
            CompositeError::InvalidInput { .. }
        ));
        assert!(matches!(
            crop_capture_in(dir.path(), &source, 0, 0, 0, 10).unwrap_err(),
            CompositeError::InvalidInput { .. }
        ));
        assert!(matches!(
            crop_capture_in(dir.path(), &dir.path().join("missing.png"), 0, 0, 5, 5).unwrap_err(),
            CompositeError::InputNotFound { .. }
        ));
    }
}

#[cfg(windows)]
fn capture_with_gdi() -> Result<RgbaImage, CompositeError> {
    use windows::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC,
        GetDIBits, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
        DIB_RGB_COLORS, HGDIOBJ, SRCCOPY,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
        SM_YVIRTUALSCREEN,
    };

    unsafe {
        let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let w = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let h = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        if w <= 0 || h <= 0 {
            return Err(CompositeError::io("invalid virtual screen size"));
        }

        let screen_dc = GetDC(None);
        if screen_dc.is_invalid() {
            return Err(CompositeError::io("GetDC failed"));
        }
        let mem_dc = CreateCompatibleDC(Some(screen_dc));
        if mem_dc.is_invalid() {
            ReleaseDC(None, screen_dc);
            return Err(CompositeError::io("CreateCompatibleDC failed"));
        }
        let bitmap = CreateCompatibleBitmap(screen_dc, w, h);
        if bitmap.is_invalid() {
            let _ = DeleteDC(mem_dc);
            ReleaseDC(None, screen_dc);
            return Err(CompositeError::io("CreateCompatibleBitmap failed"));
        }
        let old = SelectObject(mem_dc, HGDIOBJ(bitmap.0));

        let blt = BitBlt(mem_dc, 0, 0, w, h, Some(screen_dc), vx, vy, SRCCOPY);

        let result = if blt.is_err() {
            Err(CompositeError::io("BitBlt failed"))
        } else {
            let mut bmi = BITMAPINFO::default();
            bmi.bmiHeader = BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            };
            let mut buf = vec![0u8; (w as usize) * (h as usize) * 4];
            let lines = GetDIBits(
                mem_dc,
                bitmap,
                0,
                h as u32,
                Some(buf.as_mut_ptr() as *mut core::ffi::c_void),
                &mut bmi,
                DIB_RGB_COLORS,
            );
            if lines == 0 {
                Err(CompositeError::io("GetDIBits failed"))
            } else {
                // BGRA -> RGBA
                for px in buf.chunks_exact_mut(4) {
                    px.swap(0, 2);
                }
                RgbaImage::from_raw(w as u32, h as u32, buf)
                    .ok_or_else(|| CompositeError::io("invalid capture buffer"))
            }
        };

        SelectObject(mem_dc, old);
        let _ = DeleteObject(HGDIOBJ(bitmap.0));
        let _ = DeleteDC(mem_dc);
        ReleaseDC(None, screen_dc);
        result
    }
}
