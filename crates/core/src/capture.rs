use std::path::{Path, PathBuf};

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
