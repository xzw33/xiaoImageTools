use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager};

use crate::screenshot::capture;
use crate::screenshot::output;
use crate::screenshot::overlay;
use crate::screenshot::selection::RectPx;
use crate::screenshot::types::{ShotConfig, ShotError, ShotState};

struct ServiceInner {
    config: ShotConfig,
    state: Mutex<ShotState>,
    shortcut_active: AtomicBool,
}

#[derive(Clone)]
pub struct ScreenshotService {
    inner: Arc<ServiceInner>,
}

impl ScreenshotService {
    pub fn new(config: ShotConfig) -> Self {
        Self {
            inner: Arc::new(ServiceInner {
                config,
                state: Mutex::new(ShotState::Idle),
                shortcut_active: AtomicBool::new(false),
            }),
        }
    }

    pub fn config(&self) -> &ShotConfig {
        &self.inner.config
    }

    pub fn set_shortcut_active(&self, active: bool) {
        self.inner.shortcut_active.store(active, Ordering::SeqCst);
    }

    pub fn shortcut_active(&self) -> bool {
        self.inner.shortcut_active.load(Ordering::SeqCst)
    }

    fn state(&self) -> Result<ShotState, ShotError> {
        self.inner
            .state
            .lock()
            .map(|state| *state)
            .map_err(|e| ShotError::io(format!("screenshot state lock: {e}")))
    }

    fn set_state(&self, next: ShotState) {
        if let Ok(mut state) = self.inner.state.lock() {
            *state = next;
        }
    }

    /// 初始化截图服务：标记 Ready，并可返回全局快捷键是否已注册。
    pub fn prewarm(&self) -> Result<(), ShotError> {
        let mut state = self
            .inner
            .state
            .lock()
            .map_err(|e| ShotError::io(format!("screenshot state lock: {e}")))?;
        if *state == ShotState::Idle || *state == ShotState::Warming {
            *state = ShotState::Ready;
        }
        Ok(())
    }

    /// 发起一次选区截图：冻结鼠标所在显示器画面并打开原生选区窗口。
    pub fn request_capture(&self, app: AppHandle) -> Result<(), ShotError> {
        {
            let mut state = self
                .inner
                .state
                .lock()
                .map_err(|e| ShotError::io(format!("screenshot state lock: {e}")))?;
            if *state != ShotState::Ready {
                return Err(ShotError::busy("screenshot is not ready"));
            }
            *state = ShotState::Capturing;
        }

        let service = self.clone();
        std::thread::Builder::new()
            .name("screenshot-capture".into())
            .spawn(move || service.run_capture(app))
            .map_err(|e| {
                self.set_state(ShotState::Ready);
                ShotError::io(format!("spawn screenshot thread: {e}"))
            })?;
        Ok(())
    }

    pub fn cancel(&self) -> Result<(), ShotError> {
        if self.state()? != ShotState::Capturing {
            return Err(ShotError::busy("no active screenshot"));
        }
        overlay::cancel_active()
    }

    fn run_capture(&self, app: AppHandle) {
        let outcome = self.capture_and_select(&app);
        match outcome {
            Ok(Some(path)) => {
                let _ = app.emit("capture-region-complete", path);
            }
            Ok(None) => {}
            Err(error) => {
                let _ = app.emit("capture-region-failed", error.to_string());
            }
        }
        self.set_state(ShotState::Ready);
    }

    fn capture_and_select(&self, app: &AppHandle) -> Result<Option<String>, ShotError> {
        let main_window = app.get_webview_window("main");
        let was_visible = main_window
            .as_ref()
            .and_then(|window| window.is_visible().ok())
            .unwrap_or(false);
        let was_focused = main_window
            .as_ref()
            .and_then(|window| window.is_focused().ok())
            .unwrap_or(false);

        if was_visible {
            if let Some(window) = &main_window {
                let _ = window.hide();
            }
            // 等待一帧以上，确保自身窗口不会进入冻结画面
            std::thread::sleep(Duration::from_millis(60));
        }

        let result = (|| -> Result<Option<String>, ShotError> {
            let frame = capture::capture_monitor_under_cursor()?;
            let selection = overlay::select_region(&frame.monitor, &frame.image, &frame.windows)?;
            match selection {
                Some(rect) => {
                    // 选区正好等于某个应用窗口时，单独捕获该窗口内容，
                    // 避免把遮挡在它前面的其他窗口一起截进去。
                    let matched = frame.windows.iter().find(|window| window.rect == rect).copied();
                    let window_image = matched.and_then(|window| capture::capture_window_by_id(window.id));
                    let (source, crop_rect) = match window_image {
                        Some(image) => {
                            let full = RectPx {
                                x: 0,
                                y: 0,
                                width: image.width() as u32,
                                height: image.height() as u32,
                            };
                            (image, full)
                        }
                        None => (frame.image, rect),
                    };
                    let path = output::save_and_copy(
                        &source,
                        crop_rect,
                        &self.inner.config.output_dir,
                    )?;
                    Ok(Some(path))
                }
                None => Ok(None),
            }
        })();

        if let Some(window) = &main_window {
            if was_visible {
                let _ = window.show();
                if was_focused {
                    let _ = window.set_focus();
                }
            }
        }

        result
    }
}
