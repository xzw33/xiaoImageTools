import { watch } from 'vue'
import { Channel, convertFileSrc, invoke } from '@tauri-apps/api/core'
import { open, save } from '@tauri-apps/plugin-dialog'
import { revealItemInDir } from '@tauri-apps/plugin-opener'
import { useCompositeStore } from '@/stores/composite'
import { useUiStore } from '@/stores/ui'
import { validateCompositeConfig, validateOutputFileStem } from '@/lib/validators'
import { normalizeCompositeError } from '@/lib/types'
import type { CompositeResult, ProgressEvent, Size } from '@/lib/types'

export const PREVIEW_DEBOUNCE_MS = 300
const IMAGE_FILTER = [{ name: '图片', extensions: ['png', 'jpg', 'jpeg', 'webp', 'bmp'] }]

let previewTimer: ReturnType<typeof setTimeout> | null = null
let previewSeq = 0
let watcherInstalled = false

function schedulePreview(delay = PREVIEW_DEBOUNCE_MS) {
  if (previewTimer) clearTimeout(previewTimer)
  previewTimer = setTimeout(() => {
    previewTimer = null
    void previewComposite()
  }, delay)
}

/** 监听配置变化，防抖 300ms 后刷新后端代理预览图 */
export function setupCompositeWatcher() {
  if (watcherInstalled) return
  watcherInstalled = true
  const store = useCompositeStore()
  watch(
    () => store.config,
    () => {
      schedulePreview()
    },
    { deep: true },
  )
}

/** 生成低分辨率代理预览（后端合成后返回 WebP 路径） */
export async function previewComposite(): Promise<void> {
  const store = useCompositeStore()
  if (store.config.inputs.length === 0) {
    previewSeq += 1
    if (previewTimer) {
      clearTimeout(previewTimer)
      previewTimer = null
    }
    if (store.previewJobId) {
      void invoke('cancel_composite', { jobId: store.previewJobId }).catch(() => {})
      store.previewJobId = null
    }
    store.clearPreview()
    if (store.status === 'previewing') store.status = 'idle'
    return
  }

  const issues = validateCompositeConfig(store.config).filter((i) => i.field !== 'inputs')
  if (issues.length > 0) {
    store.error = { kind: 'layoutInvalid', message: issues[0].message }
    return
  }

  previewSeq += 1
  const seq = previewSeq
  const jobId = crypto.randomUUID()
  const prevJobId = store.previewJobId
  store.previewJobId = jobId
  if (prevJobId) {
    void invoke('cancel_composite', { jobId: prevJobId }).catch(() => {})
  }
  store.status = 'previewing'
  store.error = null

  const onProgress = new Channel<ProgressEvent>()
  onProgress.onmessage = (ev) => {
    if (seq !== previewSeq) return
    store.applyProgress(ev)
  }

  try {
    const result = await invoke<CompositeResult>('composite_images', {
      jobId,
      config: { ...store.config, previewOnly: true },
      onProgress,
    })
    if (seq !== previewSeq) return
    store.previewUrl = convertFileSrc(result.outputPath)
    store.previewSize = { width: result.width, height: result.height }
    store.previewElapsedMs = result.elapsedMs
  } catch (e) {
    if (seq !== previewSeq) return
    const err = normalizeCompositeError(e)
    if (err.kind === 'cancelled') return
    store.error = { kind: err.kind, message: err.message }
  } finally {
    if (seq === previewSeq) {
      if (store.previewJobId === jobId) store.previewJobId = null
      if (store.status === 'previewing') {
        store.status = store.error ? 'error' : 'idle'
      }
      if (store.status === 'idle') store.progress = null
    }
  }
}

