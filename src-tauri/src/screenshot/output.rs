use std::borrow::Cow;
use std::io::Cursor;
use std::path::{Path, PathBuf};

use arboard::{Clipboard, ImageData};
use image::{imageops, RgbaImage};

use crate::screenshot::selection::RectPx;
use crate::screenshot::types::ShotError;

/// 按选区裁剪图像（选区坐标为截图物理像素）。
pub fn crop_selection(image: &RgbaImage, rect: RectPx) -> Result<RgbaImage, ShotError> {
    if rect.x < 0 || rect.y < 0 || rect.width == 0 || rect.height == 0 {
        return Err(ShotError::output("invalid selection rectangle"));
    }
    let right = rect.x as u64 + rect.width as u64;
    let bottom = rect.y as u64 + rect.height as u64;
    if right > image.width() as u64 || bottom > image.height() as u64 {
        return Err(ShotError::output("selection is outside capture bounds"));
    }
    Ok(imageops::crop_imm(image, rect.x as u32, rect.y as u32, rect.width, rect.height).to_image())
}

fn encode_png(image: &RgbaImage) -> Result<Vec<u8>, ShotError> {
    let mut bytes = Vec::new();
    image
        .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
        .map_err(|e| ShotError::output(format!("encode png: {e}")))?;
    Ok(bytes)
}

/// 裁剪选区、写入 PNG 文件并同步写入系统剪贴板，返回保存路径。
pub fn save_and_copy(
    image: &RgbaImage,
    rect: RectPx,
    output_dir: &Path,
) -> Result<String, ShotError> {
    let cropped = crop_selection(image, rect)?;
    let png = encode_png(&cropped)?;

    std::fs::create_dir_all(output_dir)
        .map_err(|e| ShotError::io(format!("create capture directory: {e}")))?;
    let path: PathBuf = output_dir.join(format!("{}.png", uuid::Uuid::new_v4()));
    std::fs::write(&path, &png)
        .map_err(|e| ShotError::io(format!("write capture png: {e}")))?;

    let (width, height) = (cropped.width() as usize, cropped.height() as usize);
    let mut clipboard = Clipboard::new()
        .map_err(|e| ShotError::output(format!("open clipboard: {e}")))?;
    clipboard
        .set_image(ImageData {
            width,
            height,
            bytes: Cow::Owned(cropped.into_raw()),
        })
        .map_err(|e| ShotError::output(format!("write clipboard image: {e}")))?;

    Ok(path.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn crops_selection_pixels_and_rejects_out_of_bounds() {
        let mut img = RgbaImage::from_pixel(20, 10, Rgba([1, 2, 3, 255]));
        img.put_pixel(5, 4, Rgba([200, 100, 50, 255]));
        let cropped = crop_selection(
            &img,
            RectPx {
                x: 5,
                y: 4,
                width: 3,
                height: 2,
            },
        )
        .unwrap();
        assert_eq!((cropped.width(), cropped.height()), (3, 2));
        assert_eq!(cropped.get_pixel(0, 0).0, [200, 100, 50, 255]);

        assert!(crop_selection(
            &img,
            RectPx {
                x: 19,
                y: 0,
                width: 3,
                height: 1,
            }
        )
        .is_err());
        assert!(crop_selection(
            &img,
            RectPx {
                x: -1,
                y: 0,
                width: 3,
                height: 1,
            }
        )
        .is_err());
    }
}
