use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use tokio_util::sync::CancellationToken;
use xiaotools_core::contract::{
    CaptureOverlayContext, ImageDownloadPayload, PreparedDownloadPayload,
};
use xiaotools_core::error::CompositeError;
use xiaotools_core::scripts::PreparedScriptPayload;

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

/// 当前有效的标准图片下载数据与唯一活动任务。
#[derive(Clone)]
pub struct StoredDownloadPayload {
    pub script_id: String,
    pub payload: ImageDownloadPayload,
    pub allowed_hosts: Vec<String>,
}

struct ActiveDownload {
    job_id: String,
    token: CancellationToken,
}

#[derive(Default)]
pub struct DownloadState {
    payloads: Mutex<HashMap<String, StoredDownloadPayload>>,
    active: Mutex<Option<ActiveDownload>>,
}

impl DownloadState {
    fn payloads_lock(
        &self,
    ) -> Result<std::sync::MutexGuard<'_, HashMap<String, StoredDownloadPayload>>, CompositeError> {
        self.payloads
            .lock()
            .map_err(|e| CompositeError::io(format!("download payload lock: {e}")))
    }

    fn active_lock(
        &self,
    ) -> Result<std::sync::MutexGuard<'_, Option<ActiveDownload>>, CompositeError> {
        self.active
            .lock()
            .map_err(|e| CompositeError::io(format!("download active lock: {e}")))
    }

    pub fn begin(&self, job_id: &str) -> Result<CancellationToken, CompositeError> {
        let mut active = self.active_lock()?;
        if let Some(current) = active.as_ref() {
            return Err(CompositeError::invalid_input(format!(
                "已有下载任务在运行：{}",
                current.job_id
            )));
        }
        let token = CancellationToken::new();
        *active = Some(ActiveDownload {
            job_id: job_id.to_string(),
            token: token.clone(),
        });
        Ok(token)
    }

    pub fn finish(&self, job_id: &str) {
        if let Ok(mut active) = self.active.lock() {
            if active
                .as_ref()
                .is_some_and(|current| current.job_id == job_id)
            {
                *active = None;
            }
        }
    }

    pub fn cancel(&self, job_id: &str) -> Result<(), CompositeError> {
        let active = self.active_lock()?;
        if let Some(current) = active.as_ref() {
            if current.job_id == job_id {
                current.token.cancel();
            }
        }
        Ok(())
    }

    pub fn ensure_idle(&self) -> Result<(), CompositeError> {
        if self.active_lock()?.is_some() {
            return Err(CompositeError::invalid_input(
                "当前有脚本或下载任务正在运行，请先完成或取消",
            ));
        }
        Ok(())
    }

    pub fn insert_payload(
        &self,
        prepared: PreparedScriptPayload,
    ) -> Result<PreparedDownloadPayload, CompositeError> {
        let id = prepared.payload_id;
        let result = PreparedDownloadPayload {
            id: id.clone(),
            payload: prepared.payload.clone(),
        };
        let mut payloads = self.payloads_lock()?;
        payloads.retain(|_, stored| stored.script_id != prepared.script_id);
        payloads.insert(
            id,
            StoredDownloadPayload {
                script_id: prepared.script_id,
                payload: prepared.payload,
                allowed_hosts: prepared.allowed_hosts,
            },
        );
        Ok(result)
    }

    pub fn get_payload(&self, payload_id: &str) -> Result<StoredDownloadPayload, CompositeError> {
        self.payloads_lock()?
            .get(payload_id)
            .cloned()
            .ok_or_else(|| CompositeError::invalid_input("脚本结果已失效，请重新执行脚本"))
    }

    pub fn clear_payloads(&self) -> Result<(), CompositeError> {
        self.payloads_lock()?.clear();
        Ok(())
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

    #[test]
    fn download_state_serializes_jobs_and_replaces_payloads_per_script() {
        let state = DownloadState::default();
        let token = state.begin("job-1").unwrap();
        assert!(state.begin("job-2").is_err());
        state.ensure_idle().unwrap_err();
        state.cancel("job-1").unwrap();
        assert!(token.is_cancelled());
        state.finish("job-1");
        state.ensure_idle().unwrap();

        let prepared = |payload_id: &str| PreparedScriptPayload {
            payload_id: payload_id.to_string(),
            script_id: "script-1".to_string(),
            payload: ImageDownloadPayload {
                schema_version: 1,
                title: None,
                notes: None,
                groups: Vec::new(),
            },
            allowed_hosts: vec!["example.com".to_string()],
        };
        let returned = state.insert_payload(prepared("p1")).unwrap();
        assert_eq!(returned.id, "p1");
        assert_eq!(state.get_payload("p1").unwrap().payload.schema_version, 1);
        state.insert_payload(prepared("p2")).unwrap();
        assert!(state.get_payload("p1").is_err());
        assert_eq!(state.get_payload("p2").unwrap().script_id, "script-1");
        state.clear_payloads().unwrap();
        assert!(state.get_payload("p2").is_err());
    }
}
