import { defineStore } from 'pinia'
import { ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import type { ThemePreference } from '@/lib/types'

export type ViewId = 'roster' | 'capture' | 'history' | 'preferences' | 'about'
export type RosterTab = 'studio' | 'compose'
export type ToastTone = 'info' | 'success' | 'error'

const THEME_STORAGE_KEY = 'xiaotools.theme'

export const useUiStore = defineStore('ui', () => {
  const activeView = ref<ViewId>('roster')
  const rosterTab = ref<RosterTab>('studio')
  const panelCollapsed = ref(false)
  const sidebarCollapsed = ref(false)
  const theme = ref<ThemePreference>('dark')
  const toast = ref<{ id: number; message: string; tone: ToastTone } | null>(null)

  let toastTimer: ReturnType<typeof setTimeout> | null = null
  let toastId = 0

  try {
    const saved = localStorage.getItem(THEME_STORAGE_KEY)
    if (saved === 'dark' || saved === 'light') theme.value = saved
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

  function setRosterTab(tab: RosterTab) {
    rosterTab.value = tab
  }

  function goToCompose() {
    rosterTab.value = 'compose'
    activeView.value = 'roster'
  }

  return {
    activeView,
    rosterTab,
    panelCollapsed,
    sidebarCollapsed,
    theme,
    toast,
    applyTheme,
    setTheme,
    toggleTheme,
    notify,
    dismissToast,
    goTo,
    setRosterTab,
    goToCompose,
  }
})