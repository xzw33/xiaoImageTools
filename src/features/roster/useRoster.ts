import { watch } from 'vue'
import { useRosterStore } from '@/stores/roster'

export const LAYOUT_REFRESH_DEBOUNCE_MS = 300

let refreshTimer: ReturnType<typeof setTimeout> | null = null
let watcherInstalled = false

/** 监听拼图布局变化，防抖后基于上次生成的名单与角色重绘结果 */
export function setupRosterLayoutWatcher() {
  if (watcherInstalled) return
  watcherInstalled = true
  const store = useRosterStore()
  watch(
    () => store.layout,
    () => {
      if (!store.result) return
      if (refreshTimer) clearTimeout(refreshTimer)
      refreshTimer = setTimeout(() => {
        refreshTimer = null
        void store.refreshCollage()
      }, LAYOUT_REFRESH_DEBOUNCE_MS)
    },
    { deep: true },
  )
}
