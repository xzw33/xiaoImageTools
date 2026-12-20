use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Instant;

use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::contract::{
    DownloadEvent, DownloadFileOutcome, DownloadOperation, DownloadSummary, DownloadTargetCheck,
    ImageDownloadGroup, ImageDownloadPayload,
};
use crate::downloads::folders::resolve_dir_under;
use crate::downloads::http::{AllowedHosts, HttpClient, HttpOptions};
use crate::error::CompositeError;

fn selected_groups<'a>(
    payload: &'a ImageDownloadPayload,
    group_names: &[String],
) -> Result<Vec<&'a ImageDownloadGroup>, CompositeError> {
    if group_names.is_empty() {
        return Err(CompositeError::invalid_input("请至少选择一个组"));
    }
    let mut wanted = HashSet::new();
    for name in group_names {
        let group = payload.groups.iter().find(|group| &group.name == name).ok_or_else(|| {
            CompositeError::invalid_input(format!("下载数据中不存在组：{name}"))
        })?;
        wanted.insert(group.name.as_str());
    }
    Ok(payload
        .groups
        .iter()
        .filter(|group| wanted.contains(group.name.as_str()))
        .collect())
}

fn conflict_name(group: &ImageDownloadGroup, file_name: &str, include_group: bool) -> String {
    if include_group {
        format!("{}/{}", group.name, file_name)
    } else {
        file_name.to_string()
    }
}

pub(crate) fn check_download_target_in(
    source_root: &Path,
    payload: &ImageDownloadPayload,
    destination_segments: &[String],
    group_names: &[String],
) -> Result<DownloadTargetCheck, CompositeError> {
    let selected = selected_groups(payload, group_names)?;
    let base = resolve_dir_under(source_root, destination_segments)?;
    let multiple = payload.groups.len() > 1;
    let mut missing_folders = Vec::new();
    let mut conflicts = Vec::new();

    if !multiple {
        let group = selected[0];
        for image in &group.images {
            if base.join(&image.file_name).exists() {
                conflicts.push(conflict_name(group, &image.file_name, false));
            }
        }
    } else {
        for group in &selected {
            let folder = base.join(&group.name);
            if !folder.is_dir() {
                missing_folders.push(group.name.clone());
                continue;
            }
            for image in &group.images {
                if folder.join(&image.file_name).exists() {
                    conflicts.push(conflict_name(group, &image.file_name, true));
                }
            }
        }
    }

    Ok(DownloadTargetCheck {
        missing_folders,
        conflicts,
    })
}

fn download_target_dir(
    source_root: &Path,
    payload: &ImageDownloadPayload,
    destination_segments: &[String],
    group: &ImageDownloadGroup,
) -> Result<PathBuf, CompositeError> {
    let base = resolve_dir_under(source_root, destination_segments)?;
    if payload.groups.len() > 1 {
        let folder = base.join(&group.name);
        if !folder.is_dir() {
            return Err(CompositeError::invalid_input(format!(
                "缺少组文件夹：{}",
                group.name
            )));
        }
        Ok(folder)
    } else {
        Ok(base)
    }
}

