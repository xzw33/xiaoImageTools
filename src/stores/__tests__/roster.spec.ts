import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { invoke } from '@tauri-apps/api/core'
import { ROSTER_DEFAULT_PREFIX, ROSTER_DEFAULT_SUFFIX, useRosterStore } from '../roster'
import type { RosterGenerateResult } from '@/lib/types'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: vi.fn(), save: vi.fn() }))

const mockedInvoke = vi.mocked(invoke)

beforeEach(() => {
  setActivePinia(createPinia())
  mockedInvoke.mockReset()
})

describe('roster store', () => {
  it('loads book from backend and marks saved', async () => {
    mockedInvoke.mockResolvedValueOnce({
      prefix: 'P|',
      suffix: '|S',
      roles: [{ id: 'r1', chinese: '菲比', english: 'Phoebe', photo: null }],
    })
    const store = useRosterStore()
    await store.load()
    expect(store.loaded).toBe(true)
    expect(store.prefix).toBe('P|')
    expect(store.suffix).toBe('|S')
    expect(store.roles).toEqual([{ id: 'r1', chinese: '菲比', english: 'Phoebe', photo: null }])
    expect(store.saveState).toBe('saved')
    expect(mockedInvoke).toHaveBeenCalledWith('load_roster')
  })

  it('adds and removes roles with persistence and photo cleanup', async () => {
    mockedInvoke.mockResolvedValueOnce({ prefix: ROSTER_DEFAULT_PREFIX, suffix: ROSTER_DEFAULT_SUFFIX, roles: [] })
    const store = useRosterStore()
    await store.load()
    mockedInvoke.mockResolvedValue(undefined)

    const role = await store.addRole()
    expect(store.roles).toHaveLength(1)
    expect(role.chinese).toBe('')
    expect(mockedInvoke).toHaveBeenCalledWith('save_roster', {
      book: { prefix: ROSTER_DEFAULT_PREFIX, suffix: ROSTER_DEFAULT_SUFFIX, roles: store.roles },
    })

    store.roles[0].photo = 'C:/data/roster-photos/a.jpg'
    await store.removeRole(role.id)
    expect(store.roles).toEqual([])
    expect(mockedInvoke).toHaveBeenCalledWith('remove_roster_photo', { path: 'C:/data/roster-photos/a.jpg' })
    expect(mockedInvoke).toHaveBeenCalledWith('save_roster', expect.anything())
  })

  it('imports a new photo and removes the replaced one', async () => {
    mockedInvoke.mockResolvedValueOnce({
      prefix: ROSTER_DEFAULT_PREFIX,
      suffix: ROSTER_DEFAULT_SUFFIX,
      roles: [{ id: 'r1', chinese: '菲比', english: 'Phoebe', photo: 'C:/old.jpg' }],
    })
    const store = useRosterStore()
    await store.load()
    mockedInvoke.mockImplementation(async (cmd: string) => {
      if (cmd === 'import_roster_photo') return 'C:/new.jpg'
      return undefined
    })

    await store.setPhoto('r1', 'C:/source.png')
    expect(store.roles[0].photo).toBe('C:/new.jpg')
    expect(mockedInvoke).toHaveBeenCalledWith('import_roster_photo', { sourcePath: 'C:/source.png' })
    expect(mockedInvoke).toHaveBeenCalledWith('remove_roster_photo', { path: 'C:/old.jpg' })
    expect(mockedInvoke).toHaveBeenCalledWith('save_roster', expect.anything())
  })

  it('validates empty input and stores generation result', async () => {
    mockedInvoke.mockResolvedValueOnce({ prefix: ROSTER_DEFAULT_PREFIX, suffix: ROSTER_DEFAULT_SUFFIX, roles: [] })
    const store = useRosterStore()
    await store.load()
    mockedInvoke.mockClear()

    await store.generate()
    expect(store.result).toBeNull()
    expect(store.error).toContain('请输入中文名称')
    expect(mockedInvoke).not.toHaveBeenCalledWith('generate_roster', expect.anything())

    const result: RosterGenerateResult = {
      english: 'P|Phoebe+未知|S',
      imagePath: 'C:/tmp/out.jpg',
      width: 1200,
      height: 1200,
      elapsedMs: 42,
      matched: 1,
      total: 2,
      unknownNames: ['未知角色'],
    }
    mockedInvoke.mockResolvedValueOnce(result)
    store.inputText = '菲比+未知角色'
    store.prefix = 'P|'
    store.suffix = '|S'
    await store.generate()
    expect(store.error).toBeNull()
    expect(store.result).toEqual(result)
    expect(mockedInvoke).toHaveBeenCalledWith('generate_roster', {
      input: {
        text: '菲比+未知角色',
        prefix: 'P|',
        suffix: '|S',
        roles: [],
      },
    })
  })

  it('handles generation errors and resets defaults', async () => {
    mockedInvoke.mockResolvedValueOnce({ prefix: ROSTER_DEFAULT_PREFIX, suffix: ROSTER_DEFAULT_SUFFIX, roles: [] })
    const store = useRosterStore()
    await store.load()
    mockedInvoke.mockClear()
    mockedInvoke.mockRejectedValueOnce({ kind: 'invalidInput', message: '请输入中文名称' })

    store.inputText = '菲比'
    await store.generate()
    expect(store.result).toBeNull()
    expect(store.error).toBe('请输入中文名称')

    mockedInvoke.mockResolvedValue(undefined)
    store.prefix = 'custom'
    store.suffix = 'custom'
    store.resetDefaults()
    expect(store.prefix).toBe(ROSTER_DEFAULT_PREFIX)
    expect(store.suffix).toBe(ROSTER_DEFAULT_SUFFIX)
    expect(mockedInvoke).toHaveBeenCalledWith('save_roster', expect.anything())
  })
})
