use serde::Serialize;
use thiserror::Error;

/// 所有变体都序列化为 `{ "kind": "...", "message": "..." }`，与前端 CompositeError 对应。
#[derive(Debug, Clone, Error, Serialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum CompositeError {
    #[error("input not found: {message}")]
    InputNotFound { message: String },
    #[error("unsupported format: {message}")]
    UnsupportedFormat { message: String },
    #[error("decode failed: {message}")]
    DecodeFailed { message: String },
    #[error("encode failed: {message}")]
    EncodeFailed { message: String },
    #[error("layout invalid: {message}")]
    LayoutInvalid { message: String },
    #[error("invalid input: {message}")]
    InvalidInput { message: String },
    #[error("io error: {message}")]
    Io { message: String },
    #[error("cancelled")]
    Cancelled,
    #[error("network: {message}")]
    Network { message: String },
    #[error("script failed: {message}")]
    ScriptFailed { message: String },
    #[error("host not allowed: {message}")]
    HostNotAllowed { message: String },
}

impl CompositeError {
    pub fn input_not_found(message: impl Into<String>) -> Self {
        Self::InputNotFound { message: message.into() }
    }
    pub fn unsupported_format(message: impl Into<String>) -> Self {
        Self::UnsupportedFormat { message: message.into() }
    }
    pub fn decode_failed(message: impl Into<String>) -> Self {
        Self::DecodeFailed { message: message.into() }
    }
    pub fn encode_failed(message: impl Into<String>) -> Self {
        Self::EncodeFailed { message: message.into() }
    }
    pub fn layout_invalid(message: impl Into<String>) -> Self {
        Self::LayoutInvalid { message: message.into() }
    }
    pub fn invalid_input(message: impl Into<String>) -> Self {
        Self::InvalidInput { message: message.into() }
    }
    pub fn io(message: impl Into<String>) -> Self {
        Self::Io { message: message.into() }
    }
    pub fn network(message: impl Into<String>) -> Self {
        Self::Network { message: message.into() }
    }
    pub fn script_failed(message: impl Into<String>) -> Self {
        Self::ScriptFailed { message: message.into() }
    }
    pub fn host_not_allowed(message: impl Into<String>) -> Self {
        Self::HostNotAllowed { message: message.into() }
    }
}
