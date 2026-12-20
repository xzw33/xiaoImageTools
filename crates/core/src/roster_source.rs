use std::collections::hash_map::DefaultHasher;
use std::collections::HashSet;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use crate::composite::fit_into_cell;
use crate::contract::{FitMode, OutputFormat, RosterSourceImage, RosterSourceListing};
use crate::encode::encode_rgba;
use crate::error::CompositeError;

/// 选择器中缩略图的边长（最终头像仍由 import_photo 裁切为 320×320）
pub const SOURCE_THUMB_SIZE: u32 = 192;
pub const SOURCE_THUMB_QUALITY: u8 = 80;

const SOURCE_DIR_NAME: &str = "roster-source";
const THUMBS_DIR_NAME: &str = "roster-source-thumbs";
const SUPPORTED_EXTENSIONS: [&str; 5] = ["png", "jpg", "jpeg", "webp", "bmp"];

pub fn default_source_dir_in(root: &Path) -> PathBuf {
    root.join(SOURCE_DIR_NAME)
}

fn thumbs_dir_in(root: &Path) -> PathBuf {
    root.join(THUMBS_DIR_NAME)
}

/// 解析实际生效的来源目录。未指定时使用并准备默认目录；指定时要求目录已存在。
pub fn resolve_source_dir_in(
    root: &Path,
    configured: Option<&Path>,
) -> Result<PathBuf, CompositeError> {
    if let Some(dir) = configured {
        if !dir.is_dir() {
            return Err(CompositeError::input_not_found(format!(
                "图片来源目录不存在或不是文件夹：{}",
                dir.display()
            )));
        }
        return Ok(dir.to_path_buf());
    }
    let dir = default_source_dir_in(root);
    std::fs::create_dir_all(&dir).map_err(|e| {
        CompositeError::io(format!("创建默认图片来源目录 {} 失败：{e}", dir.display()))
    })?;
    Ok(dir)
}

struct SourceFile {
    path: PathBuf,
    file_name: String,
    folder_segments: Vec<String>,
}

fn is_supported_image(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            SUPPORTED_EXTENSIONS
                .iter()
                .any(|known| ext.eq_ignore_ascii_case(known))
        })
}

fn collect_source_files(
    dir: &Path,
    excluded_dir: &Path,
    folder_segments: &mut Vec<String>,
    out: &mut Vec<SourceFile>,
) -> Result<(), CompositeError> {
    let entries = std::fs::read_dir(dir)
        .map_err(|e| CompositeError::io(format!("读取来源目录 {} 失败：{e}", dir.display())))?;
    for entry in entries {
        let entry = entry
            .map_err(|e| CompositeError::io(format!("读取来源目录 {} 失败：{e}", dir.display())))?;
        let path = entry.path();
        let file_type = entry.file_type().map_err(|e| {
            CompositeError::io(format!("读取 {} 的文件类型失败：{e}", path.display()))
        })?;
        if file_type.is_dir() {
            if path == excluded_dir {
                continue;
            }
            folder_segments.push(entry.file_name().to_string_lossy().into_owned());
            collect_source_files(&path, excluded_dir, folder_segments, out)?;
            folder_segments.pop();
        } else if file_type.is_file() && is_supported_image(&path) {
            out.push(SourceFile {
                file_name: entry.file_name().to_string_lossy().into_owned(),
                folder_segments: folder_segments.clone(),
                path,
            });
        }
    }
    Ok(())
}

fn thumbnail_file_name(source: &Path) -> Result<String, CompositeError> {
    let canonical = source
        .canonicalize()
        .map_err(|e| CompositeError::io(format!("解析图片来源 {} 失败：{e}", source.display())))?;
    let metadata = std::fs::metadata(&canonical).map_err(|e| {
        CompositeError::io(format!(
            "读取图片来源信息 {} 失败：{e}",
            canonical.display()
        ))
    })?;
    let modified = metadata.modified().map_err(|e| {
        CompositeError::io(format!(
            "读取图片来源修改时间 {} 失败：{e}",
            canonical.display()
        ))
    })?;
    let mut hasher = DefaultHasher::new();
    canonical.hash(&mut hasher);
    metadata.len().hash(&mut hasher);
    modified.hash(&mut hasher);
    Ok(format!("{:016x}.jpg", hasher.finish()))
}

