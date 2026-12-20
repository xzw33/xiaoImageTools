import { defineStore } from 'pinia'
import { ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { normalizeCompositeError } from '@/lib/types'
import type { ScriptLibrary } from '@/lib/types'
import { useDownloadsStore } from '@/stores/downloads'
import { useUiStore } from '@/stores/ui'

export const useScriptsStore = defineStore('scripts', () => {
  const ui = useUiStore()
  const downloads = useDownloadsStore()
  const library = ref<ScriptLibrary>({ scripts: [] })
  const loaded = ref(false)
  const loading = ref(false)
  const error = ref<string | null>(null)

  async function load() {
    if (loading.value) return
    loading.value = true
    error.value = null
    try {
      if (!loaded.value) {
        library.value = await invoke<ScriptLibrary>('load_script_library')
        loaded.value = true
      }
    } catch (e) {
      const message = normalizeCompositeError(e).message
      error.value = message
      ui.notify(`读取脚本库失败：${message}`, 'error')
    } finally {
      loading.value = false
    }
  }

  async function uploadScript(
    name: string,
    sourceUrl: string,
    allowedHosts: string[],
    sourcePath: string,
  ): Promise<boolean> {
    error.value = null
    try {
      library.value = await invoke<ScriptLibrary>('upload_script', {
        name,
        sourceUrl,
        allowedHosts,
        sourcePath,
      })
      downloads.clearPayload()
      return true
    } catch (e) {
      const message = normalizeCompositeError(e).message
      error.value = message
      ui.notify(`上传脚本失败：${message}`, 'error')
      return false
    }
  }

  async function replaceScript(scriptId: string, sourcePath: string): Promise<boolean> {
    error.value = null
    try {
      library.value = await invoke<ScriptLibrary>('replace_script', {
        scriptId,
        sourcePath,
      })
      downloads.clearPayload()
      return true
    } catch (e) {
      const message = normalizeCompositeError(e).message
      error.value = message
      ui.notify(`替换脚本失败：${message}`, 'error')
      return false
    }
  }

  async function updateScriptMetadata(
    scriptId: string,
    name: string,
    sourceUrl: string,
    allowedHosts: string[],
  ): Promise<boolean> {
    error.value = null
    try {
      library.value = await invoke<ScriptLibrary>('update_script_metadata', {
        scriptId,
        name,
        sourceUrl,
        allowedHosts,
      })
      downloads.clearPayload()
      return true
    } catch (e) {
      const message = normalizeCompositeError(e).message
      error.value = message
      ui.notify(`保存脚本信息失败：${message}`, 'error')
      return false
    }
  }

  async function removeScript(scriptId: string): Promise<boolean> {
    error.value = null
    try {
      library.value = await invoke<ScriptLibrary>('remove_script', { scriptId })
      downloads.forgetScript(scriptId)
      return true
    } catch (e) {
      const message = normalizeCompositeError(e).message
      error.value = message
      ui.notify(`删除脚本失败：${message}`, 'error')
      return false
    }
  }

  async function openScriptsFolder() {
    try {
      await invoke('open_download_scripts_dir')
    } catch (e) {
      ui.notify(`打开脚本目录失败：${normalizeCompositeError(e).message}`, 'error')
    }
  }

  return {
    library,
    loaded,
    loading,
    error,
    load,
    uploadScript,
    replaceScript,
    updateScriptMetadata,
    removeScript,
    openScriptsFolder,
  }
})
