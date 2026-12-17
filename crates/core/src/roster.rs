use std::path::{Path, PathBuf};
use std::time::Instant;

use image::imageops::FilterType;
use image::{Rgba, RgbaImage};
use serde_json;
use uuid::Uuid;

use crate::composite::fit_into_cell;
use crate::contract::{
    FitMode, OutputFormat, RosterBook, RosterGenerateInput, RosterGenerateResult,
};
use crate::encode::encode_rgba;
use crate::error::CompositeError;

/// 拼图固定边长（与原型一致）
pub const COLLAGE_SIZE: u32 = 1200;
/// 单元格间距
pub const COLLAGE_GAP: u32 = 4;
/// 画布底色 #f8f9fa
pub const COLLAGE_BG: [u8; 4] = [0xf8, 0xf9, 0xfa, 0xff];
/// 上传照片压缩后的边长
pub const AVATAR_SIZE: u32 = 320;
pub const AVATAR_QUALITY: u8 = 80;
pub const COLLAGE_QUALITY: u8 = 90;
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

/// 按原型的网格规则把照片拼成 1200×1200：列数 = ceil(sqrt(n))，行数 = ceil(n / 列数)。
/// 单元格内直接拉伸填满（与原型 ctx.drawImage 一致）；缺失或无法解码的照片留空。
pub fn compose_collage(photos: &[Option<PathBuf>]) -> Result<RgbaImage, CompositeError> {
    let mut canvas = RgbaImage::from_pixel(COLLAGE_SIZE, COLLAGE_SIZE, Rgba(COLLAGE_BG));
    let count = photos.len() as u32;
    if count == 0 {
        return Ok(canvas);
    }
    let cols = (count as f64).sqrt().ceil().max(1.0) as u32;
    let rows = count.div_ceil(cols);
    let xs = axis_layout(COLLAGE_SIZE, cols, COLLAGE_GAP);
    let ys = axis_layout(COLLAGE_SIZE, rows, COLLAGE_GAP);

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
        let fitted = image::imageops::resize(&img, cw, ch, FilterType::Triangle);
        image::imageops::overlay(&mut canvas, &fitted, x as i64, y as i64);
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

/// 生成英文文本 + 1200×1200 拼图，拼图写入 roster-tmp 目录。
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
    let canvas = compose_collage(&photos)?;

    let dir = tmp_dir_in(root);
    std::fs::create_dir_all(&dir).map_err(|e| CompositeError::io(e.to_string()))?;
    let out_path = dir.join(format!("{}.jpg", Uuid::new_v4()));
    encode_rgba(
        &canvas,
        OutputFormat::Jpeg,
        Some(COLLAGE_QUALITY),
        &out_path,
    )?;

    let total = names.len() as u32;
    Ok(RosterGenerateResult {
        english,
        image_path: out_path.to_string_lossy().into_owned(),
        width: COLLAGE_SIZE,
        height: COLLAGE_SIZE,
        elapsed_ms: start.elapsed().as_millis() as u64,
        matched,
        total,
        unknown_names,
    })
}

/// 另存为：把生成的拼图复制到用户指定路径。
pub fn export_image_in(source: &Path, dest: &Path) -> Result<(), CompositeError> {
    if !source.is_file() {
        return Err(CompositeError::input_not_found(source.display().to_string()));
    }
    if let Some(parent) = dest.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| CompositeError::io(e.to_string()))?;
        }
    }
    std::fs::copy(source, dest).map_err(|e| CompositeError::io(e.to_string()))?;
    Ok(())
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