fn ensure_thumbnail(source: &Path, thumbnail: &Path) -> Result<bool, CompositeError> {
    if thumbnail.is_file() {
        return Ok(true);
    }
    let Ok(image) = image::open(source) else {
        return Ok(false);
    };
    let avatar = fit_into_cell(
        &image.to_rgba8(),
        SOURCE_THUMB_SIZE,
        SOURCE_THUMB_SIZE,
        FitMode::Cover,
    );
    let partial = thumbnail.with_extension("jpg.tmp");
    encode_rgba(
        &avatar,
        OutputFormat::Jpeg,
        Some(SOURCE_THUMB_QUALITY),
        &partial,
    )?;
    std::fs::rename(&partial, thumbnail).map_err(|e| {
        CompositeError::io(format!(
            "写入缩略图缓存 {} 失败：{e}",
            thumbnail.display()
        ))
    })?;
    Ok(true)
}

fn remove_stale_thumbnails(
    thumbs_dir: &Path,
    keep: &HashSet<String>,
) -> Result<(), CompositeError> {
    let entries = std::fs::read_dir(thumbs_dir).map_err(|e| {
        CompositeError::io(format!(
            "读取缩略图缓存目录 {} 失败：{e}",
            thumbs_dir.display()
        ))
    })?;
    for entry in entries {
        let entry = entry.map_err(|e| {
            CompositeError::io(format!(
                "读取缩略图缓存目录 {} 失败：{e}",
                thumbs_dir.display()
            ))
        })?;
        let path = entry.path();
        let file_type = entry.file_type().map_err(|e| {
            CompositeError::io(format!("读取 {} 的文件类型失败：{e}", path.display()))
        })?;
        if !file_type.is_file() {
            continue;
        }
        if !keep.contains(&entry.file_name().to_string_lossy().into_owned()) {
            std::fs::remove_file(&path).map_err(|e| {
                CompositeError::io(format!("清理缩略图缓存 {} 失败：{e}", path.display()))
            })?;
        }
    }
    Ok(())
}

/// 递归列出目录树中的可用图片；每个目录的图片归入对应的 folder_segments。
pub fn list_source_images_in(
    root: &Path,
    configured: Option<&Path>,
) -> Result<RosterSourceListing, CompositeError> {
    let dir = resolve_source_dir_in(root, configured)?;
    let thumbs_dir = thumbs_dir_in(root);
    std::fs::create_dir_all(&thumbs_dir).map_err(|e| {
        CompositeError::io(format!(
            "创建缩略图缓存目录 {} 失败：{e}",
            thumbs_dir.display()
        ))
    })?;

    let mut files = Vec::new();
    let mut folder_segments = Vec::new();
    collect_source_files(&dir, &thumbs_dir, &mut folder_segments, &mut files)?;
    files.sort_by(|a, b| a.path.cmp(&b.path));

    let mut images = Vec::new();
    let mut kept = HashSet::new();
    let mut skipped = 0u32;
    for file in files {
        let thumbnail_name = thumbnail_file_name(&file.path)?;
        let thumbnail_path = thumbs_dir.join(&thumbnail_name);
        if !ensure_thumbnail(&file.path, &thumbnail_path)? {
            skipped += 1;
            continue;
        }
        kept.insert(thumbnail_name);
        images.push(RosterSourceImage {
            path: file.path.to_string_lossy().into_owned(),
            file_name: file.file_name,
            folder_segments: file.folder_segments,
            thumbnail_path: thumbnail_path.to_string_lossy().into_owned(),
        });
    }
    remove_stale_thumbnails(&thumbs_dir, &kept)?;

    Ok(RosterSourceListing {
        dir: dir.to_string_lossy().into_owned(),
        images,
        skipped,
    })
}

