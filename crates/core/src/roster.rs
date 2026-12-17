use std::path::{Path, PathBuf};
use std::time::Instant;

use image::RgbaImage;
use serde_json;
use uuid::Uuid;

use crate::composite::fit_into_cell;
use crate::contract::{
    CollageLayoutConfig, CollageLayoutMode, FitMode, OutputFormat, RosterBook,
    RosterGenerateInput, RosterGenerateResult,
};
use crate::encode::encode_rgba;
use crate::error::CompositeError;

/// 上传照片压缩后的边长
pub const AVATAR_SIZE: u32 = 320;
pub const AVATAR_QUALITY: u8 = 80;
pub const UNKNOWN_NAME: &str = "未知";

pub const DEFAULT_PREFIX: &str = "Asia|Female|level 8|";
pub const DEFAULT_SUFFIX: &str = "+ Random 4 stars | The novice pool has not been moved";

pub fn default_book() -> RosterBook {
    RosterBook {
        prefix: DEFAULT_PREFIX.to_string(),
        suffix: DEFAULT_SUFFIX.to_string(),
        roles: Vec::new(),
    }
}

fn book_path_in(root: &Path) -> PathBuf {
    root.join("roster.json")
}

pub fn photos_dir_in(root: &Path) -> PathBuf {
    root.join("roster-photos")
}

pub fn tmp_dir_in(root: &Path) -> PathBuf {
    root.join("roster-tmp")
}

/// 读取角色库；文件不存在时返回默认前后缀与空角色列表。
pub fn load_book_in(root: &Path) -> Result<RosterBook, CompositeError> {
    let path = book_path_in(root);
    if !path.is_file() {
        return Ok(default_book());
    }
    let raw = std::fs::read_to_string(&path)
        .map_err(|e| CompositeError::io(format!("read roster.json: {e}")))?;
    let book: RosterBook = serde_json::from_str(&raw)
        .map_err(|e| CompositeError::io(format!("invalid roster.json: {e}")))?;
    Ok(book)
}

/// 写入角色库（先写临时文件再替换，避免写入中断损坏数据）。
pub fn save_book_in(root: &Path, book: &RosterBook) -> Result<(), CompositeError> {
    std::fs::create_dir_all(root).map_err(|e| CompositeError::io(e.to_string()))?;
    let json = serde_json::to_string_pretty(book)
        .map_err(|e| CompositeError::io(format!("serialize roster: {e}")))?;
    let tmp = root.join("roster.json.tmp");
    std::fs::write(&tmp, json).map_err(|e| CompositeError::io(e.to_string()))?;
    std::fs::rename(&tmp, book_path_in(root)).map_err(|e| CompositeError::io(e.to_string()))?;
    Ok(())
}

/// 按原型规则解析中文名单：忽略所有空白，按 + ， , 、 分隔，过滤空项。
pub fn parse_names(input: &str) -> Result<Vec<String>, CompositeError> {
    let cleaned: String = input.chars().filter(|c| !c.is_whitespace()).collect();
    let names: Vec<String> = cleaned
        .split(|c| matches!(c, '+' | '，' | ',' | '、'))
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .collect();
    if names.is_empty() {
        return Err(CompositeError::invalid_input(
            "请输入中文名称（用 + 或逗号分隔）",
        ));
    }
    Ok(names)
}

/// 生成英文文本：prefix + 英文名用 + 连接 + suffix
pub fn build_english(prefix: &str, english_names: &[String], suffix: &str) -> String {
    format!("{prefix}{}{suffix}", english_names.join("+"))
}

/// 一维等分布局：把 total 按 count 等分，格与格之间留 gap，返回每格的 (起点, 长度)。
/// 使用累计边界取整，保证首尾精确贴合 total 且格间间距严格为 gap。
pub fn axis_layout(total: u32, count: u32, gap: u32) -> Vec<(u32, u32)> {
    if count == 0 {
        return Vec::new();
    }
    let total_gap = gap.saturating_mul(count - 1);
    let (avail, eff_gap) = if total_gap >= total {
        (total, 0)
    } else {
        (total - total_gap, gap)
    };
    let avail_f = avail as f64;
    let boundary = |k: u32| -> u32 { (k as f64 * avail_f / count as f64).round() as u32 };
    (0..count)
        .map(|i| {
            let start = boundary(i) + i.saturating_mul(eff_gap);
            // 最后一个格子的末尾不多算 gap，保证 end = avail + (count-1)*gap = total
            let end = boundary(i + 1) + i.saturating_mul(eff_gap);
            (start, end.saturating_sub(start))
        })
        .collect()
}

