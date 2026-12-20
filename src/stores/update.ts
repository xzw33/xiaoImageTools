import { defineStore } from 'pinia'
import { computed, ref } from 'vue'
import { getVersion } from '@tauri-apps/api/app'
import { check, type Update } from '@tauri-apps/plugin-updater'
import { relaunch } from '@tauri-apps/plugin-process'
import { normalizeCompositeError } from '@/lib/types'
import { useUiStore } from '@/stores/ui'

export type UpdateStatus =
  | 'idle'
  | 'checking'
  | 'available'
  | 'downloading'
  | 'installing'
  | 'up-to-date'
  | 'error'

export interface UpdateInfo {
  version: string
  currentVersion: string
  date?: string
  body?: string
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return '0 B'
  if (bytes < 1024) return `${Math.round(bytes)} B`
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`
  return `${(bytes / 1024 / 1024).toFixed(2)} MB`
}

function friendlyError(message: string): string {
  const raw = (message || '').trim()
  if (!raw) return '未知错误'
  if (/\b404\b/.test(raw)) return '更新服务暂不可用（404），请稍后再试'
  if (/network|timed? ?out|dns|connect|error sending request/i.test(raw)) {
    return '网络连接失败，请检查网络后重试'
  }
  return raw.length > 160 ? `${raw.slice(0, 157)}…` : raw
}

export const useUpdateStore = defineStore('update', () => {
  const currentVersion = ref('')
  const status = ref<UpdateStatus>('idle')
  const info = ref<UpdateInfo | null>(null)
  const dialogOpen = ref(false)
  const error = ref<string | null>(null)
  const dismissedVersion = ref<string | null>(null)
  const lastCheckedAt = ref<number | null>(null)
  const downloadedBytes = ref(0)
  const totalBytes = ref<number | null>(null)

  let pendingUpdate: Update | null = null
  let startupTimer: ReturnType<typeof setTimeout> | null = null
  let autoInterval: ReturnType<typeof setInterval> | null = null
  let autoStarted = false

  const busy = computed(
    () =>
      status.value === 'checking' ||
      status.value === 'downloading' ||
      status.value === 'installing',
  )
  const inProgress = computed(
    () => status.value === 'downloading' || status.value === 'installing',
  )
  const percent = computed<number | null>(() => {
    if (!totalBytes.value || totalBytes.value <= 0) return null
    return Math.min(100, Math.round((downloadedBytes.value / totalBytes.value) * 100))
  })

  async function loadVersion() {
    if (currentVersion.value) return
    try {
      currentVersion.value = await getVersion()
    } catch {
      currentVersion.value = '0.2.4'
    }
  }

  async function closePending() {
    if (!pendingUpdate) return
    const update = pendingUpdate
    pendingUpdate = null
    try {
      await update.close()
    } catch {
      // ignore
    }
  }

  async function runCheck(silent: boolean) {
    if (busy.value) return
    await loadVersion()

    if (pendingUpdate && info.value && status.value === 'available') {
      if (!silent || dismissedVersion.value !== info.value.version) dialogOpen.value = true
      return
    }
    if (pendingUpdate) await closePending()

    status.value = 'checking'
    error.value = null
    try {
      const update = await check()
      lastCheckedAt.value = Date.now()
      if (!update) {
        info.value = null
        status.value = 'up-to-date'
        if (!silent) useUiStore().notify('已是最新版本', 'success')
        return
      }
      pendingUpdate = update
      currentVersion.value = update.currentVersion || currentVersion.value
      info.value = {
        version: update.version,
        currentVersion: update.currentVersion || currentVersion.value,
        date: update.date,
        body: update.body,
      }
      status.value = 'available'
      if (!silent || dismissedVersion.value !== update.version) dialogOpen.value = true
    } catch (e) {
      const msg = friendlyError(normalizeCompositeError(e).message)
      if (silent) {
        // 启动/周期检查失败时不打扰用户
        status.value = info.value && pendingUpdate ? 'available' : 'idle'
        error.value = null
      } else {
        await closePending()
        info.value = null
        status.value = 'error'
        error.value = msg
        useUiStore().notify(`检查更新失败：${msg}`, 'error')
      }
    }
  }

  /** 手动检查更新（关于 → 软件更新） */
  async function checkForUpdates() {
    if (busy.value) return
    if (pendingUpdate && info.value && status.value === 'available') {
      dialogOpen.value = true
      return
    }
    await runCheck(false)
  }

  /** 下载更新并安装；Windows 下安装器会自动重启应用 */
  async function installUpdate() {
    if (status.value === 'checking' || status.value === 'downloading' || status.value === 'installing') {
      return
    }
    dialogOpen.value = true

    if (!pendingUpdate) {
      await runCheck(true)
      if (!pendingUpdate) {
        if (!info.value) {
          status.value = 'error'
          error.value = '更新信息已失效，请重新检查更新'
        }
        return
      }
    }

    const update = pendingUpdate
    status.value = 'downloading'
    error.value = null
    downloadedBytes.value = 0
    totalBytes.value = null

    try {
      await update.downloadAndInstall((event) => {
        if (event.event === 'Started') {
          downloadedBytes.value = 0
          totalBytes.value = event.data.contentLength ?? null
        } else if (event.event === 'Progress') {
          downloadedBytes.value += event.data.chunkLength
          if (totalBytes.value && downloadedBytes.value > totalBytes.value) {
            downloadedBytes.value = totalBytes.value
          }
        } else if (event.event === 'Finished') {
          if (totalBytes.value != null) downloadedBytes.value = totalBytes.value
          status.value = 'installing'
        }
      })
      // Windows 下安装器会重启应用；其他平台在此兜底重启
      pendingUpdate = null
      status.value = 'installing'
      await relaunch().catch(() => {})
    } catch (e) {
      const msg = friendlyError(normalizeCompositeError(e).message)
      await closePending()
      status.value = 'error'
      error.value = `更新失败：${msg}`
      dialogOpen.value = true
    }
  }

  function dismissDialog() {
    if (inProgress.value) return
    dialogOpen.value = false
    if (info.value) dismissedVersion.value = info.value.version
  }

  /** 启动后自动检查一次，并每 2 小时静默检查 */
  function startAutoCheck() {
    if (autoStarted) return
    autoStarted = true
    void loadVersion()
    if (startupTimer) clearTimeout(startupTimer)
    startupTimer = setTimeout(() => {
      startupTimer = null
      void runCheck(true)
    }, 1800)
    if (autoInterval) clearInterval(autoInterval)
    autoInterval = setInterval(() => {
      void runCheck(true)
    }, 2 * 60 * 60 * 1000)
  }

  return {
    currentVersion,
    status,
    info,
    dialogOpen,
    error,
    lastCheckedAt,
    downloadedBytes,
    totalBytes,
    busy,
    inProgress,
    percent,
    loadVersion,
    checkForUpdates,
    installUpdate,
    dismissDialog,
    startAutoCheck,
  }
})
