mod engine;
mod folders;
pub(crate) mod http;
#[cfg(test)]
pub(crate) mod test_support;

use std::path::Path;

use tokio_util::sync::CancellationToken;

use crate::contract::{
    DownloadEvent, DownloadSummary, DownloadTargetCheck, ImageDownloadPayload, SourceFolderEntry,
};
use crate::downloads::http::HttpOptions;
use crate::error::CompositeError;

pub(crate) use folders::validate_path_segment;

pub fn list_source_folders(
    configured: Option<&Path>,
    parent_segments: &[String],
) -> Result<Vec<SourceFolderEntry>, CompositeError> {
    folders::list_source_folders(configured, parent_segments)
}

pub fn create_source_folder(
    configured: Option<&Path>,
    parent_segments: &[String],
    name: &str,
) -> Result<SourceFolderEntry, CompositeError> {
    folders::create_source_folder(configured, parent_segments, name)
}

pub fn check_download_target(
    configured: Option<&Path>,
    payload: &ImageDownloadPayload,
    destination_segments: &[String],
    group_names: &[String],
) -> Result<DownloadTargetCheck, CompositeError> {
    let root = crate::roster_source::resolve_source_dir(configured)?;
    engine::check_download_target_in(&root, payload, destination_segments, group_names)
}

#[allow(clippy::too_many_arguments)]
pub fn download_payload<F>(
    configured: Option<&Path>,
    payload: &ImageDownloadPayload,
    allowed_hosts: &[String],
    destination_segments: &[String],
    group_names: &[String],
    overwrite: bool,
    token: &CancellationToken,
    on_event: &mut F,
) -> Result<DownloadSummary, CompositeError>
where
    F: FnMut(DownloadEvent),
{
    let root = crate::roster_source::resolve_source_dir(configured)?;
    engine::download_payload_in(
        &root,
        payload,
        allowed_hosts,
        destination_segments,
        group_names,
        overwrite,
        token,
        &HttpOptions::default(),
        on_event,
    )
}