/// 按布局配置把照片拼成透明底图：竖向（每行 1 张）、横向（单行）或按列数自动换行。
/// 画布尺寸、间距、外边距与适应方式由配置决定；缺失或无法解码的照片留空（透明）。
pub fn compose_collage(
    photos: &[Option<PathBuf>],
    layout: &CollageLayoutConfig,
) -> Result<RgbaImage, CompositeError> {
    if layout.width == 0 || layout.height == 0 {
        return Err(CompositeError::layout_invalid(
            "collage width and height must be > 0",
        ));
    }
    if (layout.width as u64).saturating_mul(layout.height as u64) > 150_000_000 {
        return Err(CompositeError::layout_invalid(
            "collage canvas is too large (over 150 megapixels)",
        ));
    }
    let padding = layout.padding as u64;
    if padding * 2 >= layout.width as u64 || padding * 2 >= layout.height as u64 {
        return Err(CompositeError::layout_invalid(
            "collage padding leaves no room for cells",
        ));
    }
    let inner_w = (layout.width as u64 - padding * 2) as u32;
    let inner_h = (layout.height as u64 - padding * 2) as u32;

    let mut canvas = RgbaImage::new(layout.width, layout.height);
    let count = photos.len() as u32;
    if count == 0 {
        return Ok(canvas);
    }
    let cols = match layout.mode {
        CollageLayoutMode::Vertical => 1,
        CollageLayoutMode::Horizontal => count,
        CollageLayoutMode::Wrap => {
            if layout.columns == 0 {
                return Err(CompositeError::layout_invalid(
                    "collage columns must be > 0",
                ));
            }
            count.min(layout.columns)
        }
    };
    let rows = count.div_ceil(cols);
    let gap_x_total = layout.gap as u64 * cols.saturating_sub(1) as u64;
    let gap_y_total = layout.gap as u64 * rows.saturating_sub(1) as u64;
    if gap_x_total >= inner_w as u64 || gap_y_total >= inner_h as u64 {
        return Err(CompositeError::layout_invalid(
            "collage gap leaves no room for cells",
        ));
    }
    let xs = axis_layout(inner_w, cols, layout.gap);
    let ys = axis_layout(inner_h, rows, layout.gap);

    for (i, photo) in photos.iter().enumerate() {
        let Some(path) = photo else { continue };
        if path.as_os_str().is_empty() || !path.is_file() {
            continue;
        }
        let Ok(img) = image::open(path) else {
            continue;
        };
        let img = img.to_rgba8();
        let (col, row) = (i as u32 % cols, i as u32 / cols);
        let Some(&(x, cw)) = xs.get(col as usize) else {
            continue;
        };
        let Some(&(y, ch)) = ys.get(row as usize) else {
            continue;
        };
        if cw == 0 || ch == 0 {
            continue;
        }
        let fitted = crate::composite::fit_into_cell(&img, cw, ch, layout.fit);
        image::imageops::overlay(
            &mut canvas,
            &fitted,
            (padding + x as u64) as i64,
            (padding + y as u64) as i64,
        );
    }
    Ok(canvas)
}

/// 导入角色照片：居中裁剪为 320×320 并压缩为 JPEG，返回存储路径。
pub fn import_photo_in(root: &Path, source: &Path) -> Result<PathBuf, CompositeError> {
    if !source.is_file() {
        return Err(CompositeError::input_not_found(source.display().to_string()));
    }
    let img = image::open(source)
        .map_err(|e| CompositeError::decode_failed(format!("{}: {e}", source.display())))?
        .to_rgba8();
    let avatar = fit_into_cell(&img, AVATAR_SIZE, AVATAR_SIZE, FitMode::Cover);
    let dir = photos_dir_in(root);
    std::fs::create_dir_all(&dir).map_err(|e| CompositeError::io(e.to_string()))?;
    let dest = dir.join(format!("{}.jpg", Uuid::new_v4()));
    encode_rgba(&avatar, OutputFormat::Jpeg, Some(AVATAR_QUALITY), &dest)?;
    Ok(dest)
}