/** 全分辨率导出，成功后写入历史记录 */
export async function exportComposite(): Promise<CompositeResult | null> {
  const store = useCompositeStore()
  const ui = useUiStore()
  if (store.exportJobId) return null

  const issues = validateCompositeConfig(store.config)
  if (issues.length > 0) {
    store.error = { kind: 'layoutInvalid', message: issues[0].message }
    ui.notify(issues[0].message, 'error')
    return null
  }

  // 导出期间取消进行中的预览，避免争抢 CPU
  previewSeq += 1
  if (previewTimer) {
    clearTimeout(previewTimer)
    previewTimer = null
  }
  if (store.previewJobId) {
    void invoke('cancel_composite', { jobId: store.previewJobId }).catch(() => {})
    store.previewJobId = null
  }

  const jobId = crypto.randomUUID()
  store.exportJobId = jobId
  store.status = 'exporting'
  store.error = null
  store.progress = null

  const onProgress = new Channel<ProgressEvent>()
  onProgress.onmessage = (ev) => {
    store.applyProgress(ev)
  }

  try {
    const result = await invoke<CompositeResult>('composite_images', {
      jobId,
      config: { ...store.config, previewOnly: false },
      onProgress,
    })
    store.lastResult = result
    store.pushHistory({
      id: jobId,
      outputPath: result.outputPath,
      width: result.width,
      height: result.height,
      elapsedMs: result.elapsedMs,
      createdAt: Date.now(),
      format: store.config.output.format,
    })
    ui.notify(`导出成功 · ${result.width}×${result.height}`, 'success')
    if (!store.previewUrl) schedulePreview(0)
    return result
  } catch (e) {
    const err = normalizeCompositeError(e)
    if (err.kind === 'cancelled') {
      ui.notify('已取消导出', 'info')
      return null
    }
    store.error = { kind: err.kind, message: err.message }
    ui.notify(`导出失败：${err.message}`, 'error')
    return null
  } finally {
    if (store.exportJobId === jobId) store.exportJobId = null
    if (store.status === 'exporting') {
      store.status = store.error ? 'error' : 'idle'
    }
    store.progress = null
  }
}

export async function cancelComposite(): Promise<void> {
  const store = useCompositeStore()
  const jobId = store.exportJobId ?? store.previewJobId
  if (!jobId) return
  try {
    await invoke('cancel_composite', { jobId })
  } catch {
    // 任务可能已结束，忽略
  }
}

export async function pickBackgroundImage(): Promise<void> {
  const ui = useUiStore()
  try {
    const selected = await open({
      multiple: false,
      title: '选择背景图片',
      filters: IMAGE_FILTER,
    })
    if (!selected || Array.isArray(selected)) return
    const store = useCompositeStore()
    const bg = store.config.background
    if (bg.type === 'image') {
      bg.path = selected
    } else {
      store.config.background = { type: 'image', path: selected, opacity: 1, fit: 'cover' }
    }
  } catch (e) {
    ui.notify(`选择背景失败：${normalizeCompositeError(e).message}`, 'error')
  }
}

export async function pickWatermarkImage(): Promise<void> {
  const ui = useUiStore()
  try {
    const selected = await open({
      multiple: false,
      title: '选择水印图片（建议透明 PNG）',
      filters: IMAGE_FILTER,
    })
    if (!selected || Array.isArray(selected)) return
    const meta = await loadImageSize(selected).catch(() => null)
    useCompositeStore().setWatermark(selected, meta)
  } catch (e) {
    ui.notify(`选择水印失败：${normalizeCompositeError(e).message}`, 'error')
  }
}

/** 读取本地图片的宽高（仅元信息，不做任何像素处理） */
export function loadImageSize(path: string): Promise<Size> {
  return new Promise((resolve, reject) => {
    const img = new Image()
    img.onload = () => resolve({ width: img.naturalWidth, height: img.naturalHeight })
    img.onerror = () => reject(new Error('无法读取图片尺寸'))
    img.src = convertFileSrc(path)
  })
}

export async function pickOutputPath(): Promise<void> {
  const ui = useUiStore()
  try {
    const store = useCompositeStore()
    const format = store.config.output.format
    const ext = format === 'jpeg' ? 'jpg' : format
    const configuredStem = store.config.output.fileStem
    const stem =
      configuredStem && validateOutputFileStem(configuredStem) === null
        ? configuredStem
        : 'xiaoImageTools-collage'
    const path = await save({
      title: '选择导出位置',
      defaultPath: `${stem}.${ext}`,
      filters: [{ name: ext.toUpperCase(), extensions: [ext] }],
    })
    if (path) {
      store.config.output.path = path
      const name = path.split(/[\\/]/).pop() ?? ''
      const dot = name.lastIndexOf('.')
      store.config.output.fileStem = dot > 0 ? name.slice(0, dot) : name
      store.outputFileStemCustom = true
    }
  } catch (e) {
    ui.notify(`选择导出位置失败：${normalizeCompositeError(e).message}`, 'error')
  }
}

export async function revealOutput(path: string): Promise<void> {
  const ui = useUiStore()
  try {
    await revealItemInDir(path)
  } catch (e) {
    ui.notify(`无法定位文件：${normalizeCompositeError(e).message}`, 'error')
  }
}
