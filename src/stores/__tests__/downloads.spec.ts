import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'

const mocks = vi.hoisted(() => {
  const channels: Array<{ onmessage: ((event: unknown) => void) | null }> = []
  class MockChannel {
    onmessage: ((event: unknown) => void) | null = null
    constructor() {
      channels.push(this)
    }
  }
  return { invoke: vi.fn(), channels, MockChannel }
})

vi.mock('@tauri-apps/api/core', () => ({
  invoke: mocks.invoke,
  Channel: mocks.MockChannel,
}))

import type {
  DownloadEvent,
  DownloadSummary,
  ImageDownloadPayload,
  PreparedDownloadPayload,
} from '@/lib/types'
import { useDownloadsStore } from '../downloads'
import { useUiStore } from '../ui'

const payload: ImageDownloadPayload = {
  schemaVersion: 1,
  title: '角色列表',
  notes: '共两个组',
  groups: [
    {
      name: '玛微卡',
      images: [{ url: 'https://example.com/a.png', fileName: 'a.png', headers: null }],
    },
    {
      name: '胡桃',
      images: [{ url: 'https://example.com/b.png', fileName: 'b.png', headers: null }],
    },
  ],
}

const prepared: PreparedDownloadPayload = { id: 'p1', payload }

function emit(channel: { onmessage: ((event: unknown) => void) | null }, event: DownloadEvent) {
  channel.onmessage?.(event)
}

beforeEach(() => {
  setActivePinia(createPinia())
  mocks.invoke.mockReset()
  mocks.channels.length = 0
})