/// 删除照片（仅允许删除 roster-photos 目录内的文件，目录外一律忽略）。
pub fn remove_photo_in(root: &Path, photo: &Path) -> Result<(), CompositeError> {
    let dir = photos_dir_in(root);
    let Ok(dir_canon) = dir.canonicalize() else {
        return Ok(());
    };
    let Ok(file_canon) = photo.canonicalize() else {
        return Ok(());
    };
    if file_canon.parent() != Some(dir_canon.as_path()) {
        return Ok(());
    }
    std::fs::remove_file(&file_canon).map_err(|e| CompositeError::io(e.to_string()))?;
    Ok(())
}

/// 生成英文文本与透明底拼图（布局与画布尺寸由输入配置决定），写入 roster-tmp 目录。
pub fn generate_in(
    root: &Path,
    input: &RosterGenerateInput,
) -> Result<RosterGenerateResult, CompositeError> {
    let start = Instant::now();
    let names = parse_names(&input.text)?;

    let mut english_names: Vec<String> = Vec::with_capacity(names.len());
    let mut photos: Vec<Option<PathBuf>> = Vec::with_capacity(names.len());
    let mut unknown_names: Vec<String> = Vec::new();
    let mut matched: u32 = 0;

    for name in &names {
        match input.roles.iter().find(|role| role.chinese.trim() == name.as_str()) {
            Some(role) => {
                matched += 1;
                english_names.push(role.english.clone());
                let photo = role
                    .photo
                    .as_ref()
                    .filter(|p| !p.as_os_str().is_empty())
                    .cloned();
                photos.push(photo);
            }
            None => {
                english_names.push(UNKNOWN_NAME.to_string());
                photos.push(None);
                if !unknown_names.contains(name) {
                    unknown_names.push(name.clone());
                }
            }
        }
    }

    let english = build_english(&input.prefix, &english_names, &input.suffix);
    let canvas = compose_collage(&photos, &input.layout)?;

    let dir = tmp_dir_in(root);
    std::fs::create_dir_all(&dir).map_err(|e| CompositeError::io(e.to_string()))?;
    let out_path = dir.join(format!("{}.png", Uuid::new_v4()));
    encode_rgba(&canvas, OutputFormat::Png, None, &out_path)?;

    let total = names.len() as u32;
    Ok(RosterGenerateResult {
        english,
        image_path: out_path.to_string_lossy().into_owned(),
        width: input.layout.width,
        height: input.layout.height,
        elapsed_ms: start.elapsed().as_millis() as u64,
        matched,
        total,
        unknown_names,
    })
}

// ─────────────── 正式入口（使用应用数据目录） ───────────────

pub fn load_book() -> Result<RosterBook, CompositeError> {
    load_book_in(&crate::app_data_root())
}

pub fn save_book(book: &RosterBook) -> Result<(), CompositeError> {
    save_book_in(&crate::app_data_root(), book)
}

pub fn import_photo(source: &Path) -> Result<PathBuf, CompositeError> {
    import_photo_in(&crate::app_data_root(), source)
}

pub fn remove_photo(photo: &Path) -> Result<(), CompositeError> {
    remove_photo_in(&crate::app_data_root(), photo)
}

