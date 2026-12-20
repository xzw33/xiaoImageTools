use std::collections::{BTreeMap, HashSet};

use serde::Deserialize;
use url::Url;

use crate::contract::{ImageDownloadGroup, ImageDownloadImage, ImageDownloadPayload};
use crate::downloads::http::{validate_custom_headers, AllowedHosts};
use crate::downloads::validate_path_segment;
use crate::error::CompositeError;

pub(crate) const PAYLOAD_SCHEMA_VERSION: u32 = 1;
const MAX_GROUPS: usize = 500;
const MAX_GROUP_IMAGES: usize = 1000;
const MAX_TOTAL_IMAGES: usize = 5000;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RawImageDownloadPayload {
    pub(crate) schema_version: u32,
    #[serde(default)]
    pub(crate) title: Option<String>,
    #[serde(default)]
    pub(crate) notes: Option<String>,
    pub(crate) groups: Vec<RawImageDownloadGroup>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RawImageDownloadGroup {
    pub(crate) name: String,
    pub(crate) images: Vec<RawImageDownloadImage>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RawImageDownloadImage {
    pub(crate) url: String,
    pub(crate) file_name: String,
    #[serde(default)]
    pub(crate) headers: Option<BTreeMap<String, String>>,
}

fn payload_error(message: impl Into<String>) -> CompositeError {
    CompositeError::script_failed(message)
}

pub(crate) fn validate_payload(
    raw: RawImageDownloadPayload,
    allowed_hosts: &[String],
    allow_loopback: bool,
) -> Result<ImageDownloadPayload, CompositeError> {
    if raw.schema_version != PAYLOAD_SCHEMA_VERSION {
        return Err(payload_error(format!(
            "脚本返回的 schemaVersion 必须为 {PAYLOAD_SCHEMA_VERSION}，实际为 {}",
            raw.schema_version
        )));
    }
    let hosts = AllowedHosts::new(allowed_hosts, allow_loopback)?;
    if raw.groups.len() > MAX_GROUPS {
        return Err(payload_error(format!(
            "脚本返回了 {} 个组，超过上限 {MAX_GROUPS}",
            raw.groups.len()
        )));
    }

    let mut group_names = HashSet::new();
    let mut total_images = 0usize;
    let mut groups = Vec::with_capacity(raw.groups.len());
    for (group_index, group) in raw.groups.into_iter().enumerate() {
        let position = group_index + 1;
        validate_path_segment(&group.name).map_err(|error| {
            payload_error(format!("第 {position} 个组的名称不能用作文件夹名：{error}"))
        })?;
        if !group_names.insert(group.name.to_lowercase()) {
            return Err(payload_error(format!(
                "脚本返回了重复的组名称：{}",
                group.name
            )));
        }
        if group.images.len() > MAX_GROUP_IMAGES {
            return Err(payload_error(format!(
                "组“{}”包含 {} 张图片，超过上限 {MAX_GROUP_IMAGES}",
                group.name,
                group.images.len()
            )));
        }
        let mut file_names = HashSet::new();
        let mut images = Vec::with_capacity(group.images.len());
        for (image_index, image) in group.images.into_iter().enumerate() {
            let position = image_index + 1;
            let url = Url::parse(image.url.trim()).map_err(|error| {
                payload_error(format!(
                    "组“{}”第 {position} 张图片 URL 不合法：{error}",
                    group.name
                ))
            })?;
            hosts.check_url_syntax(&url).map_err(|error| {
                payload_error(format!(
                    "组“{}”第 {position} 张图片 URL 不被允许：{error}",
                    group.name
                ))
            })?;
            validate_path_segment(&image.file_name).map_err(|error| {
                payload_error(format!(
                    "组“{}”第 {position} 张图片文件名不合法：{error}",
                    group.name
                ))
            })?;
            if !file_names.insert(image.file_name.to_lowercase()) {
                return Err(payload_error(format!(
                    "组“{}”包含重复图片文件名：{}",
                    group.name, image.file_name
                )));
            }
            total_images += 1;
            if total_images > MAX_TOTAL_IMAGES {
                return Err(payload_error(format!(
                    "脚本返回的图片总数超过上限 {MAX_TOTAL_IMAGES}"
                )));
            }
            let headers = image.headers.unwrap_or_default();
            validate_custom_headers(&headers).map_err(|error| {
                payload_error(format!(
                    "组“{}”第 {position} 张图片的请求头不合法：{error}",
                    group.name
                ))
            })?;
            images.push(ImageDownloadImage {
                url: url.to_string(),
                file_name: image.file_name,
                headers: if headers.is_empty() {
                    None
                } else {
                    Some(headers)
                },
            });
        }
        groups.push(ImageDownloadGroup {
            name: group.name,
            images,
        });
    }

    Ok(ImageDownloadPayload {
        schema_version: raw.schema_version,
        title: raw.title,
        notes: raw.notes,
        groups,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw_payload(groups: Vec<(&str, Vec<(&str, &str)>)>) -> RawImageDownloadPayload {
        RawImageDownloadPayload {
            schema_version: PAYLOAD_SCHEMA_VERSION,
            title: None,
            notes: None,
            groups: groups
                .into_iter()
                .map(|(name, images)| RawImageDownloadGroup {
                    name: name.to_string(),
                    images: images
                        .into_iter()
                        .map(|(url, file_name)| RawImageDownloadImage {
                            url: url.to_string(),
                            file_name: file_name.to_string(),
                            headers: None,
                        })
                        .collect(),
                })
                .collect(),
        }
    }

    fn validate(
        raw: RawImageDownloadPayload,
        hosts: &[&str],
    ) -> Result<ImageDownloadPayload, CompositeError> {
        let hosts = hosts.iter().map(|host| host.to_string()).collect::<Vec<_>>();
        validate_payload(raw, &hosts, false)
    }

    #[test]
    fn validates_standard_payload_and_rejects_invalid_shapes() {
        let payload = validate(
            raw_payload(vec![(
                "玛微卡",
                vec![("https://example.com/a.png", "a.png")],
            )]),
            &["example.com"],
        )
        .unwrap();
        assert_eq!(payload.schema_version, 1);
        assert_eq!(payload.groups[0].images[0].file_name, "a.png");

        let mut bad_version = raw_payload(vec![]);
        bad_version.schema_version = 2;
        assert!(validate(bad_version, &["example.com"]).is_err());

        let bad_name = validate(
            raw_payload(vec![("a/b", vec![("https://example.com/a.png", "a.png")])]),
            &["example.com"],
        )
        .unwrap_err();
        assert!(matches!(bad_name, CompositeError::ScriptFailed { .. }));

        let duplicate = validate(
            raw_payload(vec![
                ("玛微卡", vec![("https://example.com/a.png", "a.png")]),
                ("玛微卡", vec![("https://example.com/b.png", "b.png")]),
            ]),
            &["example.com"],
        )
        .unwrap_err();
        assert!(duplicate.to_string().contains("重复"));

        let bad_file_name = validate(
            raw_payload(vec![(
                "玛微卡",
                vec![("https://example.com/a.png", "../a.png")],
            )]),
            &["example.com"],
        )
        .unwrap_err();
        assert!(matches!(bad_file_name, CompositeError::ScriptFailed { .. }));

        let bad_host = validate(
            raw_payload(vec![(
                "玛微卡",
                vec![("https://evil.example/a.png", "a.png")],
            )]),
            &["example.com"],
        )
        .unwrap_err();
        assert!(matches!(bad_host, CompositeError::ScriptFailed { .. }));
    }

    #[test]
    fn accepts_empty_groups_and_images() {
        let payload = validate(raw_payload(vec![("空组", vec![])]), &["example.com"]).unwrap();
        assert!(payload.groups[0].images.is_empty());
        let payload = validate(raw_payload(vec![]), &["example.com"]).unwrap();
        assert!(payload.groups.is_empty());
    }
}