describe('downloads store', () => {
  it('loads the current source folder', async () => {
    mocks.invoke.mockImplementation(async (command: string) => {
      if (command === 'resolve_roster_source_dir') return 'C:/source'
      throw new Error(`unexpected command ${command}`)
    })
    const store = useDownloadsStore()
    await store.load()
    expect(store.sourceRoot).toBe('C:/source')
    expect(store.sourceRootError).toBeNull()
    expect(store.loading).toBe(false)
  })

  it('runs a script through a Channel and keeps the returned standard payload', async () => {
    mocks.invoke.mockImplementation(async (command: string, args?: Record<string, unknown>) => {
      if (command === 'resolve_roster_source_dir') return 'C:/source'
      if (command === 'run_script') {
        const channel = args?.onProgress as { onmessage: ((event: unknown) => void) | null }
        emit(channel, { type: 'started', operation: 'parse', totalFiles: 0 })
        emit(channel, { type: 'done', succeeded: 2, skipped: 0, failed: 0, elapsedMs: 10, cancelled: false })
        return prepared
      }
      throw new Error(`unexpected command ${command}`)
    })
    const store = useDownloadsStore()
    await store.load()
    await expect(store.runScript('s1')).resolves.toBe(true)
    expect(store.payload).toEqual(payload)
    expect(store.payloadId).toBe('p1')
    expect(store.payloadScriptId).toBe('s1')
    expect(store.selectedScriptId).toBe('s1')
    expect(store.activeJobId).toBeNull()
    expect(store.activeOperation).toBeNull()
    const runCall = mocks.invoke.mock.calls.find(([command]) => command === 'run_script')
    expect(runCall?.[1]).toMatchObject({ scriptId: 's1', jobId: expect.any(String) })
  })

  it('reports script failures and leaves no active job', async () => {
    mocks.invoke.mockImplementation(async (command: string) => {
      if (command === 'resolve_roster_source_dir') return 'C:/source'
      if (command === 'run_script') {
        throw { kind: 'scriptFailed', message: '返回结构不符合约定' }
      }
      throw new Error(`unexpected command ${command}`)
    })
    const store = useDownloadsStore()
    await store.load()
    await expect(store.runScript('s1')).resolves.toBe(false)
    expect(store.payload).toBeNull()
    expect(store.error).toBe('返回结构不符合约定')
    expect(useUiStore().toast?.tone).toBe('error')
    expect(store.activeJobId).toBeNull()
  })

  it('checks target folders and starts a download with progress events', async () => {
    const summary: DownloadSummary = { succeeded: 1, skipped: 0, failed: 1, elapsedMs: 25, cancelled: false }
    mocks.invoke.mockImplementation(async (command: string, args?: Record<string, unknown>) => {
      if (command === 'resolve_roster_source_dir') return 'C:/source'
      if (command === 'check_download_target') return { missingFolders: [], conflicts: ['胡桃/b.png'] }
      if (command === 'start_download') {
        const channel = args?.onProgress as { onmessage: ((event: unknown) => void) | null }
        emit(channel, { type: 'started', operation: 'download', totalFiles: 2 })
        emit(channel, { type: 'file', groupName: '玛微卡', fileName: 'a.png', outcome: 'succeeded', message: null })
        emit(channel, { type: 'file', groupName: '胡桃', fileName: 'b.png', outcome: 'failed', message: 'HTTP 404' })
        emit(channel, { type: 'done', succeeded: 1, skipped: 0, failed: 1, elapsedMs: 25, cancelled: false })
        return summary
      }
      throw new Error(`unexpected command ${command}`)
    })
    const store = useDownloadsStore()
    await store.load()
    store.payload = payload
    store.payloadId = 'p1'
    store.payloadScriptId = 's1'
    await expect(
      store.checkTarget('p1', ['玛微卡', '胡桃'], ['原神', '角色']),
    ).resolves.toEqual({ missingFolders: [], conflicts: ['胡桃/b.png'] })
    await expect(
      store.startDownload('p1', ['玛微卡', '胡桃'], ['原神', '角色'], false),
    ).resolves.toEqual(summary)
    expect(store.lastSummary).toEqual(summary)
    expect(store.lastResultScriptId).toBe('s1')
    expect(store.succeeded).toBe(1)
    expect(store.failed).toBe(1)
    expect(store.fileResults).toHaveLength(2)
    expect(store.fileResults[0].groupName).toBe('玛微卡')
    expect(store.activeJobId).toBeNull()
    const startCall = mocks.invoke.mock.calls.find(([command]) => command === 'start_download')
    expect(startCall?.[1]).toMatchObject({
      payloadId: 'p1',
      destinationSegments: ['原神', '角色'],
      groupNames: ['玛微卡', '胡桃'],
      overwrite: false,
    })
  })

  it('cancels the active job by its id', async () => {
    let finish!: (value: DownloadSummary) => void
    const pending = new Promise<DownloadSummary>((resolve) => {
      finish = resolve
    })
    mocks.invoke.mockImplementation(async (command: string) => {
      if (command === 'resolve_roster_source_dir') return 'C:/source'
      if (command === 'start_download') return pending
      if (command === 'cancel_download') return undefined
      throw new Error(`unexpected command ${command}`)
    })
    const store = useDownloadsStore()
    await store.load()
    store.payload = payload
    store.payloadId = 'p1'
    store.payloadScriptId = 's1'
    const running = store.startDownload('p1', ['玛微卡'], ['原神', '角色'], false)
    await Promise.resolve()
    expect(store.activeOperation).toBe('download')
    const jobId = store.activeJobId
    await store.cancelActive()
    expect(mocks.invoke).toHaveBeenCalledWith('cancel_download', { jobId })
    const summary: DownloadSummary = { succeeded: 0, skipped: 0, failed: 0, elapsedMs: 5, cancelled: true }
    finish(summary)
    await expect(running).resolves.toEqual(summary)
    expect(store.lastSummary?.cancelled).toBe(true)
    expect(store.activeJobId).toBeNull()
  })

  it('clears payloads and forgets deleted scripts', () => {
    const store = useDownloadsStore()
    store.payload = payload
    store.payloadId = 'p1'
    store.payloadScriptId = 's1'
    store.selectedScriptId = 's1'
    store.clearPayload()
    expect(store.payload).toBeNull()
    expect(store.payloadId).toBeNull()
    expect(store.payloadScriptId).toBeNull()
    expect(store.selectedScriptId).toBe('s1')

    store.payload = payload
    store.payloadId = 'p1'
    store.payloadScriptId = 's1'
    store.forgetScript('s1')
    expect(store.payload).toBeNull()
    expect(store.selectedScriptId).toBeNull()
  })

  it('passes folder commands through the configured source override', async () => {
    mocks.invoke.mockImplementation(async (command: string) => {
      if (command === 'resolve_roster_source_dir') return 'C:/source'
      if (command === 'list_source_folders') return [{ name: '原神', segments: ['原神'] }]
      if (command === 'create_source_folder') return { name: '角色', segments: ['原神', '角色'] }
      throw new Error(`unexpected command ${command}`)
    })
    const store = useDownloadsStore()
    await store.load()
    useUiStore().setRosterSourceDir('D:/自定义来源')
    await expect(store.listSourceFolders(['原神'])).resolves.toHaveLength(1)
    expect(mocks.invoke).toHaveBeenLastCalledWith('list_source_folders', {
      configuredDir: 'D:/自定义来源',
      parentSegments: ['原神'],
    })
    await store.createSourceFolder(['原神'], '角色')
    expect(mocks.invoke).toHaveBeenLastCalledWith('create_source_folder', {
      configuredDir: 'D:/自定义来源',
      parentSegments: ['原神'],
      name: '角色',
    })
  })
})
