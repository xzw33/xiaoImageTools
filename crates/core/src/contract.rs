use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompositeConfig {
    pub inputs: Vec<PathBuf>,
    pub layout: LayoutConfig,
    pub background: Background,
    pub watermark: Option<WatermarkConfig>,
    pub output: OutputConfig,
    /// true 时仅生成低分辨率代理图供预览
    #[serde(default)]
    pub preview_only: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutConfig {
    pub columns: u32,
    pub gap: u32,
    pub padding: u32,
    pub fit: FitMode,
    pub cell_size: Option<CellSize>,
    pub target_width: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CellSize {
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FitMode {
    Contain,
    Cover,
    Stretch,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Background {
    Color { rgba: [u8; 4] },
    Image {
        path: PathBuf,
        opacity: f32,
        fit: FitMode,
    },
    Transparent,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatermarkConfig {
    pub path: PathBuf,
    pub anchor: Anchor,
    pub offset: Offset,
    /// 水印宽度 / 输出宽度
    pub scale: f32,
    /// 0.0–1.0
    pub opacity: f32,
    pub tiling: Option<Tiling>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Anchor {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Center,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Offset {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tiling {
    pub spacing_x: u32,
    pub spacing_y: u32,
    pub angle: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutputConfig {
    pub format: OutputFormat,
    pub quality: Option<u8>,
    pub path: Option<PathBuf>,
    /// 使用默认输出目录时的文件名（不含扩展名）；为空时使用随机名。
    #[serde(default)]
    pub file_stem: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OutputFormat {
    Png,
    Jpeg,
    #[serde(rename = "webp")]
    WebP,
}

// ─────────────── 角色拼图 ───────────────

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Role {
    pub id: String,
    pub chinese: String,
    pub english: String,
    pub photo: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RosterBook {
    pub prefix: String,
    pub suffix: String,
    pub roles: Vec<Role>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CollageLayoutMode {
    Vertical,
    Horizontal,
    Wrap,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CollageLayoutConfig {
    pub mode: CollageLayoutMode,
    /// Wrap 模式下每行的列数（动态设置）
    pub columns: u32,
    pub width: u32,
    pub height: u32,
    pub gap: u32,
    pub padding: u32,
    pub fit: FitMode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RosterGenerateInput {
    pub text: String,
    pub prefix: String,
    pub suffix: String,
    pub roles: Vec<Role>,
    pub layout: CollageLayoutConfig,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RosterGenerateResult {
    pub english: String,
    pub image_path: String,
    pub width: u32,
    pub height: u32,
    pub elapsed_ms: u64,
    pub matched: u32,
    pub total: u32,
    pub unknown_names: Vec<String>,
}

// ─────────────── 角色照片来源 ───────────────

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RosterSourceListing {
    pub dir: String,
    pub images: Vec<RosterSourceImage>,
    pub skipped: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RosterSourceImage {
    pub path: String,
    pub file_name: String,
    /// 相对于来源根目录的文件夹名称；根目录直接图片为空数组。
    pub folder_segments: Vec<String>,
    pub thumbnail_path: String,
}

// ─────────────── 脚本管理与图片下载 ───────────────

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScriptInfo {
    pub id: String,
    pub name: String,
    pub file_name: String,
    pub source_url: String,
    pub allowed_hosts: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScriptLibrary {
    #[serde(default)]
    pub scripts: Vec<ScriptInfo>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageDownloadImage {
    pub url: String,
    pub file_name: String,
    #[serde(default)]
    pub headers: Option<BTreeMap<String, String>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageDownloadGroup {
    pub name: String,
    pub images: Vec<ImageDownloadImage>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageDownloadPayload {
    pub schema_version: u32,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
    pub groups: Vec<ImageDownloadGroup>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreparedDownloadPayload {
    pub id: String,
    pub payload: ImageDownloadPayload,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadTargetCheck {
    pub missing_folders: Vec<String>,
    pub conflicts: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadSummary {
    pub succeeded: u32,
    pub skipped: u32,
    pub failed: u32,
    pub elapsed_ms: u64,
    pub cancelled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceFolderEntry {
    pub name: String,
    pub segments: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DownloadOperation {
    Parse,
    Download,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DownloadFileOutcome {
    Succeeded,
    Skipped,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum DownloadEvent {
    Started {
        operation: DownloadOperation,
        total_files: u32,
    },
    Progress {
        message: String,
    },
    File {
        group_name: String,
        file_name: String,
        outcome: DownloadFileOutcome,
        message: Option<String>,
    },
    Done {
        succeeded: u32,
        skipped: u32,
        failed: u32,
        elapsed_ms: u64,
        cancelled: bool,
    },
}

// ─────────────── 框选截图 ───────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureOverlayContext {
    pub source_path: String,
    pub image_width: u32,
    pub image_height: u32,
    /// 目标显示器在桌面坐标系中的物理像素位置
    pub monitor_x: i32,
    pub monitor_y: i32,
    pub monitor_width: u32,
    pub monitor_height: u32,
    /// 以下矩形均相对于截图左上角的像素坐标
    pub initial_rect: ScreenRect,
    /// 鼠标所在显示器内可见应用窗口，按 Z 序从前到后
    pub windows: Vec<ScreenRect>,
}

// ─────────────── 进度 ───────────────

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ProgressEvent {
    Started {
        total_items: u32,
        output_width: u32,
        output_height: u32,
    },
    Phase {
        phase: Phase,
        current: u32,
        total: u32,
    },
    Done {
        output_path: String,
        width: u32,
        height: u32,
        elapsed_ms: u64,
    },
    Failed {
        message: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    Decoding,
    Compositing,
    Watermarking,
    Encoding,
}

// ─────────────── 结果 ───────────────

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompositeResult {
    pub output_path: String,
    pub width: u32,
    pub height: u32,
    pub elapsed_ms: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_events_serialize_to_camel_case() {
        let started = serde_json::to_value(ProgressEvent::Started {
            total_items: 3,
            output_width: 1200,
            output_height: 800,
        })
        .unwrap();
        assert_eq!(
            started,
            serde_json::json!({
                "type": "started",
                "totalItems": 3,
                "outputWidth": 1200,
                "outputHeight": 800
            })
        );

        let phase = serde_json::to_value(ProgressEvent::Phase {
            phase: Phase::Watermarking,
            current: 1,
            total: 2,
        })
        .unwrap();
        assert_eq!(
            phase,
            serde_json::json!({ "type": "phase", "phase": "watermarking", "current": 1, "total": 2 })
        );

        let done = serde_json::to_value(ProgressEvent::Done {
            output_path: "a.png".into(),
            width: 10,
            height: 20,
            elapsed_ms: 42,
        })
        .unwrap();
        assert_eq!(
            done,
            serde_json::json!({
                "type": "done",
                "outputPath": "a.png",
                "width": 10,
                "height": 20,
                "elapsedMs": 42
            })
        );

        let failed = serde_json::to_value(ProgressEvent::Failed { message: "boom".into() }).unwrap();
        assert_eq!(failed, serde_json::json!({ "type": "failed", "message": "boom" }));
    }

    #[test]
    fn config_deserializes_from_frontend_camel_case() {
        let json = serde_json::json!({
            "inputs": ["C:/img/a.png"],
            "layout": { "columns": 2, "gap": 8, "padding": 16, "fit": "contain" },
            "background": { "type": "color", "rgba": [255, 255, 255, 255] },
            "watermark": {
                "path": "C:/img/wm.png",
                "anchor": "bottomRight",
                "offset": { "x": 10, "y": 20 },
                "scale": 0.2,
                "opacity": 0.8,
                "tiling": { "spacingX": 24, "spacingY": 24, "angle": -15 }
            },
            "output": { "format": "webp", "quality": 90, "fileStem": "角色总览" },
            "previewOnly": true
        });
        let config: CompositeConfig = serde_json::from_value(json).unwrap();
        assert!(config.preview_only);
        assert_eq!(config.layout.columns, 2);
        assert_eq!(config.output.format, OutputFormat::WebP);
        assert_eq!(config.output.file_stem.as_deref(), Some("角色总览"));
        let wm = config.watermark.unwrap();
        assert_eq!(wm.anchor, Anchor::BottomRight);
        assert_eq!(wm.offset, Offset { x: 10, y: 20 });
        assert_eq!(wm.tiling.unwrap().spacing_x, 24);
        assert!(config.output.path.is_none());

        let jpeg: CompositeConfig = serde_json::from_value(serde_json::json!({
            "inputs": [],
            "layout": { "columns": 1, "gap": 0, "padding": 0, "fit": "stretch" },
            "background": { "type": "image", "path": "bg.png", "opacity": 0.5, "fit": "cover" },
            "output": { "format": "jpeg" }
        }))
        .unwrap();
        assert_eq!(jpeg.output.format, OutputFormat::Jpeg);
        assert!(jpeg.output.file_stem.is_none());
        assert!(matches!(jpeg.background, Background::Image { .. }));
    }

    #[test]
    fn errors_serialize_with_kind_and_message() {
        let err = crate::error::CompositeError::input_not_found("C:/missing.png");
        assert_eq!(
            serde_json::to_value(&err).unwrap(),
            serde_json::json!({ "kind": "inputNotFound", "message": "C:/missing.png" })
        );
        let cancelled = crate::error::CompositeError::Cancelled;
        assert_eq!(
            serde_json::to_value(&cancelled).unwrap(),
            serde_json::json!({ "kind": "cancelled" })
        );
    }
}
