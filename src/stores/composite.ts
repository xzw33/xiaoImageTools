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

export function createDefaultCompositeConfig(): CompositeConfig {
  return {
    inputs: [],
    layout: { columns: 1, gap: 0, padding: 0, fit: 'stretch' },
    background: { type: 'color', rgba: [248, 249, 250, 255] },
    output: { format: 'jpeg', quality: 90 },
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
  const outputFileStemCustom = ref(false)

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
    outputFileStemCustom,
    applyProgress,
    setWatermark,
    removeWatermark,
    resetWatermarkOffset,
    clearPreview,
    pushHistory,
    clearHistory,
  }
})
