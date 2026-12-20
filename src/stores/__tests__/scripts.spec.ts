import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'

const mocks = vi.hoisted(() => ({ invoke: vi.fn() }))

vi.mock('@tauri-apps/api/core', () => ({
  invoke: mocks.invoke,
  Channel: class {
    onmessage: ((event: unknown) => void) | null = null
  },
}))

import type { ImageDownloadPayload, ScriptInfo, ScriptLibrary } from '@/lib/types'
import { useDownloadsStore } from '../downloads'
import { useScriptsStore } from '../scripts'
import { useUiStore } from '../ui'

const script: ScriptInfo = {
  id: 's1',
  name: '角色列表脚本',
  fileName: 's1.js',
  sourceUrl: 'https://example.com/characters',
  allowedHosts: ['example.com'],
}

const library: ScriptLibrary = { scripts: [script] }

const payload: ImageDownloadPayload = {
  schemaVersion: 1,
  title: null,
  notes: null,
  groups: [{ name: '玛微卡', images: [] }],
}

beforeEach(() => {
  setActivePinia(createPinia())
  mocks.invoke.mockReset()
})

describe('scripts store', () => {
  it('loads the script library', async () => {
    mocks.invoke.mockResolvedValue(library)
    const store = useScriptsStore()
    await store.load()
    expect(store.loaded).toBe(true)
    expect(store.library.scripts).toEqual([script])
    expect(mocks.invoke).toHaveBeenCalledWith('load_script_library')
  })

  it('uploads a script and invalidates the download payload', async () => {
    const downloads = useDownloadsStore()
    downloads.payload = payload
    downloads.payloadId = 'p1'
    downloads.payloadScriptId = 's1'
    mocks.invoke.mockResolvedValue(library)
    const store = useScriptsStore()
    await expect(
      store.uploadScript('角色列表脚本', 'https://example.com/characters', ['example.com'], 'C:/tmp/plan.js'),
    ).resolves.toBe(true)
    expect(mocks.invoke).toHaveBeenCalledWith('upload_script', {
      name: '角色列表脚本',
      sourceUrl: 'https://example.com/characters',
      allowedHosts: ['example.com'],
      sourcePath: 'C:/tmp/plan.js',
    })
    expect(store.library).toEqual(library)
    expect(downloads.payload).toBeNull()
  })

  it('replaces script source and updates metadata', async () => {
    mocks.invoke.mockResolvedValue(library)
    const store = useScriptsStore()
    await expect(store.replaceScript('s1', 'C:/tmp/new.js')).resolves.toBe(true)
    expect(mocks.invoke).toHaveBeenCalledWith('replace_script', {
      scriptId: 's1',
      sourcePath: 'C:/tmp/new.js',
    })
    await expect(
      store.updateScriptMetadata('s1', '新名称', 'https://example.com/characters', ['example.com']),
    ).resolves.toBe(true)
    expect(mocks.invoke).toHaveBeenCalledWith('update_script_metadata', {
      scriptId: 's1',
      name: '新名称',
      sourceUrl: 'https://example.com/characters',
      allowedHosts: ['example.com'],
    })
  })

  it('removes a script and forgets its selected download result', async () => {
    const downloads = useDownloadsStore()
    downloads.payload = payload
    downloads.payloadId = 'p1'
    downloads.payloadScriptId = 's1'
    downloads.selectedScriptId = 's1'
    mocks.invoke.mockResolvedValue({ scripts: [] })
    const store = useScriptsStore()
    await expect(store.removeScript('s1')).resolves.toBe(true)
    expect(mocks.invoke).toHaveBeenCalledWith('remove_script', { scriptId: 's1' })
    expect(downloads.payload).toBeNull()
    expect(downloads.selectedScriptId).toBeNull()
  })

  it('reports upload failures and keeps the existing library', async () => {
    mocks.invoke.mockRejectedValue({ kind: 'invalidInput', message: '入口链接不在允许域名内' })
    const store = useScriptsStore()
    await expect(
      store.uploadScript('坏脚本', 'https://other.example/list', ['example.com'], 'C:/tmp/plan.js'),
    ).resolves.toBe(false)
    expect(store.library.scripts).toEqual([])
    expect(store.error).toBe('入口链接不在允许域名内')
    expect(useUiStore().toast?.tone).toBe('error')
  })
})
