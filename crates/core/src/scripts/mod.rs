mod payload;
mod runner;
mod store;

use std::path::{Path, PathBuf};

use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::contract::{ImageDownloadPayload, ScriptLibrary};
use crate::downloads::http::HttpOptions;
use crate::error::CompositeError;

#[derive(Debug, Clone)]
pub struct PreparedScriptPayload {
    pub payload_id: String,
    pub script_id: String,
    pub payload: ImageDownloadPayload,
    pub allowed_hosts: Vec<String>,
}

fn app_root() -> PathBuf {
    crate::app_data_root()
}

pub fn load_library() -> Result<ScriptLibrary, CompositeError> {
    store::load_library_in(&app_root())
}

pub fn upload_script(
    name: &str,
    source_url: &str,
    allowed_hosts: &[String],
    source_path: &Path,
) -> Result<ScriptLibrary, CompositeError> {
    store::upload_script_in(&app_root(), name, source_url, allowed_hosts, source_path)
}

pub fn replace_script_source(
    script_id: &str,
    source_path: &Path,
) -> Result<ScriptLibrary, CompositeError> {
    store::replace_script_source_in(&app_root(), script_id, source_path)
}

pub fn update_script_metadata(
    script_id: &str,
    name: &str,
    source_url: &str,
    allowed_hosts: &[String],
) -> Result<ScriptLibrary, CompositeError> {
    store::update_script_metadata_in(&app_root(), script_id, name, source_url, allowed_hosts)
}

pub fn remove_script(script_id: &str) -> Result<ScriptLibrary, CompositeError> {
    store::remove_script_in(&app_root(), script_id)
}

pub fn scripts_dir() -> Result<PathBuf, CompositeError> {
    let dir = store::scripts_dir_in(&app_root());
    std::fs::create_dir_all(&dir)
        .map_err(|e| CompositeError::io(format!("创建脚本目录 {} 失败：{e}", dir.display())))?;
    Ok(dir)
}

/// 执行脚本库中的脚本，返回校验后的标准图片下载数据。
pub fn run_script(
    script_id: &str,
    token: &CancellationToken,
) -> Result<PreparedScriptPayload, CompositeError> {
    let root = app_root();
    let library = store::load_library_in(&root)?;
    let script = library
        .scripts
        .iter()
        .find(|script| script.id == script_id)
        .ok_or_else(|| CompositeError::invalid_input(format!("脚本不存在：{script_id}")))?;
    let source = store::load_script_source_in(&root, script)?;
    let payload = runner::run_script_payload(
        &source,
        &script.source_url,
        &script.allowed_hosts,
        token,
        &HttpOptions::default(),
    )?;
    Ok(PreparedScriptPayload {
        payload_id: Uuid::new_v4().to_string(),
        script_id: script.id.clone(),
        payload,
        allowed_hosts: script.allowed_hosts.clone(),
    })
}
