import { defineStore } from 'pinia'
import { ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import type { ThemePreference } from '@/lib/types'

export type ViewId =
  | 'roster'
  | 'capture'
  | 'scripts'
  | 'downloads'
  | 'history'
  | 'preferences'
  | 'about'
export type ToastTone = 'info' | 'success' | 'error'

const THEME_STORAGE_KEY = 'xiaotools.theme'
const CLOSE_TO_TRAY_STORAGE_KEY = 'xiaotools.closeToTray'
const ROSTER_SOURCE_STORAGE_KEY = 'xiaotools.rosterSourceDir'

export const useUiStore = defineStore('ui', () => {
  const activeView = ref<ViewId>('roster')
  const panelCollapsed = ref(false)
  const sidebarCollapsed = ref(false)
  const theme = ref<ThemePreference>('dark')
  const closeToTray = ref(true)
  const rosterSourceDir = ref<string | null>(null)
  const toast = ref<{ id: number; message: string; tone: ToastTone } | null>(null)

  let toastTimer: ReturnType<typeof setTimeout> | null = null
  let toastId = 0

  try {
    const saved = localStorage.getItem(THEME_STORAGE_KEY)
    if (saved === 'dark' || saved === 'light') theme.value = saved
  } catch {
    // 非浏览器环境忽略
  }

  try {
    const saved = localStorage.getItem(CLOSE_TO_TRAY_STORAGE_KEY)
    if (saved === 'true' || saved === 'false') closeToTray.value = saved === 'true'
  } catch {
    // 非浏览器环境忽略
  }

  try {
    const saved = localStorage.getItem(ROSTER_SOURCE_STORAGE_KEY)
    if (saved) rosterSourceDir.value = saved
  } catch {
    // 非浏览器环境忽略
  }

  /** 同步原生窗口外观：深浅主题 + Windows 标题栏配色与页面背景一致 */
  function syncNativeTheme(next: ThemePreference) {
    void invoke('sync_window_chrome', { theme: next }).catch(() => {
      // 非 Tauri 环境（浏览器预览）忽略
    })
  }

  function applyTheme() {
    try {
      document.documentElement.dataset.theme = theme.value
    } catch {
      // ignore
    }
    syncNativeTheme(theme.value)
  }

  function setTheme(next: ThemePreference) {
    theme.value = next
    try {
      localStorage.setItem(THEME_STORAGE_KEY, next)
    } catch {
      // ignore
    }
    applyTheme()
  }

  function toggleTheme() {
    setTheme(theme.value === 'dark' ? 'light' : 'dark')
  }

  /** 同步原生窗口关闭行为偏好 */
  function syncCloseBehavior() {
    void invoke('set_close_behavior', { closeToTray: closeToTray.value }).catch(() => {
      // 非 Tauri 环境（浏览器预览）忽略
    })
  }

  function setCloseToTray(enabled: boolean) {
    closeToTray.value = enabled
    try {
      localStorage.setItem(CLOSE_TO_TRAY_STORAGE_KEY, String(enabled))
    } catch {
      // ignore
    }
    syncCloseBehavior()
  }

  function setRosterSourceDir(dir: string | null) {
    rosterSourceDir.value = dir
    try {
      if (dir === null) localStorage.removeItem(ROSTER_SOURCE_STORAGE_KEY)
      else localStorage.setItem(ROSTER_SOURCE_STORAGE_KEY, dir)
    } catch {
      // ignore
    }
  }

  function notify(message: string, tone: ToastTone = 'info') {
    toast.value = { id: ++toastId, message, tone }
    if (toastTimer) clearTimeout(toastTimer)
    toastTimer = setTimeout(() => {
      toast.value = null
    }, 2800)
  }

  function dismissToast() {
    if (toastTimer) clearTimeout(toastTimer)
    toast.value = null
  }

  function goTo(view: ViewId) {
    activeView.value = view
  }

  return {
    activeView,
    panelCollapsed,
    sidebarCollapsed,
    theme,
    closeToTray,
    rosterSourceDir,
    toast,
    applyTheme,
    setTheme,
    toggleTheme,
    syncCloseBehavior,
    setCloseToTray,
    setRosterSourceDir,
    notify,
    dismissToast,
    goTo,
  }
})
