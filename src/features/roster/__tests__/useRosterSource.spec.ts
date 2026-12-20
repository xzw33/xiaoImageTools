import { beforeEach, describe, expect, it, vi } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import { open } from '@tauri-apps/plugin-dialog'
import type { RosterSourceImage } from '@/lib/types'
import {
  buildRosterSourceTree,
  chooseRosterSourceDir,
  collectRosterSourceGroups,
  filterRosterSourceGroups,
  folderKey,
  listRosterSourceImages,
  resolveRosterSourceDir,
  visibleRosterSourceFolders,
} from '../useRosterSource'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: vi.fn() }))

const mockedInvoke = vi.mocked(invoke)
const mockedOpen = vi.mocked(open)

function image(folderSegments: string[], fileName: string): RosterSourceImage {
  return {
    path: ['C:/source', ...folderSegments, fileName].join('/'),
    fileName,
    folderSegments,
    thumbnailPath: `C:/cache/${[...folderSegments, fileName].join('-')}.jpg`,
  }
}

const images = [
  image([], 'root.png'),
  image(['Genshin', 'Mavuika'], 'b.png'),
  image(['Genshin', 'Mavuika'], 'a.png'),
  image(['Genshin', 'Hutao'], 'c.jpg'),
]

beforeEach(() => {
  mockedInvoke.mockReset()
  mockedOpen.mockReset()
})

describe('roster source folder tree', () => {
  it('builds nested folders, direct images and subtree counts', () => {
    const tree = buildRosterSourceTree(images)
    expect(tree.totalCount).toBe(4)
    expect(tree.images.map((item) => item.fileName)).toEqual(['root.png'])
    expect(tree.folders.map((folder) => folder.name)).toEqual(['Genshin'])

    const genshin = tree.folders[0]
    expect(genshin.totalCount).toBe(3)
    expect(genshin.children.map((folder) => folder.name)).toEqual(['Hutao', 'Mavuika'])
    const mavuika = genshin.children.find((folder) => folder.name === 'Mavuika')
    expect(mavuika?.totalCount).toBe(2)
    expect(mavuika?.segments).toEqual(['Genshin', 'Mavuika'])
    expect(mavuika?.images.map((item) => item.fileName)).toEqual(['a.png', 'b.png'])
  })

  it('collects root and folder subtrees as folder-labelled groups', () => {
    const tree = buildRosterSourceTree(images)
    expect(collectRosterSourceGroups(tree, null).map((group) => group.label)).toEqual([
      '根目录',
      'Genshin / Hutao',
      'Genshin / Mavuika',
    ])
    expect(
      collectRosterSourceGroups(tree, ['Genshin']).map((group) => group.label),
    ).toEqual(['Genshin / Hutao', 'Genshin / Mavuika'])

    const mavuika = collectRosterSourceGroups(tree, ['Genshin', 'Mavuika'])
    expect(mavuika).toHaveLength(1)
    expect(mavuika[0].images.map((item) => item.fileName)).toEqual(['a.png', 'b.png'])
    expect(collectRosterSourceGroups(tree, ['missing'])).toEqual([])
  })

  it('filters the selected subtree by file name or folder path', () => {
    const tree = buildRosterSourceTree(images)
    const all = collectRosterSourceGroups(tree, null)
    expect(filterRosterSourceGroups(all, 'A.PNG')[0].images.map((item) => item.fileName)).toEqual([
      'a.png',
    ])
    const byFolder = filterRosterSourceGroups(all, 'hutao')
    expect(byFolder).toHaveLength(1)
    expect(byFolder[0].segments).toEqual(['Genshin', 'Hutao'])
    expect(filterRosterSourceGroups(all, '  ')).toBe(all)
    expect(filterRosterSourceGroups(all, 'missing')).toEqual([])

    const mavuika = collectRosterSourceGroups(tree, ['Genshin', 'Mavuika'])
    expect(filterRosterSourceGroups(mavuika, 'hutao')).toEqual([])
  })

  it('flattens only expanded tree branches for rendering', () => {
    const tree = buildRosterSourceTree(images)
    expect(visibleRosterSourceFolders(tree, new Set()).map((row) => row.folder.name)).toEqual([
      'Genshin',
    ])
    const expanded = new Set([folderKey(['Genshin'])])
    expect(
      visibleRosterSourceFolders(tree, expanded).map((row) => [row.folder.name, row.depth]),
    ).toEqual([
      ['Genshin', 0],
      ['Hutao', 1],
      ['Mavuika', 1],
    ])
  })
})

describe('roster source commands', () => {
  it('forwards the configured directory to the backend', async () => {
    mockedInvoke.mockResolvedValueOnce('C:/source')
    await expect(resolveRosterSourceDir('C:/source')).resolves.toBe('C:/source')
    expect(mockedInvoke).toHaveBeenLastCalledWith('resolve_roster_source_dir', {
      configuredDir: 'C:/source',
    })

    const listing = { dir: 'C:/source', images, skipped: 0 }
    mockedInvoke.mockResolvedValueOnce(listing)
    await expect(listRosterSourceImages(null)).resolves.toEqual(listing)
    expect(mockedInvoke).toHaveBeenLastCalledWith('list_roster_source_images', {
      configuredDir: null,
    })
  })

  it('returns the selected folder from the native directory dialog', async () => {
    mockedOpen.mockResolvedValueOnce('C:/角色图片')
    await expect(chooseRosterSourceDir()).resolves.toBe('C:/角色图片')
    expect(mockedOpen).toHaveBeenCalledWith({
      directory: true,
      multiple: false,
      title: '选择角色图片来源文件夹',
    })
    mockedOpen.mockResolvedValueOnce(null)
    await expect(chooseRosterSourceDir()).resolves.toBeNull()
  })
})
