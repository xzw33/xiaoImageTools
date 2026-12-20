/// 与 tauri.conf.json 的 identifier 保持一致
pub const APP_IDENTIFIER: &str = "com.xiaotools.app";

/// 与 Tauri 的 `$APPDATA`（app_data_dir）对齐：Windows 为 %APPDATA%/<identifier>
pub fn app_data_root() -> std::path::PathBuf {
    if let Some(appdata) = std::env::var_os("APPDATA") {
        std::path::PathBuf::from(appdata).join(APP_IDENTIFIER)
    } else {
        std::env::temp_dir().join("xiaotools")
    }
}

pub mod capture;
pub mod composite;
pub mod contract;
pub mod downloads;
pub mod encode;
pub mod error;
pub mod layout;
pub mod roster;
pub mod roster_source;
pub mod scripts;
pub mod watermark;
