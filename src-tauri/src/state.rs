use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use tokio_util::sync::CancellationToken;
use xiaotools_core::contract::CaptureOverlayContext;
use xiaotools_core::error::CompositeError;

/// 活跃任务注册表：jobId -> CancellationToken。
#[derive(Default)]
pub struct JobRegistry {
    jobs: Mutex<HashMap<String, CancellationToken>>,
}

impl JobRegistry {
    /// 注册任务；若同一 jobId 已存在则先取消旧任务。
    pub fn register(&self, job_id: &str) -> CancellationToken {
        let token = CancellationToken::new();
        if let Ok(mut jobs) = self.jobs.lock() {
            if let Some(old) = jobs.insert(job_id.to_string(), token.clone()) {
                old.cancel();
            }
        }
        token
    }

    pub fn cancel(&self, job_id: &str) {
        if let Ok(jobs) = self.jobs.lock() {
            if let Some(token) = jobs.get(job_id) {
                token.cancel();
            }
        }
    }

    pub fn finish(&self, job_id: &str) {
        if let Ok(mut jobs) = self.jobs.lock() {
            jobs.remove(job_id);
        }
    }

    #[cfg(test)]
    pub fn active_count(&self) -> usize {
        self.jobs.lock().map(|j| j.len()).unwrap_or(0)
    }
}

/// 当前框选截图上下文（截图路径、窗口列表与初始选区，供 overlay 窗口读取）。
#[derive(Default)]
pub struct CaptureOverlayState {
    context: Mutex<Option<CaptureOverlayContext>>,
}

impl CaptureOverlayState {
    fn lock(
        &self,
    ) -> Result<std::sync::MutexGuard<'_, Option<CaptureOverlayContext>>, CompositeError> {
        self.context
            .lock()
            .map_err(|e| CompositeError::io(format!("capture state lock: {e}")))
    }

    pub fn set(&self, context: CaptureOverlayContext) -> Result<(), CompositeError> {
        *self.lock()? = Some(context);
        Ok(())
    }

    pub fn get(&self) -> Result<CaptureOverlayContext, CompositeError> {
        self.lock()?
            .clone()
            .ok_or_else(|| CompositeError::io("no active capture selection"))
    }

    pub fn clear(&self) -> Result<(), CompositeError> {
        *self.lock()? = None;
        Ok(())
    }
}

/// 关闭主窗口时的行为：true 隐藏至托盘，false 直接退出应用。
pub struct CloseBehaviorState(AtomicBool);

impl Default for CloseBehaviorState {
    fn default() -> Self {
        Self(AtomicBool::new(true))
    }
}

impl CloseBehaviorState {
    pub fn set(&self, close_to_tray: bool) {
        self.0.store(close_to_tray, Ordering::Relaxed);
    }

    pub fn close_to_tray(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn register_cancel_finish_lifecycle() {
        let registry = JobRegistry::default();
        let token = registry.register("job-1");
        assert!(!token.is_cancelled());
        assert_eq!(registry.active_count(), 1);

        registry.cancel("job-1");
        assert!(token.is_cancelled());

        registry.finish("job-1");
        assert_eq!(registry.active_count(), 0);
        // 已结束任务再取消不报错
        registry.cancel("job-1");
    }

    #[test]
    fn close_behavior_defaults_to_tray_and_updates() {
        let state = CloseBehaviorState::default();
        assert!(state.close_to_tray());
        state.set(false);
        assert!(!state.close_to_tray());
        state.set(true);
        assert!(state.close_to_tray());
    }

    #[test]
    fn registering_same_id_cancels_previous() {
        let registry = JobRegistry::default();
        let first = registry.register("job-1");
        let second = registry.register("job-1");
        assert!(first.is_cancelled());
        assert!(!second.is_cancelled());
        assert_eq!(registry.active_count(), 1);
    }
}