// ─────────────── 正式入口（使用应用数据目录） ───────────────

pub fn resolve_source_dir(configured: Option<&Path>) -> Result<PathBuf, CompositeError> {
    resolve_source_dir_in(&crate::app_data_root(), configured)
}

pub fn list_source_images(
    configured: Option<&Path>,
) -> Result<RosterSourceListing, CompositeError> {
    list_source_images_in(&crate::app_data_root(), configured)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ExtendedColorType, GenericImageView};

    fn write_image(path: &Path, width: u32, height: u32, color: [u8; 4]) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let is_jpeg = path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("jpg"));
        if is_jpeg {
            let pixels = color[..3].repeat((width * height) as usize);
            image::save_buffer(path, &pixels, width, height, ExtendedColorType::Rgb8).unwrap();
        } else {
            let pixels = color.repeat((width * height) as usize);
            image::save_buffer(path, &pixels, width, height, ExtendedColorType::Rgba8).unwrap();
        }
    }

    fn sample_tree(root: &Path) -> PathBuf {
        let source = root.join("source");
        write_image(&source.join("root.png"), 24, 12, [255, 0, 0, 255]);
        write_image(&source.join("原神/玛微卡/b.png"), 16, 16, [0, 255, 0, 255]);
        write_image(&source.join("原神/胡桃/a.jpg"), 32, 16, [0, 0, 255, 255]);
        std::fs::create_dir_all(source.join("原神/空白子目录")).unwrap();
        std::fs::write(source.join("说明.txt"), "not an image").unwrap();
        source
    }

    #[test]
    fn resolves_default_and_requires_existing_custom_dir() {
        let temp = tempfile::tempdir().unwrap();
        let default = resolve_source_dir_in(temp.path(), None).unwrap();
        assert_eq!(default, default_source_dir_in(temp.path()));
        assert!(default.is_dir());

        let missing = temp.path().join("missing");
        let error = resolve_source_dir_in(temp.path(), Some(&missing)).unwrap_err();
        assert!(matches!(error, CompositeError::InputNotFound { .. }));
    }

    #[test]
    fn lists_images_recursively_with_folder_segments() {
        let temp = tempfile::tempdir().unwrap();
        let source = sample_tree(temp.path());
        let listing = list_source_images_in(temp.path(), Some(&source)).unwrap();

        assert_eq!(listing.dir, source.to_string_lossy());
        assert_eq!(listing.skipped, 0);
        assert_eq!(listing.images.len(), 3);

        let root_image = listing
            .images
            .iter()
            .find(|image| image.file_name == "root.png")
            .unwrap();
        assert!(root_image.folder_segments.is_empty());
        let mavuika = listing
            .images
            .iter()
            .find(|image| image.file_name == "b.png")
            .unwrap();
        assert_eq!(mavuika.folder_segments, vec!["原神", "玛微卡"]);
        let hutao = listing
            .images
            .iter()
            .find(|image| image.file_name == "a.jpg")
            .unwrap();
        assert_eq!(hutao.folder_segments, vec!["原神", "胡桃"]);

        for image in &listing.images {
            let thumbnail = image::open(&image.thumbnail_path).unwrap();
            assert_eq!(
                thumbnail.dimensions(),
                (SOURCE_THUMB_SIZE, SOURCE_THUMB_SIZE)
            );
            assert_eq!(
                thumbnail
                    .get_pixel(SOURCE_THUMB_SIZE - 1, SOURCE_THUMB_SIZE - 1)
                    .0[3],
                255
            );
        }
    }

    #[test]
    fn default_listing_creates_empty_dir_and_accepts_uppercase_extension() {
        let temp = tempfile::tempdir().unwrap();
        let empty = list_source_images_in(temp.path(), None).unwrap();
        assert_eq!(
            empty.dir,
            default_source_dir_in(temp.path()).to_string_lossy()
        );
        assert!(empty.images.is_empty());
        assert_eq!(empty.skipped, 0);

        write_image(
            &default_source_dir_in(temp.path()).join("Role.JPG"),
            16,
            16,
            [10, 20, 30, 255],
        );
        let listing = list_source_images_in(temp.path(), None).unwrap();
        assert_eq!(listing.images.len(), 1);
        assert_eq!(listing.images[0].file_name, "Role.JPG");
        assert!(listing.images[0].folder_segments.is_empty());
    }

    #[test]
    fn skips_broken_images_and_cleans_stale_thumbnails() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source");
        write_image(&source.join("valid.png"), 16, 16, [20, 30, 40, 255]);
        std::fs::write(source.join("broken.png"), b"not a png").unwrap();

        let first = list_source_images_in(temp.path(), Some(&source)).unwrap();
        assert_eq!(first.images.len(), 1);
        assert_eq!(first.skipped, 1);
        let stale_thumbnail = first.images[0].thumbnail_path.clone();
        assert!(Path::new(&stale_thumbnail).is_file());

        let other = temp.path().join("other");
        write_image(&other.join("other.png"), 16, 16, [100, 100, 100, 255]);
        let second = list_source_images_in(temp.path(), Some(&other)).unwrap();
        assert_eq!(second.images.len(), 1);
        assert!(!Path::new(&stale_thumbnail).exists());
        assert!(Path::new(&second.images[0].thumbnail_path).is_file());
    }

    #[test]
    fn changing_a_source_image_invalidates_its_thumbnail() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source");
        let file = source.join("role.png");
        write_image(&file, 16, 16, [255, 0, 0, 255]);
        let first = list_source_images_in(temp.path(), Some(&source)).unwrap();
        let first_thumb = first.images[0].thumbnail_path.clone();
        let reused = list_source_images_in(temp.path(), Some(&source)).unwrap();
        assert_eq!(reused.images[0].thumbnail_path, first_thumb);

        write_image(&file, 48, 32, [0, 255, 0, 255]);
        let second = list_source_images_in(temp.path(), Some(&source)).unwrap();
        let second_thumb = second.images[0].thumbnail_path.clone();
        assert_ne!(first_thumb, second_thumb);
        assert!(!Path::new(&first_thumb).exists());
        let thumbnail = image::open(&second_thumb).unwrap();
        assert_eq!(
            thumbnail.dimensions(),
            (SOURCE_THUMB_SIZE, SOURCE_THUMB_SIZE)
        );
        let pixel = thumbnail.get_pixel(0, 0).0;
        assert!(pixel[1] > 200 && pixel[0] < 20);
    }

    #[test]
    fn ignores_thumbnail_cache_dir_when_it_is_inside_source_tree() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path();
        write_image(&source.join("role.png"), 16, 16, [200, 100, 50, 255]);
        let first = list_source_images_in(temp.path(), Some(source)).unwrap();
        assert_eq!(first.images.len(), 1);

        write_image(
            &source.join(THUMBS_DIR_NAME).join("cached.jpg"),
            16,
            16,
            [1, 2, 3, 255],
        );
        let second = list_source_images_in(temp.path(), Some(source)).unwrap();
        assert_eq!(second.images.len(), 1);
        assert_eq!(second.images[0].file_name, "role.png");
    }

    #[test]
    fn listing_serializes_with_camel_case_fields() {
        let listing = RosterSourceListing {
            dir: "C:/source".to_string(),
            images: vec![RosterSourceImage {
                path: "C:/source/原神/玛微卡/a.png".to_string(),
                file_name: "a.png".to_string(),
                folder_segments: vec!["原神".to_string(), "玛微卡".to_string()],
                thumbnail_path: "C:/cache/a.jpg".to_string(),
            }],
            skipped: 0,
        };
        let value = serde_json::to_value(&listing).unwrap();
        assert_eq!(
            value,
            serde_json::json!({
                "dir": "C:/source",
                "images": [{
                    "path": "C:/source/原神/玛微卡/a.png",
                    "fileName": "a.png",
                    "folderSegments": ["原神", "玛微卡"],
                    "thumbnailPath": "C:/cache/a.jpg"
                }],
                "skipped": 0
            })
        );
    }
}
