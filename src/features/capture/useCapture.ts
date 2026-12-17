import { Channel, invoke } from '@tauri-apps/api/core'
import { register } from '@tauri-apps/plugin-global-shortcut'
import { DEFAULT_SHORTCUT_ACCELERATOR, useCaptureStore } from '@/stores/capture'
import { useUiStore } from '@/stores/ui'
import { normalizeCompositeError } from '@/lib/types'
import type { ProgressEvent } from '@/lib/types'

let shortcutInstalled = false

/** 捕获主显示器，返回临时 PNG 文件路径 */
export async function captureScreen(): Promise<string | null> {
  const capture = useCaptureStore()
  if (capture.capturing) return null
  capture.capturing = true
  capture.error = null
  try {
    const onProgress = new Channel<ProgressEvent>()
    const path = await invoke<string>('capture_screen', { onProgress })
    capture.recordCapture(path)
    return path
  } catch (e) {
    capture.error = normalizeCompositeError(e).message
    return null
  } finally {
    capture.capturing = false
  }
}

/** 截取当前屏幕并保存为 PNG 临时文件 */
export async function captureAndSave(): Promise<string | null> {
  const ui = useUiStore()
  const path = await captureScreen()
  if (!path) {
    const capture = useCaptureStore()
    if (capture.error) ui.notify(`截图失败：${capture.error}`, 'error')
    return null
  }
  ui.notify('截图已保存', 'success')
  return path
}

/** 注册全局截图快捷键（Ctrl+Shift+A） */
export async function setupGlobalShortcut(): Promise<void> {
  if (shortcutInstalled) return
  const capture = useCaptureStore()
  try {
    await register(DEFAULT_SHORTCUT_ACCELERATOR, (event) => {
      if (event.state === 'Pressed') {
        void captureAndSave()
      }
    })
    shortcutInstalled = true
    capture.shortcutActive = true
  } catch {
    capture.shortcutActive = false
  }
}
