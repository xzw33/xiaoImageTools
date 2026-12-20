use std::path::{Path, PathBuf};

use crate::contract::SourceFolderEntry;
use crate::error::CompositeError;

const MAX_SEGMENT_CHARS: usize = 200;

/// 校验 Windows 目录/文件名，不修改用户输入，不合法时直接报错。
pub fn validate_path_segment(name: &str) -> Result<(), CompositeError> {
    if name.is_empty() || name.trim() != name {
        return Err(CompositeError::invalid_input(format!(
            "名称“{name}”不能为空或以空白开头/结尾"
        )));
    }
    if name.chars().count() > MAX_SEGMENT_CHARS {
        return Err(CompositeError::invalid_input(format!(
            "名称“{name}”超过 {MAX_SEGMENT_CHARS} 个字符"
        )));
    }
    if name == "." || name == ".." {
        return Err(CompositeError::invalid_input("名称不能是 . 或 .."));
    }
    if name.ends_with('.') {
        return Err(CompositeError::invalid_input(format!(
            "名称“{name}”不能以句点结尾"
        )));
    }
    if name
        .chars()
        .any(|c| c <= '\u{1f}' || c == '\u{7f}' || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*'))
    {
        return Err(CompositeError::invalid_input(format!(
            "名称“{name}”包含 Windows 不允许的字符"
        )));
    }
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase();
    let reserved_number = |prefix: &str| {
        stem.len() == prefix.len() + 1
            && stem.starts_with(prefix)
            && matches!(stem.as_bytes()[prefix.len()], b'1'..=b'9')
    };
    if matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || reserved_number("COM")
        || reserved_number("LPT")
    {
        return Err(CompositeError::invalid_input(format!(
            "名称“{name}”是 Windows 保留名称"
        )));
    }
    Ok(())
}

/// 把来源根目录内的相对段数组解析为真实目录，并保证不会越出根目录。
pub(crate) fn resolve_dir_under(
    root: &Path,
    segments: &[String],
) -> Result<PathBuf, CompositeError> {
    let root = std::fs::canonicalize(root).map_err(|e| {
        CompositeError::input_not_found(format!("来源文件夹不存在：{}（{e}）", root.display()))
    })?;
    let mut path = root.clone();
    for segment in segments {
        validate_path_segment(segment)?;
        path.push(segment);
    }
    let resolved = std::fs::canonicalize(&path).map_err(|e| {
        CompositeError::input_not_found(format!("文件夹不存在：{}（{e}）", path.display()))
    })?;
    if !resolved.starts_with(&root) {
        return Err(CompositeError::invalid_input("目标路径超出了当前来源文件夹"));
    }
    if !resolved.is_dir() {
        return Err(CompositeError::invalid_input(format!(
            "目标不是文件夹：{}",
            resolved.display()
        )));
    }
    Ok(resolved)
}

pub fn list_source_folders_in(
    root: &Path,
    parent_segments: &[String],
) -> Result<Vec<SourceFolderEntry>, CompositeError> {
    let parent = resolve_dir_under(root, parent_segments)?;
    let entries = std::fs::read_dir(&parent).map_err(|e| {
        CompositeError::io(format!("读取文件夹 {} 失败：{e}", parent.display()))
    })?;
    let mut folders = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| {
            CompositeError::io(format!("读取文件夹 {} 失败：{e}", parent.display()))
        })?;
        let file_type = entry.file_type().map_err(|e| {
            CompositeError::io(format!("读取 {} 的文件类型失败：{e}", entry.path().display()))
        })?;
        if !file_type.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let mut segments = parent_segments.to_vec();
        segments.push(name.clone());
        folders.push(SourceFolderEntry { name, segments });
    }
    folders.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.name.cmp(&b.name))
    });
    Ok(folders)
}

pub fn create_source_folder_in(
    root: &Path,
    parent_segments: &[String],
    name: &str,
) -> Result<SourceFolderEntry, CompositeError> {
    validate_path_segment(name)?;
    let parent = resolve_dir_under(root, parent_segments)?;
    let path = parent.join(name);
    std::fs::create_dir(&path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::AlreadyExists {
            CompositeError::invalid_input(format!("同名文件或文件夹已存在：{name}"))
        } else {
            CompositeError::io(format!("创建文件夹 {} 失败：{e}", path.display()))
        }
    })?;
    let mut segments = parent_segments.to_vec();
    segments.push(name.to_string());
    Ok(SourceFolderEntry {
        name: name.to_string(),
        segments,
    })
}

pub fn list_source_folders(
    configured: Option<&Path>,
    parent_segments: &[String],
) -> Result<Vec<SourceFolderEntry>, CompositeError> {
    let root = crate::roster_source::resolve_source_dir(configured)?;
    list_source_folders_in(&root, parent_segments)
}

pub fn create_source_folder(
    configured: Option<&Path>,
    parent_segments: &[String],
    name: &str,
) -> Result<SourceFolderEntry, CompositeError> {
    let root = crate::roster_source::resolve_source_dir(configured)?;
    create_source_folder_in(&root, parent_segments, name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_windows_path_segments() {
        for valid in ["原神", "角色 图", "a-b_c.png"] {
            validate_path_segment(valid).unwrap();
        }
        for invalid in ["", " 名称", "名称 ", ".", "..", "a/b", "a\\b", "a:b", "CON", "con.png", "COM1", "名称."] {
            assert!(
                matches!(
                    validate_path_segment(invalid),
                    Err(CompositeError::InvalidInput { .. })
                ),
                "expected invalid segment: {invalid}"
            );
        }
    }

    #[test]
    fn lists_and_creates_nested_folders_within_root() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("source");
        std::fs::create_dir_all(&root).unwrap();

        let game = create_source_folder_in(&root, &[], "原神").unwrap();
        assert_eq!(game.segments, vec!["原神"]);
        let category = create_source_folder_in(&root, &game.segments, "角色").unwrap();
        assert_eq!(category.segments, vec!["原神", "角色"]);
        create_source_folder_in(&root, &category.segments, "玛微卡").unwrap();

        let top = list_source_folders_in(&root, &[]).unwrap();
        assert_eq!(top.len(), 1);
        assert_eq!(top[0].name, "原神");
        let children = list_source_folders_in(&root, &category.segments).unwrap();
        assert_eq!(children[0].name, "玛微卡");
        assert!(matches!(
            create_source_folder_in(&root, &[], "原神"),
            Err(CompositeError::InvalidInput { .. })
        ));
    }

    #[test]
    fn rejects_missing_and_traversing_parent_segments() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("source");
        std::fs::create_dir_all(&root).unwrap();
        assert!(matches!(
            list_source_folders_in(&root, &["..".to_string()]),
            Err(CompositeError::InvalidInput { .. })
        ));
        assert!(matches!(
            list_source_folders_in(&root, &["missing".to_string()]),
            Err(CompositeError::InputNotFound { .. })
        ));
    }
}
