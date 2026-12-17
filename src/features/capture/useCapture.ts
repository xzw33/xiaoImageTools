import { invoke } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { register } from '@tauri-apps/plugin-global-shortcut'
import { capture, prewarm } from '@open-snapora/tauri'
import { DEFAULT_SHORTCUT_ACCELERATOR, useCaptureStore } from '@/stores/capture'
import { useUiStore } from '@/stores/ui'
import { normalizeCompositeError } from '@/lib/types'

let shortcutInstalled = false

const SNAP_OPTIONS: Parameters<typeof capture>[0] = {
  locale: 'zh-CN',
  showCopyFeedback: true,
  defaultTool: 'select',
  tools: ['rectangle', 'ellipse', 'arrow', 'brush', 'text', 'mosaic', 'watermark'],
}

function bytesToBase64(bytes: Uint8Array): string {
  const chunkSize = 0x8000
  let binary = ''
  for (let i = 0; i < bytes.length; i += chunkSize) {
    binary += String.fromCharCode(...bytes.subarray(i, i + chunkSize))
  }
  return btoa(binary)
}

/** 后台预热 Snapora 透明遮罩窗口，减少首次截图延迟 */
export async function prewarmCapture(): Promise<void> {
  await prewarm()
}

/** 打开 Snapora 截图标注界面；完成后结果写入剪贴板并记录到最近截图 */
export async function captureWithSnapora(): Promise<void> {
  const captureStore = useCaptureStore()
  const ui = useUiStore()
  if (captureStore.capturing) return
  captureStore.capturing = true
  captureStore.error = null

  const win = getCurrentWindow()
  let ownerHidden = false
  try {
    if (await win.isFocused()) {
      await win.hide()
      ownerHidden = true
      await new Promise((resolve) => setTimeout(resolve, 80))
    }
    const result = await capture(SNAP_OPTIONS)
    if (result.status === 'completed') {
      const path = await invoke<string>('save_capture_image', {
        pngBase64: bytesToBase64(result.data),
      })
      captureStore.recordCapture(path)
      ui.notify('截图已保存并复制到剪贴板', 'success')
    } else if (result.status === 'failed') {
      captureStore.error = result.message
      ui.notify(`截图失败：${result.message}`, 'error')
    }
  } catch (e) {
    const msg = normalizeCompositeError(e).message
    captureStore.error = msg
    ui.notify(`截图失败：${msg}`, 'error')
  } finally {
    try {
      if (ownerHidden) {
        await win.show()
        await win.setFocus()
      }
    } finally {
      captureStore.capturing = false
    }
  }
}

/** 注册全局截图快捷键（Ctrl+Shift+A） */
export async function setupGlobalShortcut(): Promise<void> {
  if (shortcutInstalled) return
  const captureStore = useCaptureStore()
  try {
    await register(DEFAULT_SHORTCUT_ACCELERATOR, (event) => {
      if (event.state === 'Pressed') {
        void captureWithSnapora()
      }
    })
    shortcutInstalled = true
    captureStore.shortcutActive = true
  } catch {
    captureStore.shortcutActive = false
  }
}
