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
  vi.stubGlobal('localStorage', { getItem: () => null, setItem: vi.fn(), removeItem: vi.fn() })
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

  it('persists and syncs close-to-tray preference', () => {
    const ui = useUiStore()
    expect(ui.closeToTray).toBe(true)

    ui.syncCloseBehavior()
    expect(invokeMock).toHaveBeenLastCalledWith('set_close_behavior', { closeToTray: true })

    ui.setCloseToTray(false)
    expect(ui.closeToTray).toBe(false)
    expect(localStorage.setItem).toHaveBeenCalledWith('xiaotools.closeToTray', 'false')
    expect(invokeMock).toHaveBeenLastCalledWith('set_close_behavior', { closeToTray: false })

    ui.setCloseToTray(true)
    expect(ui.closeToTray).toBe(true)
    expect(invokeMock).toHaveBeenLastCalledWith('set_close_behavior', { closeToTray: true })
  })

  it('persists the roster source override and restores the default', () => {
    const ui = useUiStore()
    expect(ui.rosterSourceDir).toBeNull()

    ui.setRosterSourceDir('C:/角色图片')
    expect(ui.rosterSourceDir).toBe('C:/角色图片')
    expect(localStorage.setItem).toHaveBeenCalledWith('xiaotools.rosterSourceDir', 'C:/角色图片')

    ui.setRosterSourceDir(null)
    expect(ui.rosterSourceDir).toBeNull()
    expect(localStorage.removeItem).toHaveBeenCalledWith('xiaotools.rosterSourceDir')
  })

  it('loads a saved roster source override', () => {
    vi.stubGlobal('localStorage', {
      getItem: (key: string) => (key === 'xiaotools.rosterSourceDir' ? 'D:/角色图片' : null),
      setItem: vi.fn(),
      removeItem: vi.fn(),
    })
    setActivePinia(createPinia())
    const ui = useUiStore()
    expect(ui.rosterSourceDir).toBe('D:/角色图片')
  })

  it('starts in role studio and routes between views', () => {
    const ui = useUiStore()
    expect(ui.activeView).toBe('roster')

    ui.goTo('history')
    expect(ui.activeView).toBe('history')
    ui.goTo('capture')
    expect(ui.activeView).toBe('capture')
    ui.goTo('roster')
    expect(ui.activeView).toBe('roster')
  })
})
