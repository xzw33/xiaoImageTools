use std::fmt;
use std::path::PathBuf;

use serde::Serialize;

use crate::screenshot::selection::RectPx;

/// 目标显示器内可见应用窗口（rect 为截图局部坐标，id 用于单独捕获窗口内容）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenWindow {
    pub rect: RectPx,
    pub id: u32,
}

/// 截图模块配置（输出目录与快捷键由宿主传入，模块自身不写死业务路径）。
#[derive(Debug, Clone)]
pub struct ShotConfig {
    pub shortcut: String,
    pub output_dir: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShotState {
    Idle,
    Warming,
    Ready,
    Capturing,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ShotError {
    Busy { message: String },
    Capture { message: String },
    Overlay { message: String },
    Output { message: String },
    Io { message: String },
}

impl ShotError {
    pub fn busy(message: impl Into<String>) -> Self {
        Self::Busy { message: message.into() }
    }
    pub fn capture(message: impl Into<String>) -> Self {
        Self::Capture { message: message.into() }
    }
    pub fn overlay(message: impl Into<String>) -> Self {
        Self::Overlay { message: message.into() }
    }
    pub fn output(message: impl Into<String>) -> Self {
        Self::Output { message: message.into() }
    }
    pub fn io(message: impl Into<String>) -> Self {
        Self::Io { message: message.into() }
    }
}

impl fmt::Display for ShotError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (kind, message) = match self {
            Self::Busy { message } => ("busy", message),
            Self::Capture { message } => ("capture", message),
            Self::Overlay { message } => ("overlay", message),
            Self::Output { message } => ("output", message),
            Self::Io { message } => ("io", message),
        };
        write!(f, "{kind}: {message}")
    }
}

impl std::error::Error for ShotError {}
