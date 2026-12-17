import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'

const { invokeMock } = vi.hoisted(() => ({ invokeMock: vi.fn().mockResolvedValue(undefined) }))
vi.mock('@tauri-apps/api/core', () => ({ invoke: invokeMock }))

import { useUiStore } from '../ui'

beforeEach(() => {
  setActivePinia(createPinia())
  invokeMock.mockClear()
  const dataset: Record<string, string | undefined> = {}
  vi.stubGlobal('document', { documentElement: { dataset } })
  vi.stubGlobal('localStorage', { getItem: () => null, setItem: vi.fn() })
})

afterEach(() => {
  vi.unstubAllGlobals()
})

describe('ui store theme sync', () => {
  it('applies saved theme to DOM and native window', () => {
    const ui = useUiStore()
    ui.applyTheme()
    expect(document.documentElement.dataset.theme).toBe('dark')
    expect(invokeMock).toHaveBeenCalledWith('sync_window_chrome', { theme: 'dark' })
  })

  it('switches between light and dark on both DOM and native window', () => {
    const ui = useUiStore()
    ui.applyTheme()
    invokeMock.mockClear()

    ui.toggleTheme()
    expect(ui.theme).toBe('light')
    expect(document.documentElement.dataset.theme).toBe('light')
    expect(invokeMock).toHaveBeenCalledTimes(1)
    expect(invokeMock).toHaveBeenLastCalledWith('sync_window_chrome', { theme: 'light' })

    ui.setTheme('dark')
    expect(document.documentElement.dataset.theme).toBe('dark')
    expect(invokeMock).toHaveBeenLastCalledWith('sync_window_chrome', { theme: 'dark' })
  })
})