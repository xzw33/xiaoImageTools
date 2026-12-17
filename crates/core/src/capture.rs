use std::path::PathBuf;

use image::{ImageFormat, RgbaImage};
use uuid::Uuid;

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

fn write_png(img: RgbaImage) -> Result<String, CompositeError> {
    let dir = capture_tmp_dir();
    std::fs::create_dir_all(&dir).map_err(|e| CompositeError::io(e.to_string()))?;
    let path = dir.join(format!("{}.png", Uuid::new_v4()));
    img.save_with_format(&path, ImageFormat::Png)
        .map_err(|e| CompositeError::io(format!("save capture: {e}")))?;
    Ok(path.to_string_lossy().into_owned())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_tmp_dir_ends_with_capture_tmp() {
        let dir = capture_tmp_dir();
        assert!(dir.ends_with("capture-tmp"));
        assert_eq!(dir.parent(), Some(crate::app_data_root().as_path()));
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
