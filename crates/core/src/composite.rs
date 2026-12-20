use std::path::{Path, PathBuf};
use std::time::Instant;

use image::{imageops, imageops::FilterType, Rgba, RgbaImage};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::contract::*;
use crate::encode::{encode_preview, encode_rgba, extension_for};
use crate::error::CompositeError;
use crate::layout::compute_layout;
use crate::watermark::{compute_watermark_positions, rotate_rgba, scale_alpha};

const SUPPORTED_INPUT_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "webp", "bmp"];

/// 合成主流程。所有 CPU/IO 工作同步执行，由调用方放入阻塞线程池。
pub fn execute<F>(
    config: CompositeConfig,
    on_progress: F,
    token: &CancellationToken,
) -> Result<CompositeResult, CompositeError>
where
    F: Fn(ProgressEvent),
{
    let start = Instant::now();
    let result = execute_inner(&config, &on_progress, token, start);
    if let Err(err) = &result {
        if !matches!(err, CompositeError::Cancelled) {
            on_progress(ProgressEvent::Failed { message: err.to_string() });
        }
    }
    result
}

fn execute_inner<F>(
    config: &CompositeConfig,
    on_progress: &F,
    token: &CancellationToken,
    start: Instant,
) -> Result<CompositeResult, CompositeError>
where
    F: Fn(ProgressEvent),
{
    check_cancel(token)?;

    // 1. 校验
    if let Some(stem) = &config.output.file_stem {
        validate_output_file_stem(stem)?;
    }
    if config.inputs.is_empty() {
        return Err(CompositeError::layout_invalid("inputs must not be empty"));
    }
    for path in &config.inputs {
        validate_input_path(path)?;
    }
    match &config.background {
        Background::Image { path, .. } => validate_input_path(path)?,
        _ => {}
    }
    if let Some(wm) = &config.watermark {
        validate_input_path(&wm.path)?;
        if !wm.scale.is_finite() || wm.scale <= 0.0 {
            return Err(CompositeError::layout_invalid("watermark scale must be > 0"));
        }
    }

    // 2. 布局
    let mut sizes = Vec::with_capacity(config.inputs.len());
    for path in &config.inputs {
        let dims = image::image_dimensions(path).map_err(|e| {
            CompositeError::decode_failed(format!("{}: {e}", path.display()))
        })?;
        sizes.push(dims);
    }
    let layout = compute_layout(&sizes, &config.layout)?;
    let total_items = config.inputs.len() as u32;
    on_progress(ProgressEvent::Started {
        total_items,
        output_width: layout.canvas_width,
        output_height: layout.canvas_height,
    });

    // 3. 解码（先缩后拼：解码后立即缩到单元格尺寸）
    let mut cells: Vec<RgbaImage> = Vec::with_capacity(config.inputs.len());
    for (i, path) in config.inputs.iter().enumerate() {
        check_cancel(token)?;
        let img = image::open(path)
            .map_err(|e| CompositeError::decode_failed(format!("{}: {e}", path.display())))?
            .to_rgba8();
        let cell = fit_into_cell(&img, layout.cell_width, layout.cell_height, config.layout.fit);
        cells.push(cell);
        on_progress(ProgressEvent::Phase {
            phase: Phase::Decoding,
            current: (i + 1) as u32,
            total: total_items,
        });
    }

    // 4. 合成
    check_cancel(token)?;
    let mut canvas = RgbaImage::new(layout.canvas_width, layout.canvas_height);
    match &config.background {
        Background::Color { rgba } => {
            let color = Rgba(*rgba);
            for p in canvas.pixels_mut() {
                *p = color;
            }
        }
        Background::Transparent => {}
        Background::Image { path, opacity, fit } => {
            let bg = image::open(path)
                .map_err(|e| CompositeError::decode_failed(format!("{}: {e}", path.display())))?
                .to_rgba8();
            let mut fitted = fit_into_cell(&bg, layout.canvas_width, layout.canvas_height, *fit);
            scale_alpha(&mut fitted, *opacity);
            imageops::overlay(&mut canvas, &fitted, 0, 0);
        }
    }

    for (i, cell) in cells.iter().enumerate() {
        check_cancel(token)?;
        let (x, y) = layout.positions[i];
        imageops::overlay(&mut canvas, cell, x as i64, y as i64);
        on_progress(ProgressEvent::Phase {
            phase: Phase::Compositing,
            current: (i + 1) as u32,
            total: total_items,
        });
    }

    // 5. 水印
    if let Some(wm_cfg) = &config.watermark {
        check_cancel(token)?;
        apply_watermark(&mut canvas, wm_cfg, token)?;
        on_progress(ProgressEvent::Phase {
            phase: Phase::Watermarking,
            current: 1,
            total: 1,
        });
    }

    // 6. 编码
    check_cancel(token)?;
    let output_path = resolve_output_path(config, &default_output_dir());
    let (out_w, out_h) = if config.preview_only {
        encode_preview(&canvas, &output_path)?
    } else {
        encode_rgba(&canvas, config.output.format, config.output.quality, &output_path)?;
        (canvas.width(), canvas.height())
    };
    on_progress(ProgressEvent::Phase {
        phase: Phase::Encoding,
        current: 1,
        total: 1,
    });

    let elapsed_ms = start.elapsed().as_millis() as u64;
    let result = CompositeResult {
        output_path: output_path.to_string_lossy().into_owned(),
        width: out_w,
        height: out_h,
        elapsed_ms,
    };
    on_progress(ProgressEvent::Done {
        output_path: result.output_path.clone(),
        width: out_w,
        height: out_h,
        elapsed_ms,
    });
    Ok(result)
}

