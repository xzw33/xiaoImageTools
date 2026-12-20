import { defineStore } from 'pinia'
import { ref } from 'vue'
import { Channel, invoke } from '@tauri-apps/api/core'
import { normalizeCompositeError } from '@/lib/types'
import type {
  DownloadEvent,
  DownloadOperation,
  DownloadSummary,
  DownloadTargetCheck,
  ImageDownloadPayload,
  PreparedDownloadPayload,
  SourceFolderEntry,
} from '@/lib/types'
import { useUiStore } from '@/stores/ui'

export interface DownloadFileResult {
  groupName: string
  fileName: string
  outcome: 'succeeded' | 'skipped' | 'failed'
  message: string | null
}

export const useDownloadsStore = defineStore('downloads', () => {
  const ui = useUiStore()

  const loading = ref(false)
  const error = ref<string | null>(null)
  const sourceRoot = ref('')
  const sourceRootError = ref<string | null>(null)
  const selectedScriptId = ref<string | null>(null)

  const payload = ref<ImageDownloadPayload | null>(null)
  const payloadId = ref<string | null>(null)
  const payloadScriptId = ref<string | null>(null)
  const lastSummary = ref<DownloadSummary | null>(null)
  const lastResultScriptId = ref<string | null>(null)

  const activeJobId = ref<string | null>(null)
  const activeOperation = ref<DownloadOperation | null>(null)
  const activeScriptId = ref<string | null>(null)
  const progressMessage = ref('')
  const totalFiles = ref(0)
  const completedFiles = ref(0)
  const succeeded = ref(0)
  const skipped = ref(0)
  const failed = ref(0)
  const currentFile = ref('')
  const fileResults = ref<DownloadFileResult[]>([])

  function resetProgress(total = 0) {
    totalFiles.value = total
    completedFiles.value = 0
    succeeded.value = 0
    skipped.value = 0
    failed.value = 0
    currentFile.value = ''
    fileResults.value = []
  }

  function handleEvent(event: DownloadEvent) {
    if (event.type === 'started') {
      activeOperation.value = event.operation
      resetProgress(event.totalFiles)
      progressMessage.value = event.operation === 'parse' ? '正在执行脚本…' : '正在下载…'
    } else if (event.type === 'progress') {
      progressMessage.value = event.message
    } else if (event.type === 'file') {
      currentFile.value = `${event.groupName} / ${event.fileName}`
      if (event.outcome === 'succeeded') succeeded.value += 1
      else if (event.outcome === 'skipped') skipped.value += 1
      else failed.value += 1
      completedFiles.value = succeeded.value + skipped.value + failed.value
      fileResults.value.push({
        groupName: event.groupName,
        fileName: event.fileName,
        outcome: event.outcome,
        message: event.message,
      })
    } else if (event.type === 'done') {
      progressMessage.value = event.cancelled
        ? '已取消'
        : activeOperation.value === 'parse'
          ? '脚本执行完成'
          : '下载完成'
    }
  }

  async function refreshSourceRoot() {
    sourceRootError.value = null
    try {
      sourceRoot.value = await invoke<string>('resolve_roster_source_dir', {
        configuredDir: ui.rosterSourceDir,
      })
    } catch (e) {
      sourceRoot.value = ''
      sourceRootError.value = normalizeCompositeError(e).message
    }
  }

  async function load() {
    if (loading.value) return
    loading.value = true
    try {
      await refreshSourceRoot()
    } finally {
      loading.value = false
    }
  }

  function clearPayload() {
    payload.value = null
    payloadId.value = null
    payloadScriptId.value = null
  }

  function forgetScript(scriptId: string) {
    if (payloadScriptId.value === scriptId) clearPayload()
    if (selectedScriptId.value === scriptId) selectedScriptId.value = null
  }

  async function runScript(scriptId: string): Promise<boolean> {
    if (activeJobId.value) return false
    const jobId = crypto.randomUUID()
    activeJobId.value = jobId
    activeOperation.value = 'parse'
    activeScriptId.value = scriptId
    error.value = null
    clearPayload()
    resetProgress()
    progressMessage.value = '正在执行脚本…'
    const onProgress = new Channel<DownloadEvent>()
    onProgress.onmessage = handleEvent
    try {
      const result = await invoke<PreparedDownloadPayload>('run_script', {
        scriptId,
        jobId,
        onProgress,
      })
      payload.value = result.payload
      payloadId.value = result.id
      payloadScriptId.value = scriptId
      selectedScriptId.value = scriptId
      return true
    } catch (e) {
      const normalized = normalizeCompositeError(e)
      if (normalized.kind === 'cancelled') {
        ui.notify('已取消执行脚本', 'info')
      } else {
        error.value = normalized.message
        ui.notify(`执行脚本失败：${normalized.message}`, 'error')
      }
      return false
    } finally {
      if (activeJobId.value === jobId) {
        activeJobId.value = null
        activeOperation.value = null
        activeScriptId.value = null
      }
    }
  }

  async function checkTarget(
    targetPayloadId: string,
    groupNames: string[],
    destinationSegments: string[],
  ): Promise<DownloadTargetCheck | null> {
    error.value = null
    try {
      return await invoke<DownloadTargetCheck>('check_download_target', {
        payloadId: targetPayloadId,
        configuredDir: ui.rosterSourceDir,
        destinationSegments,
        groupNames,
      })
    } catch (e) {
      const message = normalizeCompositeError(e).message
      error.value = message
      ui.notify(`检查下载位置失败：${message}`, 'error')
      return null
    }
  }

  async function startDownload(
    targetPayloadId: string,
    groupNames: string[],
    destinationSegments: string[],
    overwrite: boolean,
  ): Promise<DownloadSummary | null> {
    if (activeJobId.value) return null
    const jobId = crypto.randomUUID()
    activeJobId.value = jobId
    activeOperation.value = 'download'
    activeScriptId.value = payloadScriptId.value
    error.value = null
    resetProgress()
    progressMessage.value = '正在下载…'
    const onProgress = new Channel<DownloadEvent>()
    onProgress.onmessage = handleEvent
    try {
      const summary = await invoke<DownloadSummary>('start_download', {
        payloadId: targetPayloadId,
        jobId,
        configuredDir: ui.rosterSourceDir,
        destinationSegments,
        groupNames,
        overwrite,
        onProgress,
      })
      lastSummary.value = summary
      lastResultScriptId.value = payloadScriptId.value
      return summary
    } catch (e) {
      const message = normalizeCompositeError(e).message
      error.value = message
      ui.notify(`下载失败：${message}`, 'error')
      return null
    } finally {
      if (activeJobId.value === jobId) {
        activeJobId.value = null
        activeOperation.value = null
        activeScriptId.value = null
      }
    }
  }

  async function cancelActive() {
    if (!activeJobId.value) return
    progressMessage.value = '正在取消…'
    try {
      await invoke('cancel_download', { jobId: activeJobId.value })
    } catch (e) {
      ui.notify(`取消失败：${normalizeCompositeError(e).message}`, 'error')
    }
  }

  function listSourceFolders(parentSegments: string[]): Promise<SourceFolderEntry[]> {
    return invoke<SourceFolderEntry[]>('list_source_folders', {
      configuredDir: ui.rosterSourceDir,
      parentSegments,
    })
  }

  function createSourceFolder(parentSegments: string[], name: string): Promise<SourceFolderEntry> {
    return invoke<SourceFolderEntry>('create_source_folder', {
      configuredDir: ui.rosterSourceDir,
      parentSegments,
      name,
    })
  }

  async function openSourceFolder() {
    try {
      await invoke('open_source_folder', { configuredDir: ui.rosterSourceDir })
    } catch (e) {
      ui.notify(`打开来源文件夹失败：${normalizeCompositeError(e).message}`, 'error')
    }
  }

  return {
    loading,
    error,
    sourceRoot,
    sourceRootError,
    selectedScriptId,
    payload,
    payloadId,
    payloadScriptId,
    lastSummary,
    lastResultScriptId,
    activeJobId,
    activeOperation,
    activeScriptId,
    progressMessage,
    totalFiles,
    completedFiles,
    succeeded,
    skipped,
    failed,
    currentFile,
    fileResults,
    load,
    refreshSourceRoot,
    clearPayload,
    forgetScript,
    runScript,
    checkTarget,
    startDownload,
    cancelActive,
    listSourceFolders,
    createSourceFolder,
    openSourceFolder,
  }
})
