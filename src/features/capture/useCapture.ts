import { Channel, invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { register, unregisterAll } from '@tauri-apps/plugin-global-shortcut'
import { CAPTURE_SHORTCUT_ACCELERATORS, useCaptureStore } from '@/stores/capture'
import { useUiStore } from '@/stores/ui'
import { normalizeCompositeError } from '@/lib/types'
import type { ProgressEvent } from '@/lib/types'

let shortcutInstalled = false
let eventsInstalled = false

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

/** 全屏截图并保存为 PNG 临时文件 */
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

/** 捕获主显示器并打开全屏框选窗口 */
export async function captureRegion(): Promise<void> {
  const capture = useCaptureStore()
  const ui = useUiStore()
  if (capture.capturing) return
  capture.capturing = true
  capture.error = null
  try {
    await invoke('start_capture_selection')
  } catch (e) {
    const msg = normalizeCompositeError(e).message
    capture.error = msg
    ui.notify(`框选截图失败：${msg}`, 'error')
  } finally {
    capture.capturing = false
  }
}

/** 监听框选窗口完成裁剪的事件，把结果记录到主窗口 */
export async function setupCaptureEvents(): Promise<void> {
  if (eventsInstalled) return
  try {
    await listen<string>('capture-region-complete', (event) => {
      useCaptureStore().recordCapture(event.payload)
      useUiStore().notify('截图已保存', 'success')
    })
    eventsInstalled = true
  } catch {
    // 非 Tauri 环境（浏览器预览）忽略
  }
}

/** 注册全局截图快捷键（F1 / Alt+Q） */
export async function setupGlobalShortcut(): Promise<void> {
  if (shortcutInstalled) return
  const capture = useCaptureStore()
  // 刷新页面后后端仍保留旧页面注册的快捷键与失效回调，需先清理再重新绑定
  try {
    await unregisterAll()
  } catch {
    // 非 Tauri 环境（浏览器预览）忽略
  }
  const results = await Promise.allSettled(
    CAPTURE_SHORTCUT_ACCELERATORS.map((accelerator) =>
      register(accelerator, (event) => {
        if (event.state === 'Pressed') {
          void captureRegion()
        }
      }),
    ),
  )
  shortcutInstalled = results.some((result) => result.status === 'fulfilled')
  capture.shortcutActive = shortcutInstalled
}