pub(crate) fn download_payload_in<F>(
    source_root: &Path,
    payload: &ImageDownloadPayload,
    allowed_hosts: &[String],
    destination_segments: &[String],
    group_names: &[String],
    overwrite: bool,
    token: &CancellationToken,
    options: &HttpOptions,
    on_event: &mut F,
) -> Result<DownloadSummary, CompositeError>
where
    F: FnMut(DownloadEvent),
{
    let started = Instant::now();
    let selected = selected_groups(payload, group_names)?;
    let check = check_download_target_in(
        source_root,
        payload,
        destination_segments,
        group_names,
    )?;
    if !check.missing_folders.is_empty() {
        return Err(CompositeError::invalid_input(format!(
            "缺少组文件夹：{}",
            check.missing_folders.join("、")
        )));
    }
    let total_files = selected.iter().map(|group| group.images.len()).sum::<usize>() as u32;
    if total_files == 0 {
        return Err(CompositeError::invalid_input("选中的组没有可下载的图片"));
    }
    let hosts = AllowedHosts::new(allowed_hosts, options.allow_loopback)?;
    let client = HttpClient::new(hosts, options.clone(), token.clone())?;
    on_event(DownloadEvent::Started {
        operation: DownloadOperation::Download,
        total_files,
    });

    let mut succeeded = 0u32;
    let mut skipped = 0u32;
    let mut failed = 0u32;
    let mut cancelled = false;

    for group in &selected {
        let target_dir = download_target_dir(source_root, payload, destination_segments, group)?;
        for file in &group.images {
            if token.is_cancelled() {
                cancelled = true;
                break;
            }
            let destination = target_dir.join(&file.file_name);
            if destination.exists() && !overwrite {
                skipped += 1;
                on_event(DownloadEvent::File {
                    group_name: group.name.clone(),
                    file_name: file.file_name.clone(),
                    outcome: DownloadFileOutcome::Skipped,
                    message: Some("已存在同名文件".to_string()),
                });
                continue;
            }
            let temporary = target_dir.join(format!(".{}.part", Uuid::new_v4()));
            match client.download_file(&file.url, file.headers.as_ref(), &temporary) {
                Ok(()) => {
                    if let Err(error) = std::fs::rename(&temporary, &destination) {
                        let _ = std::fs::remove_file(&temporary);
                        failed += 1;
                        on_event(DownloadEvent::File {
                            group_name: group.name.clone(),
                            file_name: file.file_name.clone(),
                            outcome: DownloadFileOutcome::Failed,
                            message: Some(format!("保存文件失败：{error}")),
                        });
                    } else {
                        succeeded += 1;
                        on_event(DownloadEvent::File {
                            group_name: group.name.clone(),
                            file_name: file.file_name.clone(),
                            outcome: DownloadFileOutcome::Succeeded,
                            message: None,
                        });
                    }
                }
                Err(CompositeError::Cancelled) => {
                    let _ = std::fs::remove_file(&temporary);
                    cancelled = true;
                    break;
                }
                Err(error) => {
                    let _ = std::fs::remove_file(&temporary);
                    failed += 1;
                    on_event(DownloadEvent::File {
                        group_name: group.name.clone(),
                        file_name: file.file_name.clone(),
                        outcome: DownloadFileOutcome::Failed,
                        message: Some(error.to_string()),
                    });
                }
            }
        }
        if cancelled {
            break;
        }
    }

    let elapsed_ms = started.elapsed().as_millis() as u64;
    on_event(DownloadEvent::Done {
        succeeded,
        skipped,
        failed,
        elapsed_ms,
        cancelled,
    });
    Ok(DownloadSummary {
        succeeded,
        skipped,
        failed,
        elapsed_ms,
        cancelled,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::ImageDownloadImage;
    use crate::downloads::test_support::{TestResponse, TestServer};
    use std::time::Duration;

    fn test_options() -> HttpOptions {
        HttpOptions {
            allow_loopback: true,
            min_interval: Duration::ZERO,
            max_retries: 0,
        }
    }

    fn server_payload(
        server: &TestServer,
        groups: Vec<(&str, Vec<(&str, &str)>)>,
    ) -> ImageDownloadPayload {
        ImageDownloadPayload {
            schema_version: 1,
            title: None,
            notes: None,
            groups: groups
                .into_iter()
                .map(|(name, images)| ImageDownloadGroup {
                    name: name.to_string(),
                    images: images
                        .into_iter()
                        .map(|(path, file_name)| ImageDownloadImage {
                            url: server.url(path),
                            file_name: file_name.to_string(),
                            headers: None,
                        })
                        .collect(),
                })
                .collect(),
        }
    }
    #[test]
    fn checks_single_and_grouped_target_folders() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        std::fs::create_dir_all(root.join("target")).unwrap();
        let server = TestServer::start(|_, _, _| TestResponse::text(200, "ok"));
        let single = server_payload(&server, vec![("玛微卡", vec![("/a.png", "a.png")])]);
        std::fs::write(root.join("target/a.png"), b"existing").unwrap();
        let check = check_download_target_in(
            root,
            &single,
            &["target".to_string()],
            &["玛微卡".to_string()],
        )
        .unwrap();
        assert!(check.missing_folders.is_empty());
        assert_eq!(check.conflicts, vec!["a.png"]);

        std::fs::create_dir_all(root.join("base/Mavuika")).unwrap();
        let grouped = server_payload(
            &server,
            vec![
                ("Mavuika", vec![("/a.png", "a.png")]),
                ("Hutao", vec![("/b.png", "b.png")]),
            ],
        );
        std::fs::write(root.join("base/Mavuika/a.png"), b"existing").unwrap();
        let check = check_download_target_in(
            root,
            &grouped,
            &["base".to_string()],
            &["Mavuika".to_string(), "Hutao".to_string()],
        )
        .unwrap();
        assert_eq!(check.missing_folders, vec!["Hutao"]);
        assert_eq!(check.conflicts, vec!["Mavuika/a.png"]);
    }

    #[test]
    fn downloads_single_entry_and_respects_overwrite_policy() {
        let server = TestServer::start(|_method, path, _seq| match path {
            "/a.bin" => TestResponse::bytes(200, b"fresh-a"),
            "/b.bin" => TestResponse::bytes(200, b"fresh-b"),
            _ => TestResponse::text(404, "missing"),
        });
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        std::fs::create_dir_all(root.join("target")).unwrap();
        let plan = server_payload(
            &server,
            vec![(
                "玛微卡",
                vec![("/a.bin", "a.bin"), ("/b.bin", "b.bin")],
            )],
        );
        let hosts = vec![server.host.clone()];
        let destination = vec!["target".to_string()];
        let names = vec!["玛微卡".to_string()];
        let token = CancellationToken::new();
        let mut events = Vec::new();
        let mut overwrite_events = Vec::new();
        let summary = download_payload_in(
            root,
            &plan,
            &hosts,
            &destination,
            &names,
            false,
            &token,
            &test_options(),
            &mut |event| events.push(event),
        )
        .unwrap();
        assert_eq!(summary.succeeded, 2, "{events:?}");
        assert!(!summary.cancelled);
        assert_eq!(std::fs::read(root.join("target/a.bin")).unwrap(), b"fresh-a");
        assert_eq!(std::fs::read(root.join("target/b.bin")).unwrap(), b"fresh-b");
        assert!(events.iter().any(|event| matches!(
            event,
            DownloadEvent::File {
                outcome: DownloadFileOutcome::Succeeded,
                ..
            }
        )));

        std::fs::write(root.join("target/a.bin"), b"old-a").unwrap();
        let summary = download_payload_in(
            root,
            &plan,
            &hosts,
            &destination,
            &names,
            false,
            &token,
            &test_options(),
            &mut |_| {},
        )
        .unwrap();
        assert_eq!((summary.succeeded, summary.skipped, summary.failed), (0, 2, 0));
        assert_eq!(std::fs::read(root.join("target/a.bin")).unwrap(), b"old-a");

        let summary = download_payload_in(
            root,
            &plan,
            &hosts,
            &destination,
            &names,
            true,
            &token,
            &test_options(),
            &mut |event| overwrite_events.push(event),
        )
        .unwrap();
        assert_eq!(
            (summary.succeeded, summary.skipped, summary.failed),
            (2, 0, 0),
            "{overwrite_events:?}"
        );
        assert_eq!(std::fs::read(root.join("target/a.bin")).unwrap(), b"fresh-a");
    }

    #[test]
    fn downloads_grouped_entries_and_continues_after_file_failure() {
        let server = TestServer::start(|_method, path, _seq| match path {
            "/a.bin" => TestResponse::bytes(200, b"a"),
            "/b.bin" => TestResponse::bytes(200, b"b"),
            _ => TestResponse::text(404, "missing"),
        });
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        std::fs::create_dir_all(root.join("base/Mavuika")).unwrap();
        std::fs::create_dir_all(root.join("base/Hutao")).unwrap();
        let plan = server_payload(
            &server,
            vec![
                ("Mavuika", vec![("/a.bin", "a.bin"), ("/missing.bin", "missing.bin")]),
                ("Hutao", vec![("/b.bin", "b.bin")]),
            ],
        );
        let token = CancellationToken::new();
        let mut grouped_events = Vec::new();
        let summary = download_payload_in(
            root,
            &plan,
            &[server.host.clone()],
            &["base".to_string()],
            &["Mavuika".to_string(), "Hutao".to_string()],
            false,
            &token,
            &test_options(),
            &mut |event| grouped_events.push(event),
        )
        .unwrap();
        assert_eq!(
            (summary.succeeded, summary.failed, summary.skipped),
            (2, 1, 0),
            "{grouped_events:?}"
        );
        assert_eq!(std::fs::read(root.join("base/Mavuika/a.bin")).unwrap(), b"a");
        assert_eq!(std::fs::read(root.join("base/Hutao/b.bin")).unwrap(), b"b");
        assert!(!root.join("base/Mavuika/missing.bin").exists());

        std::fs::remove_dir_all(root.join("base/Hutao")).unwrap();
        let error = download_payload_in(
            root,
            &plan,
            &[server.host.clone()],
            &["base".to_string()],
            &["Mavuika".to_string(), "Hutao".to_string()],
            false,
            &token,
            &test_options(),
            &mut |_| {},
        )
        .unwrap_err();
        assert!(error.to_string().contains("缺少组文件夹"));
    }

    #[test]
    fn cancelled_token_leaves_completed_files_and_skips_remaining_work() {
        let server = TestServer::start(|_method, path, _seq| match path {
            "/a.bin" => TestResponse::bytes(200, b"a"),
            "/b.bin" => TestResponse::bytes(200, b"b"),
            _ => TestResponse::text(404, "missing"),
        });
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        std::fs::create_dir_all(root.join("target")).unwrap();
        let plan = server_payload(
            &server,
            vec![(
                "玛微卡",
                vec![("/a.bin", "a.bin"), ("/b.bin", "b.bin")],
            )],
        );
        let token = CancellationToken::new();
        token.cancel();
        let summary = download_payload_in(
            root,
            &plan,
            &[server.host.clone()],
            &["target".to_string()],
            &["玛微卡".to_string()],
            false,
            &token,
            &test_options(),
            &mut |_| {},
        )
        .unwrap();
        assert!(summary.cancelled);
        assert_eq!((summary.succeeded, summary.skipped, summary.failed), (0, 0, 0));
    }
}
