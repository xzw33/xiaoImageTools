import { defineStore } from 'pinia'
import { computed, ref } from 'vue'
import type {
  CompositeConfig,
  CompositeResult,
  HistoryEntry,
  JobStatus,
  ProgressEvent,
  ProgressState,
  Size,
} from '@/lib/types'

export const SUPPORTED_IMAGE_EXTENSIONS = ['png', 'jpg', 'jpeg', 'webp', 'bmp']

export function isSupportedImagePath(path: string): boolean {
  const ext = path.split('.').pop()?.toLowerCase() ?? ''
  return SUPPORTED_IMAGE_EXTENSIONS.includes(ext)
}

export function createDefaultCompositeConfig(): CompositeConfig {
  return {
    inputs: [],
    layout: { columns: 3, gap: 8, padding: 16, fit: 'contain' },
    background: { type: 'color', rgba: [244, 246, 252, 255] },
    output: { format: 'png', quality: 90 },
  }
}

export const useCompositeStore = defineStore('composite', () => {
  const config = ref<CompositeConfig>(createDefaultCompositeConfig())
  const previewJobId = ref<string | null>(null)
  const exportJobId = ref<string | null>(null)
  const status = ref<JobStatus>('idle')
  const progress = ref<ProgressState | null>(null)
  const error = ref<{ kind: string; message: string } | null>(null)
  const previewUrl = ref<string | null>(null)
  const previewSize = ref<Size | null>(null)
  const outputSize = ref<Size | null>(null)
  const lastResult = ref<CompositeResult | null>(null)
  const previewElapsedMs = ref<number | null>(null)
  const watermarkMeta = ref<Size | null>(null)
  const history = ref<HistoryEntry[]>([])

  const activeJobId = computed(() => exportJobId.value)

  function applyProgress(ev: ProgressEvent) {
    switch (ev.type) {
      case 'started':
        outputSize.value = { width: ev.outputWidth, height: ev.outputHeight }
        progress.value = null
        break
      case 'phase':
        progress.value = { phase: ev.phase, current: ev.current, total: ev.total }
        break
      case 'done':
        progress.value = null
        break
      case 'failed':
        progress.value = null
        error.value = { kind: 'unknown', message: ev.message }
        break
    }
  }

  function addInputs(paths: string[]) {
    const existing = new Set(config.value.inputs)
    for (const path of paths) {
      if (path && !existing.has(path)) {
        config.value.inputs.push(path)
        existing.add(path)
      }
    }
  }

  function removeInput(index: number) {
    if (index >= 0 && index < config.value.inputs.length) {
      config.value.inputs.splice(index, 1)
    }
  }

  function moveInput(from: number, to: number) {
    const inputs = config.value.inputs
    if (from === to || from < 0 || to < 0 || from >= inputs.length || to >= inputs.length) return
    const [item] = inputs.splice(from, 1)
    inputs.splice(to, 0, item)
  }

  function clearInputs() {
    config.value.inputs = []
  }

  function setWatermark(path: string, meta: Size | null) {
    watermarkMeta.value = meta
    if (config.value.watermark) {
      config.value.watermark.path = path
    } else {
      config.value.watermark = {
        path,
        anchor: 'bottomRight',
        offset: { x: 24, y: 24 },
        scale: 0.18,
        opacity: 0.85,
        tiling: undefined,
      }
    }
  }

  function removeWatermark() {
    config.value.watermark = undefined
    watermarkMeta.value = null
  }

  function resetWatermarkOffset() {
    if (config.value.watermark) {
      config.value.watermark.offset = { x: 0, y: 0 }
    }
  }

  function clearPreview() {
    previewUrl.value = null
    previewSize.value = null
    outputSize.value = null
    previewElapsedMs.value = null
    progress.value = null
    error.value = null
  }

  function pushHistory(entry: HistoryEntry) {
    history.value.unshift(entry)
    if (history.value.length > 50) history.value.length = 50
  }

  function clearHistory() {
    history.value = []
  }

  return {
    config,
    previewJobId,
    exportJobId,
    activeJobId,
    status,
    progress,
    error,
    previewUrl,
    previewSize,
    outputSize,
    lastResult,
    previewElapsedMs,
    watermarkMeta,
    history,
    applyProgress,
    addInputs,
    removeInput,
    moveInput,
    clearInputs,
    setWatermark,
    removeWatermark,
    resetWatermarkOffset,
    clearPreview,
    pushHistory,
    clearHistory,
  }
})
