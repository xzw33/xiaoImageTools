use std::path::{Path, PathBuf};

use uuid::Uuid;

use crate::contract::{ScriptInfo, ScriptLibrary};
use crate::downloads::http::{parse_https_url, AllowedHosts};
use crate::downloads::validate_path_segment;
use crate::error::CompositeError;
use crate::scripts::runner::validate_script_source;

pub(crate) const LIBRARY_FILE_NAME: &str = "scripts.json";
pub(crate) const SCRIPTS_DIR_NAME: &str = "download-scripts";
const MAX_SCRIPT_BYTES: usize = 2 * 1024 * 1024;

pub(crate) fn library_path_in(root: &Path) -> PathBuf {
    root.join(LIBRARY_FILE_NAME)
}

pub(crate) fn scripts_dir_in(root: &Path) -> PathBuf {
    root.join(SCRIPTS_DIR_NAME)
}

fn script_path_in(root: &Path, script: &ScriptInfo) -> Result<PathBuf, CompositeError> {
    validate_path_segment(&script.file_name)?;
    Ok(scripts_dir_in(root).join(&script.file_name))
}

fn validate_script_id(id: &str) -> Result<(), CompositeError> {
    if id.is_empty()
        || !id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
    {
        return Err(CompositeError::invalid_input(format!(
            "脚本 ID 不合法：{id}"
        )));
    }
    Ok(())
}

fn read_validated_source(source_path: &Path) -> Result<String, CompositeError> {
    let metadata = std::fs::metadata(source_path).map_err(|e| {
        CompositeError::input_not_found(format!("脚本文件不存在：{}（{e}）", source_path.display()))
    })?;
    if metadata.len() > MAX_SCRIPT_BYTES as u64 {
        return Err(CompositeError::invalid_input(format!(
            "脚本文件超过大小上限 {} 字节",
            MAX_SCRIPT_BYTES
        )));
    }
    let source = std::fs::read_to_string(source_path)
        .map_err(|e| CompositeError::io(format!("读取脚本文件失败：{e}")))?;
    validate_script_source(&source)?;
    Ok(source)
}

fn validate_script_metadata(
    name: &str,
    source_url: &str,
    allowed_hosts: &[String],
) -> Result<(String, String, Vec<String>), CompositeError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(CompositeError::invalid_input("脚本名称不能为空"));
    }
    let hosts: Vec<String> = allowed_hosts
        .iter()
        .map(|host| host.trim().to_string())
        .collect();
    if hosts.iter().any(|host| host.is_empty()) {
        return Err(CompositeError::invalid_input("允许访问的域名不能为空"));
    }
    let allowed = AllowedHosts::new(&hosts, false)?;
    let url = parse_https_url(source_url.trim())?;
    allowed.check_url_syntax(&url)?;
    Ok((name.to_string(), url.to_string(), hosts))
}

pub fn load_library_in(root: &Path) -> Result<ScriptLibrary, CompositeError> {
    let path = library_path_in(root);
    if !path.is_file() {
        return Ok(ScriptLibrary::default());
    }
    let raw = std::fs::read_to_string(&path)
        .map_err(|e| CompositeError::io(format!("读取 scripts.json 失败：{e}")))?;
    serde_json::from_str(&raw)
        .map_err(|e| CompositeError::io(format!("解析 scripts.json 失败：{e}")))
}

fn save_library_in(root: &Path, library: &ScriptLibrary) -> Result<(), CompositeError> {
    std::fs::create_dir_all(root)
        .map_err(|e| CompositeError::io(format!("创建应用数据目录失败：{e}")))?;
    let json = serde_json::to_string_pretty(library)
        .map_err(|e| CompositeError::io(format!("序列化脚本库失败：{e}")))?;
    let path = library_path_in(root);
    let temporary = root.join("scripts.json.tmp");
    std::fs::write(&temporary, json)
        .map_err(|e| CompositeError::io(format!("写入脚本库失败：{e}")))?;
    std::fs::rename(&temporary, &path)
        .map_err(|e| CompositeError::io(format!("替换脚本库失败：{e}")))?;
    Ok(())
}

fn write_script_file(root: &Path, id: &str, source: &str) -> Result<String, CompositeError> {
    let file_name = format!("{id}.js");
    let dir = scripts_dir_in(root);
    std::fs::create_dir_all(&dir)
        .map_err(|e| CompositeError::io(format!("创建脚本目录失败：{e}")))?;
    let destination = dir.join(&file_name);
    let temporary = dir.join(format!("{id}.js.tmp"));
    std::fs::write(&temporary, source.as_bytes())
        .map_err(|e| CompositeError::io(format!("写入脚本临时文件失败：{e}")))?;
    std::fs::rename(&temporary, &destination)
        .map_err(|e| CompositeError::io(format!("保存脚本文件失败：{e}")))?;
    Ok(file_name)
}

pub fn upload_script_in(
    root: &Path,
    name: &str,
    source_url: &str,
    allowed_hosts: &[String],
    source_path: &Path,
) -> Result<ScriptLibrary, CompositeError> {
    let (name, source_url, allowed_hosts) =
        validate_script_metadata(name, source_url, allowed_hosts)?;
    let source = read_validated_source(source_path)?;
    let id = Uuid::new_v4().to_string();
    let file_name = write_script_file(root, &id, &source)?;

    let mut library = load_library_in(root)?;
    library.scripts.push(ScriptInfo {
        id,
        name,
        file_name,
        source_url,
        allowed_hosts,
    });
    save_library_in(root, &library)?;
    Ok(library)
}

