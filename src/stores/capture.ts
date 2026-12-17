import { defineStore } from 'pinia'
import { ref } from 'vue'

export const DEFAULT_SHORTCUT_ACCELERATOR = 'CommandOrControl+Shift+A'
export const DEFAULT_SHORTCUT_LABEL = 'Ctrl + Shift + A'

export const useCaptureStore = defineStore('capture', () => {
  const capturing = ref(false)
  const error = ref<string | null>(null)
  const lastCapturePath = ref<string | null>(null)
  const recent = ref<string[]>([])
  const autoAddToComposite = ref(true)
  const shortcutActive = ref(false)

  function recordCapture(path: string) {
    lastCapturePath.value = path
    recent.value = [path, ...recent.value.filter((p) => p !== path)].slice(0, 8)
  }

  function clearRecent() {
    recent.value = []
    lastCapturePath.value = null
  }

  return {
    capturing,
    error,
    lastCapturePath,
    recent,
    autoAddToComposite,
    shortcutActive,
    recordCapture,
    clearRecent,
  }
})
