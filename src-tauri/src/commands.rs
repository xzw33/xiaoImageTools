use std::path::PathBuf;
use std::time::Instant;

use tauri::ipc::Channel;
use tauri::{Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;

use xiaotools_core::contract::{
    CaptureOverlayContext, CompositeConfig, CompositeResult, DownloadEvent, DownloadOperation,
    DownloadSummary, DownloadTargetCheck, PreparedDownloadPayload, ProgressEvent, ScriptLibrary,
    SourceFolderEntry,
};
use xiaotools_core::error::CompositeError;

use crate::state::{CaptureOverlayState, CloseBehaviorState, DownloadState, JobRegistry};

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

/// 捕获主显示器并写入 PNG 临时文件，返回文件路径。
#[tauri::command]
pub async fn capture_screen(
    _on_progress: Channel<ProgressEvent>,
) -> Result<String, CompositeError> {
    tauri::async_runtime::spawn_blocking(xiaotools_core::capture::capture_primary)
        .await
        .map_err(|e| CompositeError::io(format!("task join error: {e}")))?
}

/// 创建隐藏的框选窗口（预热与兜底共用）。WebView2 控件创建必须在主线程执行。
fn build_overlay_window(app: &tauri::AppHandle) -> Result<tauri::WebviewWindow, CompositeError> {
    tauri::WebviewWindowBuilder::new(
        app,
        "capture-overlay",
        tauri::WebviewUrl::App(PathBuf::from("index.html?captureOverlay=1")),
    )
    .title("框选截图")
    .decorations(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .resizable(false)
    .shadow(false)
    .background_color(tauri::window::Color(12, 14, 21, 255))
    .visible(false)
    .build()
    .map_err(|e| CompositeError::io(format!("create capture overlay: {e}")))
}

/// 把窗口移动到目标显示器并铺满；预热时尚无 context，故单独拆出。
fn position_overlay_window(
    window: &tauri::WebviewWindow,
    context: &CaptureOverlayContext,
) -> Result<(), CompositeError> {
    window
        .set_position(tauri::PhysicalPosition::new(
            context.monitor_x,
            context.monitor_y,
        ))
        .map_err(|e| CompositeError::io(format!("position capture overlay: {e}")))?;
    window
        .set_size(tauri::PhysicalSize::new(
            context.monitor_width,
            context.monitor_height,
        ))
        .map_err(|e| CompositeError::io(format!("size capture overlay: {e}")))
}

/// 应用启动后预热：幂等创建隐藏框选窗口并加载页面，把 WebView2 冷启动移出快捷键路径。
#[tauri::command]
pub fn prewarm_capture_overlay(app: tauri::AppHandle) -> Result<(), CompositeError> {
    if app.get_webview_window("capture-overlay").is_some() {
        return Ok(());
    }
    let started = Instant::now();
    build_overlay_window(&app)?;
    eprintln!(
        "[capture] prewarm overlay created in {}ms",
        started.elapsed().as_millis()
    );
    Ok(())
}

/// 截取目标显示器并激活已预热的框选窗口；框选完成后由 crop_capture_selection 输出裁剪结果。
#[tauri::command]
pub async fn start_capture_selection(
    app: tauri::AppHandle,
    overlay: State<'_, CaptureOverlayState>,
) -> Result<(), CompositeError> {
    let started = Instant::now();

    // 兜底：预热尚未完成时临时创建窗口（正常路径下窗口已常驻）
    if app.get_webview_window("capture-overlay").is_none() {
        build_overlay_window(&app)?;
    }

    let context =
        tauri::async_runtime::spawn_blocking(xiaotools_core::capture::capture_overlay_context)
            .await
            .map_err(|e| CompositeError::io(format!("task join error: {e}")))??;
    let capture_ms = started.elapsed().as_millis();
    overlay.set(context.clone())?;

    let window = app
        .get_webview_window("capture-overlay")
        .ok_or_else(|| CompositeError::io("capture overlay window missing"))?;
    position_overlay_window(&window, &context)?;

    app.emit_to("capture-overlay", "capture-overlay:activate", ())
        .map_err(|e| CompositeError::io(format!("emit capture activate: {e}")))?;
    eprintln!(
        "[capture] frame ready {}ms, activate sent {}ms",
        capture_ms,
        started.elapsed().as_millis()
    );
    Ok(())
}

/// 覆盖层页面完成截图渲染后显示窗口并聚焦，避免先显示空白窗口造成闪动。
#[tauri::command]
pub fn show_capture_overlay(app: tauri::AppHandle) -> Result<(), CompositeError> {
    let window = app
        .get_webview_window("capture-overlay")
        .ok_or_else(|| CompositeError::invalid_input("no active capture overlay"))?;
    window
        .show()
        .map_err(|e| CompositeError::io(format!("show capture overlay: {e}")))?;
    window
        .set_focus()
        .map_err(|e| CompositeError::io(format!("focus capture overlay: {e}")))?;
    Ok(())
}

/// 读取当前框选窗口对应的截图、目标显示器与窗口列表。
#[tauri::command]
pub fn get_capture_overlay_context(
    overlay: State<'_, CaptureOverlayState>,
) -> Result<CaptureOverlayContext, CompositeError> {
    overlay.get()
}

/// 按框选矩形（整屏截图像素坐标）裁剪并保存 PNG，同时通知主窗口记录截图。
#[tauri::command]
pub async fn crop_capture_selection(
    app: tauri::AppHandle,
    overlay: State<'_, CaptureOverlayState>,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
) -> Result<String, CompositeError> {
    let source = PathBuf::from(overlay.get()?.source_path);
    let out = tauri::async_runtime::spawn_blocking(move || {
        xiaotools_core::capture::crop_capture(&source, x, y, width, height)
    })
    .await
    .map_err(|e| CompositeError::io(format!("task join error: {e}")))??;
    overlay.clear()?;
    app.emit("capture-region-complete", out.clone())
        .map_err(|e| CompositeError::io(format!("emit capture region: {e}")))?;
    Ok(out)
}

#[tauri::command]
pub fn close_capture_overlay(
    app: tauri::AppHandle,
    overlay: State<'_, CaptureOverlayState>,
) -> Result<(), CompositeError> {
    overlay.clear()?;
    let window = app
        .get_webview_window("capture-overlay")
        .ok_or_else(|| CompositeError::invalid_input("no active capture overlay"))?;
    // 隐藏复用而非销毁，保留已预热的 WebView2 控件与页面状态
    window
        .hide()
        .map_err(|e| CompositeError::io(format!("hide capture overlay: {e}")))?;
    if let Some(main) = app.get_webview_window("main") {
        if main.is_visible().unwrap_or(false) {
            let _ = main.set_focus();
        }
    }
    Ok(())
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

/// 把前端保存的来源覆盖目录解析为实际生效目录；默认目录在此确保存在。
#[tauri::command]
pub async fn resolve_roster_source_dir(
    configured_dir: Option<String>,
) -> Result<String, CompositeError> {
    tauri::async_runtime::spawn_blocking(move || {
        xiaotools_core::roster_source::resolve_source_dir(
            configured_dir.as_deref().map(std::path::Path::new),
        )
        .map(|path| path.to_string_lossy().into_owned())
    })
    .await
    .map_err(|e| CompositeError::io(format!("task join error: {e}")))?
}

/// 递归列出角色图片来源并返回缓存缩略图。
#[tauri::command]
pub async fn list_roster_source_images(
    configured_dir: Option<String>,
) -> Result<xiaotools_core::contract::RosterSourceListing, CompositeError> {
    tauri::async_runtime::spawn_blocking(move || {
        xiaotools_core::roster_source::list_source_images(
            configured_dir.as_deref().map(std::path::Path::new),
        )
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

#[tauri::command]
pub async fn load_script_library() -> Result<ScriptLibrary, CompositeError> {
    tauri::async_runtime::spawn_blocking(xiaotools_core::scripts::load_library)
        .await
        .map_err(|e| CompositeError::io(format!("task join error: {e}")))?
}

#[tauri::command]
pub async fn upload_script(
    name: String,
    source_url: String,
    allowed_hosts: Vec<String>,
    source_path: String,
    state: State<'_, DownloadState>,
) -> Result<ScriptLibrary, CompositeError> {
    state.ensure_idle()?;
    let library = tauri::async_runtime::spawn_blocking(move || {
        xiaotools_core::scripts::upload_script(
            &name,
            &source_url,
            &allowed_hosts,
            std::path::Path::new(&source_path),
        )
    })
    .await
    .map_err(|e| CompositeError::io(format!("task join error: {e}")))??;
    state.clear_payloads()?;
    Ok(library)
}

#[tauri::command]
pub async fn replace_script(
    script_id: String,
    source_path: String,
    state: State<'_, DownloadState>,
) -> Result<ScriptLibrary, CompositeError> {
    state.ensure_idle()?;
    let library = tauri::async_runtime::spawn_blocking(move || {
        xiaotools_core::scripts::replace_script_source(
            &script_id,
            std::path::Path::new(&source_path),
        )
    })
    .await
    .map_err(|e| CompositeError::io(format!("task join error: {e}")))??;
    state.clear_payloads()?;
    Ok(library)
}

#[tauri::command]
pub async fn update_script_metadata(
    script_id: String,
    name: String,
    source_url: String,
    allowed_hosts: Vec<String>,
    state: State<'_, DownloadState>,
) -> Result<ScriptLibrary, CompositeError> {
    state.ensure_idle()?;
    let library = tauri::async_runtime::spawn_blocking(move || {
        xiaotools_core::scripts::update_script_metadata(
            &script_id,
            &name,
            &source_url,
            &allowed_hosts,
        )
    })
    .await
    .map_err(|e| CompositeError::io(format!("task join error: {e}")))??;
    state.clear_payloads()?;
    Ok(library)
}

#[tauri::command]
pub async fn remove_script(
    script_id: String,
    state: State<'_, DownloadState>,
) -> Result<ScriptLibrary, CompositeError> {
    state.ensure_idle()?;
    let library = tauri::async_runtime::spawn_blocking(move || {
        xiaotools_core::scripts::remove_script(&script_id)
    })
    .await
    .map_err(|e| CompositeError::io(format!("task join error: {e}")))??;
    state.clear_payloads()?;
    Ok(library)
}

#[tauri::command]
pub async fn run_script(
    script_id: String,
    job_id: String,
    on_progress: Channel<DownloadEvent>,
    state: State<'_, DownloadState>,
) -> Result<PreparedDownloadPayload, CompositeError> {
    let token = state.begin(&job_id)?;
    let _ = on_progress.send(DownloadEvent::Started {
        operation: DownloadOperation::Parse,
        total_files: 0,
    });
    let joined = tauri::async_runtime::spawn_blocking(move || {
        xiaotools_core::scripts::run_script(&script_id, &token)
    })
    .await;
    state.finish(&job_id);
    let prepared = joined.map_err(|e| CompositeError::io(format!("task join error: {e}")))??;
    let file_count = prepared
        .payload
        .groups
        .iter()
        .map(|group| group.images.len() as u32)
        .sum();
    let payload = state.insert_payload(prepared)?;
    let _ = on_progress.send(DownloadEvent::Done {
        succeeded: file_count,
        skipped: 0,
        failed: 0,
        elapsed_ms: 0,
        cancelled: false,
    });
    Ok(payload)
}

#[tauri::command]
pub async fn check_download_target(
    payload_id: String,
    configured_dir: Option<String>,
    destination_segments: Vec<String>,
    group_names: Vec<String>,
    state: State<'_, DownloadState>,
) -> Result<DownloadTargetCheck, CompositeError> {
    state.ensure_idle()?;
    let stored = state.get_payload(&payload_id)?;
    tauri::async_runtime::spawn_blocking(move || {
        xiaotools_core::downloads::check_download_target(
            configured_dir.as_deref().map(std::path::Path::new),
            &stored.payload,
            &destination_segments,
            &group_names,
        )
    })
    .await
    .map_err(|e| CompositeError::io(format!("task join error: {e}")))?
}

#[tauri::command]
pub async fn start_download(
    payload_id: String,
    job_id: String,
    configured_dir: Option<String>,
    destination_segments: Vec<String>,
    group_names: Vec<String>,
    overwrite: bool,
    on_progress: Channel<DownloadEvent>,
    state: State<'_, DownloadState>,
) -> Result<DownloadSummary, CompositeError> {
    let stored = state.get_payload(&payload_id)?;
    let token = state.begin(&job_id)?;
    let joined = tauri::async_runtime::spawn_blocking(move || {
        let mut emit = |event: DownloadEvent| {
            let _ = on_progress.send(event);
        };
        xiaotools_core::downloads::download_payload(
            configured_dir.as_deref().map(std::path::Path::new),
            &stored.payload,
            &stored.allowed_hosts,
            &destination_segments,
            &group_names,
            overwrite,
            &token,
            &mut emit,
        )
    })
    .await;
    state.finish(&job_id);
    joined.map_err(|e| CompositeError::io(format!("task join error: {e}")))?
}

#[tauri::command]
pub fn cancel_download(job_id: String, state: State<'_, DownloadState>) -> Result<(), CompositeError> {
    state.cancel(&job_id)
}

#[tauri::command]
pub async fn list_source_folders(
    configured_dir: Option<String>,
    parent_segments: Vec<String>,
) -> Result<Vec<SourceFolderEntry>, CompositeError> {
    tauri::async_runtime::spawn_blocking(move || {
        xiaotools_core::downloads::list_source_folders(
            configured_dir.as_deref().map(std::path::Path::new),
            &parent_segments,
        )
    })
    .await
    .map_err(|e| CompositeError::io(format!("task join error: {e}")))?
}

#[tauri::command]
pub async fn create_source_folder(
    configured_dir: Option<String>,
    parent_segments: Vec<String>,
    name: String,
) -> Result<SourceFolderEntry, CompositeError> {
    tauri::async_runtime::spawn_blocking(move || {
        xiaotools_core::downloads::create_source_folder(
            configured_dir.as_deref().map(std::path::Path::new),
            &parent_segments,
            &name,
        )
    })
    .await
    .map_err(|e| CompositeError::io(format!("task join error: {e}")))?
}

#[tauri::command]
pub async fn open_source_folder(
    configured_dir: Option<String>,
    app: tauri::AppHandle,
) -> Result<(), CompositeError> {
    let root = tauri::async_runtime::spawn_blocking(move || {
        xiaotools_core::roster_source::resolve_source_dir(
            configured_dir.as_deref().map(std::path::Path::new),
        )
    })
    .await
    .map_err(|e| CompositeError::io(format!("task join error: {e}")))??;
    app.opener()
        .open_path(root.to_string_lossy().into_owned(), None::<&str>)
        .map_err(|e| CompositeError::io(format!("打开来源文件夹失败：{e}")))
}

#[tauri::command]
pub async fn open_download_scripts_dir(app: tauri::AppHandle) -> Result<(), CompositeError> {
    let dir = tauri::async_runtime::spawn_blocking(xiaotools_core::scripts::scripts_dir)
        .await
        .map_err(|e| CompositeError::io(format!("task join error: {e}")))??;
    app.opener()
        .open_path(dir.to_string_lossy().into_owned(), None::<&str>)
        .map_err(|e| CompositeError::io(format!("打开脚本目录失败：{e}")))
}
/// 同步关闭主窗口的行为偏好：true 隐藏至托盘，false 直接退出。
#[tauri::command]
pub fn set_close_behavior(
    close_to_tray: bool,
    state: State<'_, CloseBehaviorState>,
) -> Result<(), CompositeError> {
    state.set(close_to_tray);
    Ok(())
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

    // 窗口与 WebView 底色跟随主题的 --bg-app，避免主题切换或加载间隙露出异色底
    let background = if dark {
        tauri::window::Color(12, 14, 21, 255) // #0c0e15
    } else {
        tauri::window::Color(238, 240, 246, 255) // #eef0f6
    };
    window
        .set_background_color(Some(background))
        .map_err(|e| CompositeError::io(format!("set window background: {e}")))?;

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