pub fn export_image(source: &Path, dest: &Path) -> Result<(), CompositeError> {
    export_image_in(source, dest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::Role;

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
    fn compose_collage_layout_and_blank_cells() {
        let dir = tempfile::tempdir().unwrap();
        let red = dir.path().join("red.png");
        let blue = dir.path().join("blue.png");
        solid_png(&red, 40, 40, [255, 0, 0, 255]);
        solid_png(&blue, 10, 10, [0, 0, 255, 255]);

        // 4 个位置：2×2 网格，红 / 空 / 蓝 / 空
        let photos = vec![Some(red), None, Some(blue), None];
        let canvas = compose_collage(&photos).unwrap();
        assert_eq!(canvas.dimensions(), (1200, 1200));
        // 左上红
        assert_eq!(canvas.get_pixel(300, 300).0, [255, 0, 0, 255]);
        // 右上为空 → 底色
        assert_eq!(canvas.get_pixel(900, 300).0, COLLAGE_BG);
        // 左下蓝（整格拉伸填满）
        assert_eq!(canvas.get_pixel(300, 900).0, [0, 0, 255, 255]);
        assert_eq!(canvas.get_pixel(590, 1190).0, [0, 0, 255, 255]);
        // 右下为空 → 底色
        assert_eq!(canvas.get_pixel(900, 900).0, COLLAGE_BG);
        // 间距处为底色
        assert_eq!(canvas.get_pixel(600, 300).0, COLLAGE_BG);
        assert_eq!(canvas.get_pixel(300, 600).0, COLLAGE_BG);
    }

    #[test]
    fn compose_collage_3_and_5_items_use_sqrt_columns() {
        let dir = tempfile::tempdir().unwrap();
        let img = dir.path().join("c.png");
        solid_png(&img, 8, 8, [10, 120, 220, 255]);

        // 3 张 → 2 列 2 行；第 3 张在左下
        let canvas3 = compose_collage(&[Some(img.clone()), Some(img.clone()), Some(img.clone())]).unwrap();
        assert_eq!(canvas3.get_pixel(300, 300).0, [10, 120, 220, 255]);
        assert_eq!(canvas3.get_pixel(900, 300).0, [10, 120, 220, 255]);
        assert_eq!(canvas3.get_pixel(300, 900).0, [10, 120, 220, 255]);
        assert_eq!(canvas3.get_pixel(900, 900).0, COLLAGE_BG);

        // 5 张 → 3 列 2 行
        let five = vec![Some(img); 5];
        let canvas5 = compose_collage(&five).unwrap();
        let xs = axis_layout(COLLAGE_SIZE, 3, COLLAGE_GAP);
        let ys = axis_layout(COLLAGE_SIZE, 2, COLLAGE_GAP);
        // 第 5 张位于第 2 行第 2 列
        let (x, w) = xs[1];
        let (y, h) = ys[1];
        assert_eq!(canvas5.get_pixel(x + w / 2, y + h / 2).0, [10, 120, 220, 255]);
        // 第 2 行第 3 列未使用 → 底色
        let (x3, w3) = xs[2];
        assert_eq!(canvas5.get_pixel(x3 + w3 / 2, y + h / 2).0, COLLAGE_BG);
    }

    #[test]
    fn compose_collage_handles_empty_and_broken_paths() {
        let canvas = compose_collage(&[]).unwrap();
        assert_eq!(canvas.dimensions(), (1200, 1200));
        assert_eq!(canvas.get_pixel(600, 600).0, COLLAGE_BG);

        let broken = vec![Some(PathBuf::from("C:/definitely/not/here.png")), None];
        let canvas = compose_collage(&broken).unwrap();
        assert_eq!(canvas.get_pixel(300, 300).0, COLLAGE_BG);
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
        // 4 个位置 → 2×2：红 / 空(未知) / 蓝 / 红
        let img = img.to_rgba8();
        let reddish = |p: &Rgba<u8>| p.0[0] > 180 && p.0[1] < 90 && p.0[2] < 90;
        let bluish = |p: &Rgba<u8>| p.0[2] > 180 && p.0[0] < 90 && p.0[1] < 90;
        let bgish = |p: &Rgba<u8>| p.0[0] > 225 && p.0[1] > 225 && p.0[2] > 225;
        assert!(reddish(img.get_pixel(300, 300)), "cell0");
        assert!(bgish(img.get_pixel(900, 300)), "cell1 unknown");
        assert!(bluish(img.get_pixel(300, 900)), "cell2");
        assert!(reddish(img.get_pixel(900, 900)), "cell3 duplicate");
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
    }

    #[test]
    fn export_image_copies_to_destination() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("src.jpg");
        std::fs::write(&src, b"fake-jpg").unwrap();
        let dest = dir.path().join("nested/dir/out.jpg");
        export_image_in(&src, &dest).unwrap();
        assert_eq!(std::fs::read(&dest).unwrap(), b"fake-jpg");
        assert!(matches!(
            export_image_in(&dir.path().join("missing.jpg"), &dest).unwrap_err(),
            CompositeError::InputNotFound { .. }
        ));
    }
}