fn validate_input_path(path: &Path) -> Result<(), CompositeError> {
    if !path.is_file() {
        return Err(CompositeError::input_not_found(path.display().to_string()));
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    if !SUPPORTED_INPUT_EXTENSIONS.contains(&ext.as_str()) {
        return Err(CompositeError::unsupported_format(format!(
            "{} (.{ext})",
            path.display()
        )));
    }
    Ok(())
}

fn validate_output_file_stem(stem: &str) -> Result<(), CompositeError> {
    if let Err(error) = crate::downloads::validate_path_segment(stem) {
        return Err(CompositeError::invalid_input(match error {
            CompositeError::InvalidInput { message } => {
                format!("输出文件名不合法：{message}")
            }
            other => other.to_string(),
        }));
    }
    let lower = stem.to_ascii_lowercase();
    if [".png", ".jpg", ".jpeg", ".webp"]
        .iter()
        .any(|ext| lower.ends_with(ext))
    {
        return Err(CompositeError::invalid_input(
            "输出文件名不需要包含扩展名，扩展名会根据图片格式自动添加",
        ));
    }
    Ok(())
}

fn resolve_output_path(config: &CompositeConfig, default_dir: &Path) -> PathBuf {
    if config.preview_only {
        return default_dir.join(format!("{}-preview.webp", Uuid::new_v4()));
    }
    if let Some(path) = &config.output.path {
        return path.clone();
    }
    let stem = config
        .output
        .file_stem
        .clone()
        .unwrap_or_else(|| Uuid::new_v4().to_string());
    default_dir.join(format!("{stem}.{}", extension_for(config.output.format)))
}

fn check_cancel(token: &CancellationToken) -> Result<(), CompositeError> {
    if token.is_cancelled() {
        Err(CompositeError::Cancelled)
    } else {
        Ok(())
    }
}

fn apply_watermark(
    canvas: &mut RgbaImage,
    cfg: &WatermarkConfig,
    token: &CancellationToken,
) -> Result<(), CompositeError> {
    let source = image::open(&cfg.path)
        .map_err(|e| CompositeError::decode_failed(format!("watermark {}: {e}", cfg.path.display())))?
        .to_rgba8();
    if source.width() == 0 || source.height() == 0 {
        return Err(CompositeError::decode_failed("watermark has zero size"));
    }

    let target_w = ((canvas.width() as f32) * cfg.scale).round().max(1.0) as u32;
    let aspect = source.height() as f32 / source.width() as f32;
    let target_h = ((target_w as f32 * aspect).round().max(1.0)) as u32;
    let mut wm = if (target_w, target_h) != source.dimensions() {
        imageops::resize(&source, target_w, target_h, FilterType::Lanczos3)
    } else {
        source
    };
    scale_alpha(&mut wm, cfg.opacity);

    if let Some(t) = &cfg.tiling {
        if t.angle.abs() > 0.01 {
            wm = rotate_rgba(&wm, t.angle);
        }
    }

    let positions = compute_watermark_positions(
        (canvas.width(), canvas.height()),
        wm.dimensions(),
        cfg.anchor,
        cfg.offset,
        cfg.tiling,
    );
    for (idx, (x, y)) in positions.iter().enumerate() {
        if idx % 64 == 0 {
            check_cancel(token)?;
        }
        imageops::overlay(canvas, &wm, *x as i64, *y as i64);
    }
    Ok(())
}

/// 按 fit 模式把图像缩放/裁剪到 cell_w × cell_h。
pub fn fit_into_cell(src: &RgbaImage, cell_w: u32, cell_h: u32, fit: FitMode) -> RgbaImage {
    let (sw, sh) = src.dimensions();
    if sw == 0 || sh == 0 || cell_w == 0 || cell_h == 0 {
        return RgbaImage::new(cell_w.max(1), cell_h.max(1));
    }
    match fit {
        FitMode::Stretch => imageops::resize(src, cell_w, cell_h, FilterType::Lanczos3),
        FitMode::Contain => {
            let scale = (cell_w as f32 / sw as f32).min(cell_h as f32 / sh as f32);
            let nw = ((sw as f32 * scale).round() as u32).clamp(1, cell_w);
            let nh = ((sh as f32 * scale).round() as u32).clamp(1, cell_h);
            let scaled = if (nw, nh) == (sw, sh) {
                src.clone()
            } else {
                imageops::resize(src, nw, nh, FilterType::Lanczos3)
            };
            let mut cell = RgbaImage::new(cell_w, cell_h);
            let ox = (cell_w - nw) / 2;
            let oy = (cell_h - nh) / 2;
            imageops::overlay(&mut cell, &scaled, ox as i64, oy as i64);
            cell
        }
        FitMode::Cover => {
            let scale = (cell_w as f32 / sw as f32).max(cell_h as f32 / sh as f32);
            let nw = ((sw as f32 * scale).round() as u32).max(cell_w);
            let nh = ((sh as f32 * scale).round() as u32).max(cell_h);
            let scaled = if (nw, nh) == (sw, sh) {
                src.clone()
            } else {
                imageops::resize(src, nw, nh, FilterType::Lanczos3)
            };
            let ox = (nw - cell_w) / 2;
            let oy = (nh - cell_h) / 2;
            imageops::crop_imm(&scaled, ox, oy, cell_w, cell_h).to_image()
        }
    }
}

pub fn default_output_dir() -> PathBuf {
    crate::app_data_root().join("composite-tmp")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn save_solid(dir: &Path, name: &str, w: u32, h: u32, color: [u8; 4]) -> PathBuf {
        let path = dir.join(name);
        let buf = color.repeat((w * h) as usize);
        image::save_buffer(&path, &buf, w, h, image::ExtendedColorType::Rgba8).unwrap();
        path
    }

    fn base_config(inputs: Vec<PathBuf>, out: PathBuf) -> CompositeConfig {
        CompositeConfig {
            inputs,
            layout: LayoutConfig {
                columns: 2,
                gap: 2,
                padding: 1,
                fit: FitMode::Contain,
                cell_size: None,
                target_width: None,
            },
            background: Background::Color { rgba: [255, 255, 255, 255] },
            watermark: None,
            output: OutputConfig {
                format: OutputFormat::Png,
                quality: None,
                path: Some(out),
                file_stem: None,
            },
            preview_only: false,
        }
    }

    #[test]
    fn composites_grid_with_background_and_events() {
        let dir = tempfile::tempdir().unwrap();
        let red = save_solid(dir.path(), "red.png", 10, 10, [255, 0, 0, 255]);
        let blue = save_solid(dir.path(), "blue.png", 10, 10, [0, 0, 255, 255]);
        let out = dir.path().join("out.png");
        let config = base_config(vec![red, blue], out.clone());

        let events = RefCell::new(Vec::new());
        let token = CancellationToken::new();
        let result = execute(config, |ev| events.borrow_mut().push(ev), &token).unwrap();

        assert_eq!((result.width, result.height), (24, 12));
        let img = image::open(&out).unwrap().to_rgba8();
        assert_eq!(img.get_pixel(1, 1).0, [255, 0, 0, 255]);
        assert_eq!(img.get_pixel(13, 1).0, [0, 0, 255, 255]);
        assert_eq!(img.get_pixel(0, 0).0, [255, 255, 255, 255]);
        assert_eq!(img.get_pixel(11, 0).0, [255, 255, 255, 255]);

        let ev = events.borrow();
        assert!(matches!(ev[0], ProgressEvent::Started { total_items: 2, output_width: 24, output_height: 12 }));
        assert!(matches!(ev.last().unwrap(), ProgressEvent::Done { width: 24, height: 12, .. }));
        let decoding = ev.iter().filter(|e| matches!(e, ProgressEvent::Phase { phase: Phase::Decoding, .. })).count();
        assert_eq!(decoding, 2);
        let compositing = ev.iter().filter(|e| matches!(e, ProgressEvent::Phase { phase: Phase::Compositing, .. })).count();
        assert_eq!(compositing, 2);
        assert!(ev.iter().any(|e| matches!(e, ProgressEvent::Phase { phase: Phase::Encoding, .. })));
    }

    #[test]
    fn watermark_is_placed_at_anchor() {
        let dir = tempfile::tempdir().unwrap();
        let red = save_solid(dir.path(), "red.png", 100, 100, [255, 0, 0, 255]);
        let wm = save_solid(dir.path(), "wm.png", 10, 10, [0, 0, 255, 255]);
        let out = dir.path().join("out.png");
        let mut config = base_config(vec![red], out.clone());
        config.layout = LayoutConfig {
            columns: 1,
            gap: 0,
            padding: 0,
            fit: FitMode::Stretch,
            cell_size: Some(CellSize { width: 100, height: 100 }),
            target_width: None,
        };
        config.watermark = Some(WatermarkConfig {
            path: wm,
            anchor: Anchor::BottomRight,
            offset: Offset { x: 2, y: 3 },
            scale: 0.1,
            opacity: 1.0,
            tiling: None,
        });

        let events = RefCell::new(Vec::new());
        let token = CancellationToken::new();
        let result = execute(config, |ev| events.borrow_mut().push(ev), &token).unwrap();
        assert_eq!((result.width, result.height), (100, 100));
        let img = image::open(&out).unwrap().to_rgba8();
        // BottomRight with 10x10 wm, offset (2,3): x = 100-10-2 = 88, y = 87
        assert_eq!(img.get_pixel(99, 99).0, [255, 0, 0, 255]);
        assert_eq!(img.get_pixel(90, 90).0, [0, 0, 255, 255]);
        assert_eq!(img.get_pixel(87, 86).0, [255, 0, 0, 255]);
        assert!(events.borrow().iter().any(|e| matches!(e, ProgressEvent::Phase { phase: Phase::Watermarking, .. })));
    }

    #[test]
    fn cancelled_token_returns_cancelled_without_failed_event() {
        let dir = tempfile::tempdir().unwrap();
        let red = save_solid(dir.path(), "red.png", 10, 10, [255, 0, 0, 255]);
        let out = dir.path().join("out.png");
        let config = base_config(vec![red], out);
        let token = CancellationToken::new();
        token.cancel();
        let events = RefCell::new(Vec::new());
        let err = execute(config, |ev| events.borrow_mut().push(ev), &token).unwrap_err();
        assert!(matches!(err, CompositeError::Cancelled));
        assert!(events.borrow().is_empty());
    }

    #[test]
    fn missing_input_returns_input_not_found() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("out.png");
        let config = base_config(vec![dir.path().join("nope.png")], out);
        let token = CancellationToken::new();
        let err = execute(config, |_| {}, &token).unwrap_err();
        assert!(matches!(err, CompositeError::InputNotFound { .. }));
    }

    #[test]
    fn preview_only_produces_small_webp() {
        let dir = tempfile::tempdir().unwrap();
        let a = save_solid(dir.path(), "a.png", 1600, 800, [10, 20, 30, 255]);
        let mut config = base_config(vec![a], dir.path().join("ignored.png"));
        config.layout = LayoutConfig {
            columns: 1,
            gap: 0,
            padding: 0,
            fit: FitMode::Stretch,
            cell_size: None,
            target_width: None,
        };
        config.preview_only = true;
        let token = CancellationToken::new();
        let result = execute(config, |_| {}, &token).unwrap();
        assert!(result.output_path.ends_with(".webp"));
        assert!(result.width <= 800 && result.height <= 800);
        assert_eq!((result.width, result.height), (800, 400));
        assert!(Path::new(&result.output_path).exists());
    }

    #[test]
    fn default_output_dir_is_inside_app_data_root() {
        let dir = default_output_dir();
        assert!(dir.ends_with("composite-tmp"));
        assert_eq!(dir.parent(), Some(crate::app_data_root().as_path()));
        // 与 Tauri 的 $APPDATA 作用域对齐：%APPDATA%/com.xiaotools.app/**
        assert!(crate::app_data_root().ends_with("com.xiaotools.app"));
    }

    #[test]
    fn custom_output_file_stem_controls_auto_file_name() {
        let dir = tempfile::tempdir().unwrap();
        let mut config = base_config(vec![], dir.path().join("ignored"));
        config.output.path = None;
        config.output.file_stem = Some("角色总览".to_string());
        config.output.format = OutputFormat::Png;
        assert_eq!(
            resolve_output_path(&config, dir.path()),
            dir.path().join("角色总览.png")
        );
        config.output.format = OutputFormat::Jpeg;
        assert_eq!(
            resolve_output_path(&config, dir.path()),
            dir.path().join("角色总览.jpg")
        );
        let explicit = dir.path().join("picked.webp");
        config.output.path = Some(explicit.clone());
        assert_eq!(resolve_output_path(&config, dir.path()), explicit);

        config.output.path = None;
        config.preview_only = true;
        let preview = resolve_output_path(&config, dir.path());
        assert_ne!(preview.file_name().unwrap(), "角色总览.jpg");
        assert!(preview
            .file_name()
            .unwrap()
            .to_string_lossy()
            .ends_with("-preview.webp"));
    }

    #[test]
    fn rejects_invalid_custom_output_file_stems() {
        for invalid in ["", "a/b", "CON", "角色.png", "名称 ", "名称."] {
            assert!(
                validate_output_file_stem(invalid).is_err(),
                "expected invalid output stem: {invalid:?}"
            );
        }
        for valid in ["角色总览", "v1.2", "collage 2026"] {
            validate_output_file_stem(valid).unwrap();
        }
    }

    #[test]
    fn alpha_transparent_background_is_preserved() {
        let dir = tempfile::tempdir().unwrap();
        let red = save_solid(dir.path(), "red.png", 10, 10, [255, 0, 0, 255]);
        let out = dir.path().join("out.png");
        let mut config = base_config(vec![red], out.clone());
        config.layout = LayoutConfig {
            columns: 1,
            gap: 0,
            padding: 5,
            fit: FitMode::Stretch,
            cell_size: Some(CellSize { width: 10, height: 10 }),
            target_width: None,
        };
        config.background = Background::Transparent;
        let token = CancellationToken::new();
        execute(config, |_| {}, &token).unwrap();
        let img = image::open(&out).unwrap().to_rgba8();
        assert_eq!(img.dimensions(), (20, 20));
        assert_eq!(img.get_pixel(0, 0).0[3], 0);
        assert_eq!(img.get_pixel(5, 5).0, [255, 0, 0, 255]);
    }
}