pub fn replace_script_source_in(
    root: &Path,
    script_id: &str,
    source_path: &Path,
) -> Result<ScriptLibrary, CompositeError> {
    validate_script_id(script_id)?;
    let library = load_library_in(root)?;
    let script = library
        .scripts
        .iter()
        .find(|script| script.id == script_id)
        .ok_or_else(|| CompositeError::invalid_input(format!("脚本不存在：{script_id}")))?;
    let source = read_validated_source(source_path)?;
    write_script_file(root, &script.id, &source)?;
    Ok(library)
}

pub fn update_script_metadata_in(
    root: &Path,
    script_id: &str,
    name: &str,
    source_url: &str,
    allowed_hosts: &[String],
) -> Result<ScriptLibrary, CompositeError> {
    validate_script_id(script_id)?;
    let (name, source_url, allowed_hosts) =
        validate_script_metadata(name, source_url, allowed_hosts)?;
    let mut library = load_library_in(root)?;
    let script = library
        .scripts
        .iter_mut()
        .find(|script| script.id == script_id)
        .ok_or_else(|| CompositeError::invalid_input(format!("脚本不存在：{script_id}")))?;
    script.name = name;
    script.source_url = source_url;
    script.allowed_hosts = allowed_hosts;
    save_library_in(root, &library)?;
    Ok(library)
}

pub fn remove_script_in(root: &Path, script_id: &str) -> Result<ScriptLibrary, CompositeError> {
    let mut library = load_library_in(root)?;
    let index = library
        .scripts
        .iter()
        .position(|script| script.id == script_id)
        .ok_or_else(|| CompositeError::invalid_input(format!("脚本不存在：{script_id}")))?;
    let script = library.scripts.remove(index);
    save_library_in(root, &library)?;
    let path = script_path_in(root, &script)?;
    match std::fs::remove_file(&path) {
        Ok(()) => Ok(library),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(library),
        Err(error) => Err(CompositeError::io(format!(
            "删除脚本文件 {} 失败：{error}",
            path.display()
        ))),
    }
}

pub fn load_script_source_in(
    root: &Path,
    script: &ScriptInfo,
) -> Result<String, CompositeError> {
    let path = script_path_in(root, script)?;
    std::fs::read_to_string(&path)
        .map_err(|e| CompositeError::io(format!("读取脚本 {} 失败：{e}", path.display())))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_source(root: &Path, name: &str, source: &str) -> PathBuf {
        let path = root.join(name);
        std::fs::write(&path, source).unwrap();
        path
    }

    const VALID_SOURCE: &str = "export default async function plan(ctx) { return { schemaVersion: 1, groups: [] } }";

    fn upload(root: &Path, temp: &Path, name: &str) -> ScriptLibrary {
        let source = write_source(temp, "plan.js", VALID_SOURCE);
        upload_script_in(
            root,
            name,
            "https://example.com/characters",
            &["example.com".to_string()],
            &source,
        )
        .unwrap()
    }

    #[test]
    fn uploads_script_with_metadata_and_removes_it() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("data");
        let library = upload(&root, temp.path(), "列表脚本");
        assert_eq!(library.scripts.len(), 1);
        let script = library.scripts[0].clone();
        assert_eq!(script.source_url, "https://example.com/characters");
        assert_eq!(script.allowed_hosts, vec!["example.com".to_string()]);
        assert!(scripts_dir_in(&root).join(&script.file_name).is_file());
        assert!(load_script_source_in(&root, &script)
            .unwrap()
            .contains("export default"));

        let library = remove_script_in(&root, &script.id).unwrap();
        assert!(library.scripts.is_empty());
        assert!(!scripts_dir_in(&root).join(&script.file_name).exists());
    }

    #[test]
    fn rejects_source_url_outside_allowed_hosts() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("data");
        let source = write_source(temp.path(), "plan.js", VALID_SOURCE);
        assert!(upload_script_in(
            &root,
            "坏链接",
            "https://other.example/list",
            &["example.com".to_string()],
            &source,
        )
        .is_err());
    }

    #[test]
    fn replaces_script_source_and_updates_metadata() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("data");
        let library = upload(&root, temp.path(), "v1");
        let script = library.scripts[0].clone();
        let second = write_source(
            temp.path(),
            "second.js",
            "export default function plan(ctx) { return { schemaVersion: 1, groups: [] } }",
        );
        let library = replace_script_source_in(&root, &script.id, &second).unwrap();
        assert_eq!(library.scripts.len(), 1);
        assert!(load_script_source_in(&root, &library.scripts[0])
            .unwrap()
            .contains("export default function plan"));

        let library = update_script_metadata_in(
            &root,
            &script.id,
            "v2",
            "https://images.example.org/list",
            &["images.example.org".to_string()],
        )
        .unwrap();
        assert_eq!(library.scripts[0].name, "v2");
        assert_eq!(library.scripts[0].source_url, "https://images.example.org/list");

        let invalid = write_source(temp.path(), "invalid.js", "export default function (");
        assert!(replace_script_source_in(&root, &script.id, &invalid).is_err());
        assert!(load_script_source_in(&root, &library.scripts[0])
            .unwrap()
            .contains("export default function plan"));
    }

    #[test]
    fn library_round_trips_and_defaults_when_missing() {
        let temp = tempfile::tempdir().unwrap();
        assert_eq!(load_library_in(temp.path()).unwrap(), ScriptLibrary::default());
        let library = ScriptLibrary {
            scripts: vec![ScriptInfo {
                id: "s1".to_string(),
                name: "脚本".to_string(),
                file_name: "s1.js".to_string(),
                source_url: "https://example.com/list".to_string(),
                allowed_hosts: vec!["example.com".to_string()],
            }],
        };
        save_library_in(temp.path(), &library).unwrap();
        assert_eq!(load_library_in(temp.path()).unwrap(), library);
    }
}
