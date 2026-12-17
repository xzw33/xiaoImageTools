use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

use image::codecs::jpeg::JpegEncoder;
use image::codecs::webp::WebPEncoder;
use image::{imageops::FilterType, ExtendedColorType, ImageEncoder, RgbaImage};

use crate::contract::OutputFormat;
use crate::error::CompositeError;

pub const PREVIEW_MAX_EDGE: u32 = 800;

pub fn encode_rgba(
    img: &RgbaImage,
    format: OutputFormat,
    quality: Option<u8>,
    path: &Path,
) -> Result<(), CompositeError> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| CompositeError::io(e.to_string()))?;
        }
    }
    let file = File::create(path).map_err(|e| CompositeError::io(e.to_string()))?;
    let writer = BufWriter::new(file);

    match format {
        OutputFormat::Png => {
            let encoder = image::codecs::png::PngEncoder::new(writer);
            encoder
                .write_image(
                    img.as_raw(),
                    img.width(),
                    img.height(),
                    ExtendedColorType::Rgba8,
                )
                .map_err(|e| CompositeError::encode_failed(e.to_string()))?;
        }
        OutputFormat::Jpeg => {
            let rgb = image::DynamicImage::ImageRgba8(img.clone()).to_rgb8();
            let mut encoder =
                JpegEncoder::new_with_quality(writer, quality.unwrap_or(90).clamp(1, 100));
            encoder
                .encode(&rgb, rgb.width(), rgb.height(), ExtendedColorType::Rgb8)
                .map_err(|e| CompositeError::encode_failed(e.to_string()))?;
        }
        OutputFormat::WebP => {
            let encoder = WebPEncoder::new_lossless(writer);
            encoder
                .write_image(
                    img.as_raw(),
                    img.width(),
                    img.height(),
                    ExtendedColorType::Rgba8,
                )
                .map_err(|e| CompositeError::encode_failed(e.to_string()))?;
        }
    }
    Ok(())
}

/// 生成预览代理图：长边不超过 800，WebP 输出。返回代理图的实际尺寸。
pub fn encode_preview(img: &RgbaImage, path: &Path) -> Result<(u32, u32), CompositeError> {
    let (w, h) = img.dimensions();
    let max_edge = w.max(h);
    let preview = if max_edge > PREVIEW_MAX_EDGE {
        let scale = PREVIEW_MAX_EDGE as f32 / max_edge as f32;
        let nw = ((w as f32 * scale).round() as u32).max(1);
        let nh = ((h as f32 * scale).round() as u32).max(1);
        image::imageops::resize(img, nw, nh, FilterType::Triangle)
    } else {
        img.clone()
    };
    encode_rgba(&preview, OutputFormat::WebP, None, path)?;
    Ok(preview.dimensions())
}

pub fn extension_for(format: OutputFormat) -> &'static str {
    match format {
        OutputFormat::Png => "png",
        OutputFormat::Jpeg => "jpg",
        OutputFormat::WebP => "webp",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{GenericImageView, Rgba};

    #[test]
    fn preview_resizes_long_edge_to_800() {
        let img = RgbaImage::from_pixel(1600, 800, Rgba([10, 20, 30, 255]));
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("preview.webp");
        let (w, h) = encode_preview(&img, &path).unwrap();
        assert_eq!((w, h), (800, 400));
        assert!(path.exists());
        let decoded = image::open(&path).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (800, 400));
    }

    #[test]
    fn small_preview_keeps_dimensions() {
        let img = RgbaImage::from_pixel(100, 50, Rgba([255, 0, 0, 255]));
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("small.webp");
        let (w, h) = encode_preview(&img, &path).unwrap();
        assert_eq!((w, h), (100, 50));
    }

    #[test]
    fn encodes_png_and_jpeg() {
        let img = RgbaImage::from_pixel(8, 6, Rgba([1, 2, 3, 255]));
        let dir = tempfile::tempdir().unwrap();
        let png = dir.path().join("out.png");
        encode_rgba(&img, OutputFormat::Png, None, &png).unwrap();
        assert_eq!(image::open(&png).unwrap().dimensions(), (8, 6));

        let jpg = dir.path().join("out.jpg");
        encode_rgba(&img, OutputFormat::Jpeg, Some(80), &jpg).unwrap();
        assert_eq!(image::open(&jpg).unwrap().dimensions(), (8, 6));
    }
}
