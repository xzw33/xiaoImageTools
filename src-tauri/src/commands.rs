use base64::Engine;
use tauri::ipc::Channel;
use tauri::State;

use xiaotools_core::contract::{CompositeConfig, CompositeResult, ProgressEvent};
use xiaotools_core::error::CompositeError;

use crate::state::JobRegistry;

/// 多图合成（预览与导出共用）。所有 CPU/IO 密集工作都在阻塞线程池中执行。
#[tauri::command]
pub async fn composite_images(
    job_id: String,
    config: CompositeConfig,
    on_progress: Channel<ProgressEvent>,
    registry: State<'_, JobRegistry>,
) -> Result<CompositeResult, CompositeError> {
    let token = registry.register(&job_id);

    let result = tauri::async_runtime::spawn_blocking(move || {
        xiaotools_core::composite::execute(
            config,
            |event| {
                let _ = on_progress.send(event);
            },
            &token,
        )
    })
    .await
    .map_err(|e| CompositeError::io(format!("task join error: {e}")))?;

    registry.finish(&job_id);
    result
}

#[tauri::command]
pub async fn cancel_composite(
    job_id: String,
    registry: State<'_, JobRegistry>,
) -> Result<(), CompositeError> {
    registry.cancel(&job_id);
    Ok(())
}

/// 保存 Snapora 输出的 PNG 到 capture-tmp，并同步写入系统剪贴板，返回保存路径。
#[tauri::command]
pub async fn save_capture_image(png_base64: String) -> Result<String, CompositeError> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(png_base64.as_bytes())
        .map_err(|e| CompositeError::decode_failed(format!("capture png base64: {e}")))?;
    tauri::async_runtime::spawn_blocking(move || {
        tauri_plugin_snapora::output::copy_png_to_clipboard(&bytes)
            .map_err(|e| CompositeError::io(format!("copy capture to clipboard: {e}")))?;
        let dir = xiaotools_core::app_data_root().join("capture-tmp");
        std::fs::create_dir_all(&dir).map_err(|e| CompositeError::io(e.to_string()))?;
        let path = dir.join(format!("{}.png", uuid::Uuid::new_v4()));
        std::fs::write(&path, &bytes).map_err(|e| CompositeError::io(e.to_string()))?;
        Ok(path.to_string_lossy().into_owned())
    })
    .await
    .map_err(|e| CompositeError::io(format!("task join error: {e}")))?
}

/// 读取角色库（roster.json），不存在时返回默认前后缀与空列表。
#[tauri::command]
pub async fn load_roster() -> Result<xiaotools_core::contract::RosterBook, CompositeError> {
    tauri::async_runtime::spawn_blocking(xiaotools_core::roster::load_book)
        .await
        .map_err(|e| CompositeError::io(format!("task join error: {e}")))?
}

/// 写入角色库（原子替换 roster.json）。
#[tauri::command]
pub async fn save_roster(
    book: xiaotools_core::contract::RosterBook,
) -> Result<(), CompositeError> {
    tauri::async_runtime::spawn_blocking(move || xiaotools_core::roster::save_book(&book))
        .await
        .map_err(|e| CompositeError::io(format!("task join error: {e}")))?
}

/// 导入角色照片：裁剪为 320×320 JPEG 存到 roster-photos，返回新路径。
#[tauri::command]
pub async fn import_roster_photo(source_path: String) -> Result<String, CompositeError> {
    tauri::async_runtime::spawn_blocking(move || {
        xiaotools_core::roster::import_photo(std::path::Path::new(&source_path))
    })
    .await
    .map_err(|e| CompositeError::io(format!("task join error: {e}")))?
    .map(|p| p.to_string_lossy().into_owned())
}

#[tauri::command]
pub async fn remove_roster_photo(path: String) -> Result<(), CompositeError> {
    tauri::async_runtime::spawn_blocking(move || {
        xiaotools_core::roster::remove_photo(std::path::Path::new(&path))
    })
    .await
    .map_err(|e| CompositeError::io(format!("task join error: {e}")))?
}

/// 生成英文结果与透明底拼图（布局与画布尺寸由输入配置决定）。
#[tauri::command]
pub async fn generate_roster(
    input: xiaotools_core::contract::RosterGenerateInput,
) -> Result<xiaotools_core::contract::RosterGenerateResult, CompositeError> {
    tauri::async_runtime::spawn_blocking(move || xiaotools_core::roster::generate(&input))
        .await
        .map_err(|e| CompositeError::io(format!("task join error: {e}")))?
}

/// 同步原生窗口外观：深浅主题；深色使用与页面一致的标题栏配色，浅色保持系统默认外观。
#[tauri::command]
pub fn sync_window_chrome(window: tauri::WebviewWindow, theme: String) -> Result<(), CompositeError> {
    let dark = theme != "light";
    let tauri_theme = if dark {
        tauri::Theme::Dark
    } else {
        tauri::Theme::Light
    };
    window
        .set_theme(Some(tauri_theme))
        .map_err(|e| CompositeError::io(format!("set window theme: {e}")))?;

    #[cfg(windows)]
    {
        use windows::Win32::Graphics::Dwm::{
            DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_COLOR_DEFAULT,
            DWMWA_TEXT_COLOR, DWMWINDOWATTRIBUTE,
        };

        // COLORREF = 0x00BBGGRR，深色与前端 --bg-app / --text 设计令牌保持一致；
        // 浅色主题不覆盖标题栏背景色，恢复系统默认外观
        let (caption, text) = if dark {
            (0x0015_0E0C_u32, 0x00F5_ECE9_u32) // #0c0e15 / #e9ecf5
        } else {
            (DWMWA_COLOR_DEFAULT, DWMWA_COLOR_DEFAULT)
        };

        let hwnd = window
            .hwnd()
            .map_err(|e| CompositeError::io(format!("get window handle: {e}")))?;
        let set_attr = |attr: DWMWINDOWATTRIBUTE, value: u32| -> Result<(), CompositeError> {
            unsafe {
                DwmSetWindowAttribute(
                    hwnd,
                    attr,
                    &value as *const u32 as *const core::ffi::c_void,
                    std::mem::size_of::<u32>() as u32,
                )
                .map_err(|e| CompositeError::io(format!("set dwm attribute: {e}")))
            }
        };
        set_attr(DWMWA_CAPTION_COLOR, caption)?;
        set_attr(DWMWA_TEXT_COLOR, text)?;
        set_attr(DWMWA_BORDER_COLOR, caption)?;
    }

    #[cfg(not(windows))]
    let _ = dark;

    Ok(())
}
