import { invoke } from '@tauri-apps/api/core'
import { open } from '@tauri-apps/plugin-dialog'
import type { RosterSourceImage, RosterSourceListing } from '@/lib/types'

export interface RosterSourceFolder {
  name: string
  segments: string[]
  children: RosterSourceFolder[]
  images: RosterSourceImage[]
  totalCount: number
}

export interface RosterSourceTree {
  images: RosterSourceImage[]
  folders: RosterSourceFolder[]
  totalCount: number
}

export interface RosterSourceGroup {
  segments: string[]
  label: string
  images: RosterSourceImage[]
}

export interface VisibleRosterSourceFolder {
  folder: RosterSourceFolder
  depth: number
}

export function folderKey(segments: string[]): string {
  return segments.join('\u0000')
}

function compareNames(a: string, b: string): number {
  return a.localeCompare(b, 'zh-CN', { numeric: true, sensitivity: 'base' })
}

function sortImages(images: RosterSourceImage[]) {
  images.sort((a, b) => compareNames(a.fileName, b.fileName))
}

function sortFolder(folder: RosterSourceFolder) {
  folder.children.sort((a, b) => compareNames(a.name, b.name))
  sortImages(folder.images)
  folder.children.forEach(sortFolder)
}

/** 把后端返回的扁平图片列表按 folderSegments 构造成多级文件夹树。 */
export function buildRosterSourceTree(images: RosterSourceImage[]): RosterSourceTree {
  const root: RosterSourceTree = { images: [], folders: [], totalCount: images.length }
  const folders = new Map<string, RosterSourceFolder>()

  for (const image of images) {
    let siblings = root.folders
    let folder: RosterSourceFolder | null = null
    for (let i = 0; i < image.folderSegments.length; i += 1) {
      const segments = image.folderSegments.slice(0, i + 1)
      const key = folderKey(segments)
      let next = folders.get(key)
      if (!next) {
        next = {
          name: image.folderSegments[i],
          segments,
          children: [],
          images: [],
          totalCount: 0,
        }
        folders.set(key, next)
        siblings.push(next)
      }
      next.totalCount += 1
      folder = next
      siblings = next.children
    }
    if (folder) folder.images.push(image)
    else root.images.push(image)
  }

  sortImages(root.images)
  root.folders.sort((a, b) => compareNames(a.name, b.name))
  root.folders.forEach(sortFolder)
  return root
}

function findFolder(
  folders: RosterSourceFolder[],
  segments: string[],
): RosterSourceFolder | null {
  let current: RosterSourceFolder | null = null
  let siblings = folders
  for (const segment of segments) {
    current = siblings.find((folder) => folder.name === segment) ?? null
    if (!current) return null
    siblings = current.children
  }
  return current
}

function appendFolderGroups(folder: RosterSourceFolder, groups: RosterSourceGroup[]) {
  if (folder.images.length > 0) {
    groups.push({
      segments: folder.segments,
      label: folder.segments.join(' / '),
      images: folder.images,
    })
  }
  folder.children.forEach((child) => appendFolderGroups(child, groups))
}

/** 选择根节点（null）或某个文件夹时，返回该子树按文件夹分组的图片。 */
export function collectRosterSourceGroups(
  tree: RosterSourceTree,
  selectedSegments: string[] | null,
): RosterSourceGroup[] {
  const groups: RosterSourceGroup[] = []
  if (selectedSegments === null) {
    if (tree.images.length > 0) {
      groups.push({ segments: [], label: '根目录', images: tree.images })
    }
    tree.folders.forEach((folder) => appendFolderGroups(folder, groups))
    return groups
  }

  const selected = findFolder(tree.folders, selectedSegments)
  if (!selected) return []
  appendFolderGroups(selected, groups)
  return groups
}

/** 只保留文件名或相对文件夹路径包含关键字的图片，并保留原有文件夹分组。 */
export function filterRosterSourceGroups(
  groups: RosterSourceGroup[],
  query: string,
): RosterSourceGroup[] {
  const keyword = query.trim().toLowerCase()
  if (!keyword) return groups
  return groups
    .map((group) => {
      const folderText = group.segments.join('/').toLowerCase()
      return {
        ...group,
        images: group.images.filter(
          (image) =>
            image.fileName.toLowerCase().includes(keyword) || folderText.includes(keyword),
        ),
      }
    })
    .filter((group) => group.images.length > 0)
}

/** 按展开状态把文件夹树展平成可渲染的行。 */
export function visibleRosterSourceFolders(
  tree: RosterSourceTree,
  expandedKeys: ReadonlySet<string>,
): VisibleRosterSourceFolder[] {
  const rows: VisibleRosterSourceFolder[] = []
  const walk = (folders: RosterSourceFolder[], depth: number) => {
    for (const folder of folders) {
      rows.push({ folder, depth })
      if (expandedKeys.has(folderKey(folder.segments))) walk(folder.children, depth + 1)
    }
  }
  walk(tree.folders, 0)
  return rows
}

export async function chooseRosterSourceDir(): Promise<string | null> {
  const selected = await open({
    directory: true,
    multiple: false,
    title: '选择角色图片来源文件夹',
  })
  if (!selected || Array.isArray(selected)) return null
  return selected
}

export function resolveRosterSourceDir(configuredDir: string | null): Promise<string> {
  return invoke<string>('resolve_roster_source_dir', { configuredDir })
}

export function listRosterSourceImages(configuredDir: string | null): Promise<RosterSourceListing> {
  return invoke<RosterSourceListing>('list_roster_source_images', { configuredDir })
}