pub fn generate(input: &RosterGenerateInput) -> Result<RosterGenerateResult, CompositeError> {
    generate_in(&crate::app_data_root(), input)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::Role;
    use image::Rgba;

    fn layout(
        mode: CollageLayoutMode,
        columns: u32,
        width: u32,
        height: u32,
        gap: u32,
        padding: u32,
        fit: FitMode,
    ) -> CollageLayoutConfig {
        CollageLayoutConfig {
            mode,
            columns,
            width,
            height,
            gap,
            padding,
            fit,
        }
    }

    fn square_layout() -> CollageLayoutConfig {
        layout(CollageLayoutMode::Wrap, 2, 1200, 1200, 4, 0, FitMode::Stretch)
    }


    fn solid_png(path: &Path, w: u32, h: u32, color: [u8; 4]) {
        let img = RgbaImage::from_pixel(w, h, Rgba(color));
        img.save(path).unwrap();
    }

    fn role(id: &str, chinese: &str, english: &str, photo: Option<PathBuf>) -> Role {
        Role {
            id: id.to_string(),
            chinese: chinese.to_string(),
            english: english.to_string(),
            photo,
        }
    }

    #[test]
    fn parse_names_handles_separators_and_whitespace() {
        assert_eq!(
            parse_names(" 菲比 + 洛可可，A, B、C 
").unwrap(),
            vec!["菲比", "洛可可", "A", "B", "C"]
        );
        assert_eq!(parse_names("  单人  名  ").unwrap(), vec!["单人名"]);
        assert!(matches!(
            parse_names(" + ， , 、 ").unwrap_err(),
            CompositeError::InvalidInput { .. }
        ));
        assert!(matches!(
            parse_names("").unwrap_err(),
            CompositeError::InvalidInput { .. }
        ));
    }

    #[test]
    fn build_english_joins_with_plus() {
        assert_eq!(
            build_english("P|", &["A".into(), "B".into()], "|S"),
            "P|A+B|S"
        );
        assert_eq!(build_english("", &[], ""), "");
    }

    #[test]
    fn axis_layout_fills_total_with_exact_gaps() {
        for count in [1u32, 2, 3, 4, 5, 7, 10, 32] {
            let cells = axis_layout(1200, count, 4);
            assert_eq!(cells.len() as u32, count);
            assert_eq!(cells[0].0, 0);
            let last = cells.last().unwrap();
            assert_eq!(last.0 + last.1, 1200);
            for pair in cells.windows(2) {
                assert_eq!(pair[1].0, pair[0].0 + pair[0].1 + 4);
            }
            assert!(cells.iter().all(|(_, len)| *len > 0));
        }
        assert_eq!(axis_layout(1200, 1, 4), vec![(0, 1200)]);
        assert_eq!(axis_layout(1200, 2, 4), vec![(0, 598), (602, 598)]);
        assert!(axis_layout(1200, 0, 4).is_empty());
    }

    #[test]
    fn compose_collage_wrap_with_two_columns_uses_transparent_blank_cells() {
        let dir = tempfile::tempdir().unwrap();
        let red = dir.path().join("red.png");
        let blue = dir.path().join("blue.png");
        solid_png(&red, 40, 40, [255, 0, 0, 255]);
        solid_png(&blue, 10, 10, [0, 0, 255, 255]);

        // 4 个位置：2×2 网格，红 / 空 / 蓝 / 空
        let photos = vec![Some(red), None, Some(blue), None];
        let canvas = compose_collage(&photos, &square_layout()).unwrap();
        assert_eq!(canvas.dimensions(), (1200, 1200));
        let xs = axis_layout(1200, 2, 4);
        let ys = axis_layout(1200, 2, 4);
        let center = |x: (u32, u32), y: (u32, u32)| (x.0 + x.1 / 2, y.0 + y.1 / 2);
        let (cx0, cy0) = center(xs[0], ys[0]);
        let (cx1, cy1) = center(xs[1], ys[0]);
        let (cx2, cy2) = center(xs[0], ys[1]);
        let (cx3, cy3) = center(xs[1], ys[1]);
        assert_eq!(canvas.get_pixel(cx0, cy0).0, [255, 0, 0, 255]);
        assert_eq!(canvas.get_pixel(cx1, cy1).0[3], 0);
        assert_eq!(canvas.get_pixel(cx2, cy2).0, [0, 0, 255, 255]);
        assert_eq!(canvas.get_pixel(cx3, cy3).0[3], 0);
        // 间距处透明
        assert_eq!(canvas.get_pixel(xs[1].0 - 2, cy0).0[3], 0);
        assert_eq!(canvas.get_pixel(cx0, ys[1].0 - 2).0[3], 0);
    }

    #[test]
    fn compose_collage_supports_vertical_horizontal_and_custom_sizes() {
        let dir = tempfile::tempdir().unwrap();
        let red = dir.path().join("red.png");
        let blue = dir.path().join("blue.png");
        solid_png(&red, 40, 40, [255, 0, 0, 255]);
        solid_png(&blue, 40, 40, [0, 0, 255, 255]);

        // 竖向：单列、自定义 300×600
        let vertical = layout(CollageLayoutMode::Vertical, 2, 300, 600, 4, 0, FitMode::Stretch);
        let canvas = compose_collage(&[Some(red.clone()), Some(blue.clone())], &vertical).unwrap();
        assert_eq!(canvas.dimensions(), (300, 600));
        let ys = axis_layout(600, 2, 4);
        assert_eq!(canvas.get_pixel(150, ys[0].0 + ys[0].1 / 2).0, [255, 0, 0, 255]);
        assert_eq!(canvas.get_pixel(150, ys[1].0 + ys[1].1 / 2).0, [0, 0, 255, 255]);
        assert_eq!(canvas.get_pixel(150, ys[1].0 - 2).0[3], 0);

        // 横向：单行、自定义 600×300
        let horizontal = layout(CollageLayoutMode::Horizontal, 2, 600, 300, 4, 0, FitMode::Stretch);
        let canvas = compose_collage(
            &[Some(red.clone()), Some(blue.clone()), Some(red.clone())],
            &horizontal,
        )
        .unwrap();
        assert_eq!(canvas.dimensions(), (600, 300));
        let xs = axis_layout(600, 3, 4);
        assert_eq!(canvas.get_pixel(xs[0].0 + xs[0].1 / 2, 150).0, [255, 0, 0, 255]);
        assert_eq!(canvas.get_pixel(xs[1].0 + xs[1].1 / 2, 150).0, [0, 0, 255, 255]);
        assert_eq!(canvas.get_pixel(xs[2].0 + xs[2].1 / 2, 150).0, [255, 0, 0, 255]);

        // 换行：每行两张，3 张 → 2 列 2 行，第 3 张在左下
        let two = layout(CollageLayoutMode::Wrap, 2, 300, 300, 4, 0, FitMode::Stretch);
        let canvas =
            compose_collage(&[Some(red.clone()), Some(blue), Some(red)], &two).unwrap();
        let xs = axis_layout(300, 2, 4);
        let ys = axis_layout(300, 2, 4);
        assert_eq!(canvas.get_pixel(xs[0].0 + xs[0].1 / 2, ys[1].0 + ys[1].1 / 2).0, [255, 0, 0, 255]);
        assert_eq!(canvas.get_pixel(xs[1].0 + xs[1].1 / 2, ys[1].0 + ys[1].1 / 2).0[3], 0);
    }

    #[test]
    fn compose_collage_wrap_supports_dynamic_columns() {
        let dir = tempfile::tempdir().unwrap();
        let red = dir.path().join("red.png");
        let blue = dir.path().join("blue.png");
        solid_png(&red, 30, 30, [255, 0, 0, 255]);
        solid_png(&blue, 30, 30, [0, 0, 255, 255]);

        // 每行 3 列：4 张图排成 3 + 1，第 4 张换到下一行第一列
        let wrap = layout(CollageLayoutMode::Wrap, 3, 300, 300, 4, 0, FitMode::Stretch);
        let photos = vec![
            Some(red.clone()),
            Some(blue.clone()),
            Some(red.clone()),
            Some(blue.clone()),
        ];
        let canvas = compose_collage(&photos, &wrap).unwrap();
        let xs = axis_layout(300, 3, 4);
        let ys = axis_layout(300, 2, 4);
        let center = |x: (u32, u32), y: (u32, u32)| (x.0 + x.1 / 2, y.0 + y.1 / 2);
        let (cx0, cy0) = center(xs[0], ys[0]);
        let (cx1, cy1) = center(xs[1], ys[0]);
        let (cx2, cy2) = center(xs[2], ys[0]);
        let (cx3, cy3) = center(xs[0], ys[1]);
        let (cx4, cy4) = center(xs[1], ys[1]);
        assert_eq!(canvas.get_pixel(cx0, cy0).0, [255, 0, 0, 255]);
        assert_eq!(canvas.get_pixel(cx1, cy1).0, [0, 0, 255, 255]);
        assert_eq!(canvas.get_pixel(cx2, cy2).0, [255, 0, 0, 255]);
        assert_eq!(canvas.get_pixel(cx3, cy3).0, [0, 0, 255, 255]);
        assert_eq!(canvas.get_pixel(cx4, cy4).0[3], 0);

        // 动态列数为 0 属于非法布局
        let zero_cols = layout(CollageLayoutMode::Wrap, 0, 300, 300, 4, 0, FitMode::Stretch);
        assert!(matches!(
            compose_collage(&photos, &zero_cols).unwrap_err(),
            CompositeError::LayoutInvalid { .. }
        ));
    }

    #[test]
    fn compose_collage_padding_and_invalid_layouts() {
        let dir = tempfile::tempdir().unwrap();
        let red = dir.path().join("red.png");
        solid_png(&red, 20, 20, [255, 0, 0, 255]);
        let padded = layout(CollageLayoutMode::Vertical, 2, 200, 200, 0, 10, FitMode::Stretch);
        let canvas = compose_collage(&[Some(red)], &padded).unwrap();
        assert_eq!(canvas.dimensions(), (200, 200));
        assert_eq!(canvas.get_pixel(10, 10).0, [255, 0, 0, 255]);
        assert_eq!(canvas.get_pixel(9, 9).0[3], 0);

        let zero = layout(CollageLayoutMode::Vertical, 2, 0, 100, 0, 0, FitMode::Cover);
        assert!(matches!(
            compose_collage(&[], &zero).unwrap_err(),
            CompositeError::LayoutInvalid { .. }
        ));
        let too_much_padding = layout(CollageLayoutMode::Vertical, 2, 200, 200, 0, 100, FitMode::Cover);
        assert!(matches!(
            compose_collage(&[], &too_much_padding).unwrap_err(),
            CompositeError::LayoutInvalid { .. }
        ));
        let too_much_gap = layout(CollageLayoutMode::Horizontal, 2, 300, 100, 200, 0, FitMode::Cover);
        assert!(matches!(
            compose_collage(&[None, None, None], &too_much_gap).unwrap_err(),
            CompositeError::LayoutInvalid { .. }
        ));
    }

    #[test]
    fn compose_collage_handles_empty_and_broken_paths() {
        let canvas = compose_collage(&[], &square_layout()).unwrap();
        assert_eq!(canvas.dimensions(), (1200, 1200));
        assert_eq!(canvas.get_pixel(600, 600).0[3], 0);

        let broken = vec![Some(PathBuf::from("C:/definitely/not/here.png")), None];
        let canvas = compose_collage(&broken, &square_layout()).unwrap();
        assert_eq!(canvas.get_pixel(300, 300).0[3], 0);
    }

    #[test]
    fn book_roundtrip_and_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let empty = load_book_in(root).unwrap();
        assert_eq!(empty, default_book());
        assert_eq!(empty.prefix, DEFAULT_PREFIX);
        assert_eq!(empty.suffix, DEFAULT_SUFFIX);

        let mut book = default_book();
        book.prefix = "".to_string();
        book.suffix = " tail".to_string();
        book.roles.push(role("1", "菲比", "Phoebe", Some(PathBuf::from("C:/a.jpg"))));
        save_book_in(root, &book).unwrap();
        assert!(root.join("roster.json").is_file());
        let loaded = load_book_in(root).unwrap();
        assert_eq!(loaded, book);

        std::fs::write(root.join("roster.json"), "not json").unwrap();
        assert!(load_book_in(root).is_err());
    }

    #[test]
    fn import_photo_crops_square_jpeg() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("appdata");
        let src = dir.path().join("wide.png");
        solid_png(&src, 640, 320, [200, 50, 30, 255]);
        let stored = import_photo_in(&root, &src).unwrap();
        assert!(stored.is_file());
        assert_eq!(stored.parent(), Some(photos_dir_in(&root).as_path()));
        assert_eq!(stored.extension().and_then(|e| e.to_str()), Some("jpg"));
        let img = image::open(&stored).unwrap();
        assert_eq!((img.width(), img.height()), (AVATAR_SIZE, AVATAR_SIZE));
        let rgb = img.to_rgb8();
        let px = rgb.get_pixel(160, 160).0;
        assert!(px[0] > 150 && px[1] < 110 && px[2] < 90, "unexpected color {px:?}");

        assert!(matches!(
            import_photo_in(&root, &dir.path().join("missing.png")).unwrap_err(),
            CompositeError::InputNotFound { .. }
        ));
        let bad = dir.path().join("bad.png");
        std::fs::write(&bad, b"not image").unwrap();
        assert!(matches!(
            import_photo_in(&root, &bad).unwrap_err(),
            CompositeError::DecodeFailed { .. }
        ));
    }

    #[test]
    fn remove_photo_only_touches_photos_dir() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("appdata");
        let src = dir.path().join("p.png");
        solid_png(&src, 20, 20, [1, 2, 3, 255]);
        let stored = import_photo_in(&root, &src).unwrap();

        let outside = dir.path().join("keep.png");
        solid_png(&outside, 10, 10, [9, 9, 9, 255]);
        remove_photo_in(&root, &outside).unwrap();
        assert!(outside.is_file(), "outside file must not be deleted");

        remove_photo_in(&root, &stored).unwrap();
        assert!(!stored.exists());
        // 再次删除不存在文件不报错
        remove_photo_in(&root, &stored).unwrap();
    }

    #[test]
    fn generate_matches_names_builds_text_and_writes_collage() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("appdata");
        let red = dir.path().join("red.png");
        let blue = dir.path().join("blue.png");
        solid_png(&red, 60, 60, [255, 0, 0, 255]);
        solid_png(&blue, 60, 60, [0, 0, 255, 255]);

        let input = RosterGenerateInput {
            text: " 菲比 + 不存在 + 洛可可 + 菲比 ".to_string(),
            prefix: "Asia|Female|".to_string(),
            suffix: "|End".to_string(),
            roles: vec![
                role("a", "菲比", "Phoebe", Some(red)),
                role("b", "洛可可", "Rococo", Some(blue)),
                role("c", "无人", "Nobody", None),
            ],
            layout: square_layout(),
        };
        let res = generate_in(&root, &input).unwrap();
        assert_eq!(res.english, "Asia|Female|Phoebe+未知+Rococo+Phoebe|End");
        assert_eq!(res.matched, 3);
        assert_eq!(res.total, 4);
        assert_eq!(res.unknown_names, vec!["不存在"]);
        assert_eq!((res.width, res.height), (1200, 1200));
        assert!(Path::new(&res.image_path).is_file());
        assert_eq!(
            Path::new(&res.image_path).parent(),
            Some(tmp_dir_in(&root).as_path())
        );
        let img = image::open(&res.image_path).unwrap();
        assert_eq!((img.width(), img.height()), (1200, 1200));
        // 4 个位置 → 2×2：红 / 透明(未知) / 蓝 / 红
        let img = img.to_rgba8();
        let reddish = |p: &Rgba<u8>| p.0[0] > 180 && p.0[1] < 90 && p.0[2] < 90;
        let bluish = |p: &Rgba<u8>| p.0[2] > 180 && p.0[0] < 90 && p.0[1] < 90;
        let xs = axis_layout(1200, 2, 4);
        let ys = axis_layout(1200, 2, 4);
        let center = |x: (u32, u32), y: (u32, u32)| (x.0 + x.1 / 2, y.0 + y.1 / 2);
        let (cx0, cy0) = center(xs[0], ys[0]);
        let (cx1, cy1) = center(xs[1], ys[0]);
        let (cx2, cy2) = center(xs[0], ys[1]);
        let (cx3, cy3) = center(xs[1], ys[1]);
        assert!(reddish(img.get_pixel(cx0, cy0)), "cell0");
        assert_eq!(img.get_pixel(cx1, cy1).0[3], 0, "cell1 unknown");
        assert!(bluish(img.get_pixel(cx2, cy2)), "cell2");
        assert!(reddish(img.get_pixel(cx3, cy3)), "cell3 duplicate");
    }

    #[test]
    fn generate_rejects_empty_input_and_supports_roles_without_photos() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("appdata");
        let mut input = RosterGenerateInput {
            text: "  + ".to_string(),
            prefix: "P".into(),
            suffix: "S".into(),
            roles: vec![],
            layout: square_layout(),
        };
        assert!(matches!(
            generate_in(&root, &input).unwrap_err(),
            CompositeError::InvalidInput { .. }
        ));

        input.text = "甲".into();
        input.roles = vec![role("1", "甲", "Alpha", None)];
        let res = generate_in(&root, &input).unwrap();
        assert_eq!(res.english, "PAlphaS");
        assert!(res.unknown_names.is_empty());
        assert!(Path::new(&res.image_path).is_file());

        input.layout = layout(CollageLayoutMode::Vertical, 2, 400, 600, 0, 0, FitMode::Cover);
        let res = generate_in(&root, &input).unwrap();
        assert_eq!((res.width, res.height), (400, 600));
        let img = image::open(&res.image_path).unwrap();
        assert_eq!((img.width(), img.height()), (400, 600));
    }
}