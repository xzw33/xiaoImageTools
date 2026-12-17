import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { useCaptureStore } from '@/stores/capture'
import { useUiStore } from '@/stores/ui'
import { normalizeCompositeError } from '@/lib/types'

let eventsInstalled = false

/** 发起原生选区截图（截取鼠标所在显示器并打开原生选区窗口） */
export async function captureRegion(): Promise<void> {
  const capture = useCaptureStore()
  const ui = useUiStore()
  if (capture.capturing) return
  capture.capturing = true
  capture.error = null
  try {
    await invoke('shot_capture')
  } catch (e) {
    const msg = normalizeCompositeError(e).message
    capture.error = msg
    ui.notify(`框选截图失败：${msg}`, 'error')
  } finally {
    capture.capturing = false
  }
}

/** 监听原生截图完成/失败事件，把结果记录到主窗口 */
export async function setupCaptureEvents(): Promise<void> {
  if (eventsInstalled) return
  try {
    await listen<string>('capture-region-complete', (event) => {
      useCaptureStore().recordCapture(event.payload)
      useUiStore().notify('截图已保存并已复制到剪贴板', 'success')
    })
    await listen<string>('capture-region-failed', (event) => {
      const capture = useCaptureStore()
      capture.error = event.payload
      useUiStore().notify(`截图失败：${event.payload}`, 'error')
    })
    eventsInstalled = true
  } catch {
    // 非 Tauri 环境（浏览器预览）忽略
  }
}

/** 预热截图服务并读取 Rust 全局快捷键注册状态 */
export async function setupGlobalShortcut(): Promise<void> {
  const capture = useCaptureStore()
  try {
    capture.shortcutActive = await invoke<boolean>('shot_prewarm')
  } catch {
    capture.shortcutActive = false
  }
}
