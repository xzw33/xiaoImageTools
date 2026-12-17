import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import type { Update } from '@tauri-apps/plugin-updater'

const mocks = vi.hoisted(() => ({
  check: vi.fn(),
  relaunch: vi.fn().mockResolvedValue(undefined),
  getVersion: vi.fn().mockResolvedValue('0.2.0'),
}))
vi.mock('@tauri-apps/plugin-updater', () => ({ check: mocks.check }))
vi.mock('@tauri-apps/plugin-process', () => ({ relaunch: mocks.relaunch }))
vi.mock('@tauri-apps/api/app', () => ({ getVersion: mocks.getVersion }))

import { formatBytes, useUpdateStore } from '../update'
import { useUiStore } from '../ui'

function makeUpdate(overrides: Record<string, unknown> = {}) {
  return {
    version: '0.2.1',
    currentVersion: '0.2.0',
    date: '2026-12-17T00:00:00Z',
    body: '修复问题\n新增功能',
    downloadAndInstall: vi.fn(),
    close: vi.fn().mockResolvedValue(undefined),
    ...overrides,
  }
}

beforeEach(() => {
  setActivePinia(createPinia())
  vi.useFakeTimers()
  mocks.check.mockReset()
  mocks.relaunch.mockClear()
  mocks.getVersion.mockResolvedValue('0.2.0')
})

afterEach(() => {
  vi.clearAllTimers()
  vi.useRealTimers()
})

describe('formatBytes', () => {
  it('formats byte sizes', () => {
    expect(formatBytes(0)).toBe('0 B')
    expect(formatBytes(512)).toBe('512 B')
    expect(formatBytes(1536)).toBe('1.5 KB')
    expect(formatBytes(5 * 1024 * 1024)).toBe('5.00 MB')
  })
})

describe('update store check', () => {
  it('reports up-to-date and notifies on manual check', async () => {
    mocks.check.mockResolvedValue(null)
    const store = useUpdateStore()
    await store.checkForUpdates()
    expect(store.currentVersion).toBe('0.2.0')
    expect(store.status).toBe('up-to-date')
    expect(store.dialogOpen).toBe(false)
    expect(store.lastCheckedAt).not.toBeNull()
    expect(useUiStore().toast?.message).toBe('已是最新版本')
  })

  it('opens the dialog when an update is available', async () => {
    const update = makeUpdate()
    mocks.check.mockResolvedValue(update as unknown as Update)
    const store = useUpdateStore()
    await store.checkForUpdates()
    expect(store.status).toBe('available')
    expect(store.dialogOpen).toBe(true)
    expect(store.info).toEqual({
      version: '0.2.1',
      currentVersion: '0.2.0',
      date: '2026-12-17T00:00:00Z',
      body: '修复问题\n新增功能',
    })
    expect(store.percent).toBeNull()
  })

  it('reopens dialog manually after dismiss without rechecking', async () => {
    mocks.check.mockResolvedValue(makeUpdate() as unknown as Update)
    const store = useUpdateStore()
    await store.checkForUpdates()
    store.dismissDialog()
    expect(store.dialogOpen).toBe(false)
    await store.checkForUpdates()
    expect(store.dialogOpen).toBe(true)
    expect(mocks.check).toHaveBeenCalledTimes(1)
  })

  it('shows friendly error when manual check fails', async () => {
    mocks.check.mockRejectedValue(new Error('request failed with status 404'))
    const store = useUpdateStore()
    await store.checkForUpdates()
    expect(store.status).toBe('error')
    expect(store.error).toBe('更新服务暂不可用（404），请稍后再试')
    expect(store.info).toBeNull()
    expect(store.dialogOpen).toBe(false)
    expect(useUiStore().toast?.message).toContain('检查更新失败')
  })

  it('auto check stays silent on failure, and opens dialog on available', async () => {
    mocks.check.mockRejectedValueOnce(new Error('network error'))
    const store = useUpdateStore()
    store.startAutoCheck()
    await vi.advanceTimersByTimeAsync(1900)
    expect(store.status).toBe('idle')
    expect(store.error).toBeNull()
    expect(store.dialogOpen).toBe(false)
    expect(useUiStore().toast).toBeNull()

    // 周期静默检查发现新版本 → 弹窗
    mocks.check.mockResolvedValueOnce(makeUpdate() as unknown as Update)
    await vi.advanceTimersByTimeAsync(2 * 60 * 60 * 1000)
    expect(store.status).toBe('available')
    expect(store.dialogOpen).toBe(true)
  })
})

describe('update store install', () => {
  it('tracks download progress and relaunches after install', async () => {
    const store = useUpdateStore()
    const snapshots: unknown[] = []
    const update = makeUpdate()
    update.downloadAndInstall.mockImplementation(async (onEvent: (e: unknown) => void) => {
      onEvent({ event: 'Started', data: { contentLength: 1000 } })
      onEvent({ event: 'Progress', data: { chunkLength: 400 } })
      snapshots.push({
        status: store.status,
        dl: store.downloadedBytes,
        total: store.totalBytes,
        percent: store.percent,
      })
      onEvent({ event: 'Finished' })
      snapshots.push({ status: store.status })
    })
    mocks.check.mockResolvedValue(update as unknown as Update)

    await store.checkForUpdates()
    await store.installUpdate()

    expect(snapshots[0]).toEqual({
      status: 'downloading',
      dl: 400,
      total: 1000,
      percent: 40,
    })
    expect(snapshots[1]).toEqual({ status: 'installing' })
    expect(store.totalBytes).toBe(1000)
    expect(store.downloadedBytes).toBe(1000)
    expect(store.status).toBe('installing')
    expect(store.error).toBeNull()
    expect(mocks.relaunch).toHaveBeenCalledTimes(1)
  })

  it('shows error and retry state when download/install fails', async () => {
    const store = useUpdateStore()
    const update = makeUpdate()
    update.downloadAndInstall.mockRejectedValue(new Error('signature verification failed'))
    mocks.check.mockResolvedValue(update as unknown as Update)

    await store.checkForUpdates()
    await store.installUpdate()

    expect(store.status).toBe('error')
    expect(store.error).toContain('更新失败')
    expect(store.error).toContain('signature verification failed')
    expect(store.dialogOpen).toBe(true)
    expect(update.close).toHaveBeenCalled()
    expect(mocks.relaunch).not.toHaveBeenCalled()
  })

  it('rechecks first when installing without a pending update', async () => {
    const store = useUpdateStore()
    const update = makeUpdate()
    update.downloadAndInstall.mockResolvedValue(undefined)
    mocks.check.mockResolvedValue(update as unknown as Update)

    store.info = null
    await store.installUpdate()
    expect(mocks.check).toHaveBeenCalledTimes(1)
    expect(update.downloadAndInstall).toHaveBeenCalledTimes(1)
    expect(mocks.relaunch).toHaveBeenCalled()
  })
})
