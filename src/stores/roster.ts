import { defineStore } from 'pinia'
import { ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { open } from '@tauri-apps/plugin-dialog'
import type {
  CollageLayoutConfig,
  RosterBook,
  RosterGenerateInput,
  RosterGenerateResult,
  RoleItem,
} from '@/lib/types'
import { normalizeCompositeError } from '@/lib/types'
import { useCompositeStore } from '@/stores/composite'
import { useUiStore } from '@/stores/ui'

// 与 crates/core/src/roster.rs 中的 DEFAULT_PREFIX / DEFAULT_SUFFIX 保持一致
export const ROSTER_DEFAULT_PREFIX = 'Asia|Female|level 8|'
export const ROSTER_DEFAULT_SUFFIX = '+ Random 4 stars | The novice pool has not been moved'

export const DEFAULT_COLLAGE_LAYOUT: CollageLayoutConfig = {
  mode: 'wrap',
  columns: 2,
  width: 1200,
  height: 1200,
  gap: 4,
  padding: 0,
  fit: 'stretch',
}

const IMAGE_FILTER = [{ name: '图片', extensions: ['png', 'jpg', 'jpeg', 'webp', 'bmp'] }]

export type RosterSaveState = 'idle' | 'saving' | 'saved' | 'error'

interface GeneratedBase {
  text: string
  prefix: string
  suffix: string
  roles: RoleItem[]
}

export const useRosterStore = defineStore('roster', () => {
  const prefix = ref(ROSTER_DEFAULT_PREFIX)
  const suffix = ref(ROSTER_DEFAULT_SUFFIX)
  const roles = ref<RoleItem[]>([])
  const loaded = ref(false)
  const loading = ref(false)
  const saveState = ref<RosterSaveState>('idle')

  const layout = ref<CollageLayoutConfig>({ ...DEFAULT_COLLAGE_LAYOUT })

  const inputText = ref('')
  const result = ref<RosterGenerateResult | null>(null)
  const generating = ref(false)
  const error = ref<string | null>(null)
  const copied = ref(false)

  let generatedBase: GeneratedBase | null = null
  let requestSeq = 0
  let saveTimer: ReturnType<typeof setTimeout> | null = null

  function snapshot(): RosterBook {
    return {
      prefix: prefix.value,
      suffix: suffix.value,
      roles: roles.value.map((r) => ({ ...r })),
    }
  }

  function cloneBase(base: GeneratedBase): GeneratedBase {
    return {
      text: base.text,
      prefix: base.prefix,
      suffix: base.suffix,
      roles: base.roles.map((r) => ({ ...r })),
    }
  }

  async function load(force = false) {
    if ((loaded.value && !force) || loading.value) return
    loading.value = true
    try {
      const book = await invoke<RosterBook>('load_roster')
      prefix.value = book.prefix
      suffix.value = book.suffix
      roles.value = book.roles
      loaded.value = true
      saveState.value = 'saved'
    } catch (e) {
      const msg = normalizeCompositeError(e).message
      error.value = msg
      useUiStore().notify(`读取角色库失败：${msg}`, 'error')
    } finally {
      loading.value = false
    }
  }

  async function persist() {
    if (!loaded.value) return
    saveState.value = 'saving'
    try {
      await invoke('save_roster', { book: snapshot() })
      saveState.value = 'saved'
    } catch (e) {
      saveState.value = 'error'
      useUiStore().notify(`保存角色库失败：${normalizeCompositeError(e).message}`, 'error')
    }
  }

  /** 输入框编辑时防抖保存 */
  function schedulePersist(delay = 400) {
    if (!loaded.value) return
    saveState.value = 'saving'
    if (saveTimer) clearTimeout(saveTimer)
    saveTimer = setTimeout(() => {
      saveTimer = null
      void persist()
    }, delay)
  }

  /** 失焦或生成前立即落盘 */
  function flushPersist() {
    if (!loaded.value) return
    if (saveTimer) {
      clearTimeout(saveTimer)
      saveTimer = null
      void persist()
    }
  }

  async function addRole(): Promise<RoleItem> {
    const role: RoleItem = {
      id: crypto.randomUUID(),
      chinese: '',
      english: '',
      photo: null,
    }
    roles.value.push(role)
    await persist()
    return role
  }

  async function removeRole(id: string) {
    const index = roles.value.findIndex((r) => r.id === id)
    if (index < 0) return
    const [removed] = roles.value.splice(index, 1)
    if (removed.photo) {
      void invoke('remove_roster_photo', { path: removed.photo }).catch(() => {})
    }
    await persist()
  }

  async function setPhoto(id: string, sourcePath: string): Promise<boolean> {
    const ui = useUiStore()
    const role = roles.value.find((r) => r.id === id)
    if (!role) return false
    try {
      const newPath = await invoke<string>('import_roster_photo', { sourcePath })
      const old = role.photo
      role.photo = newPath
      await persist()
      if (old && old !== newPath) {
        void invoke('remove_roster_photo', { path: old }).catch(() => {})
      }
      ui.notify(role.chinese ? `已更新「${role.chinese}」的照片` : '照片已上传', 'success')
      return true
    } catch (e) {
      ui.notify(`上传照片失败：${normalizeCompositeError(e).message}`, 'error')
      return false
    }
  }

  async function pickPhoto(id: string): Promise<boolean> {
    try {
      const selected = await open({ multiple: false, title: '选择角色照片', filters: IMAGE_FILTER })
      if (!selected || Array.isArray(selected)) return false
      return await setPhoto(id, selected)
    } catch (e) {
      useUiStore().notify(`选择照片失败：${normalizeCompositeError(e).message}`, 'error')
      return false
    }
  }

  /** 把透明底拼图交给合成引擎：背景、水印与输出设置都在同一个结果上生效 */
  function syncComposite(res: RosterGenerateResult) {
    const composite = useCompositeStore()
    composite.outputSize = { width: res.width, height: res.height }
    composite.config.layout = {
      columns: 1,
      gap: 0,
      padding: 0,
      fit: 'stretch',
      cellSize: { width: res.width, height: res.height },
    }
    composite.config.inputs = [res.imagePath]
  }

  async function runGenerate(base: GeneratedBase, commitBase: boolean): Promise<void> {
    const seq = ++requestSeq
    generating.value = true
    error.value = null
    try {
      const input: RosterGenerateInput = {
        ...cloneBase(base),
        layout: { ...layout.value },
      }
      const res = await invoke<RosterGenerateResult>('generate_roster', { input })
      if (seq !== requestSeq) return
      result.value = res
      if (commitBase) generatedBase = cloneBase(base)
      syncComposite(res)
    } catch (e) {
      if (seq !== requestSeq) return
      const msg = normalizeCompositeError(e).message
      error.value = msg
      useUiStore().notify(`${commitBase ? '生成' : '更新'}失败：${msg}`, 'error')
    } finally {
      if (seq === requestSeq) generating.value = false
    }
  }

  async function generate() {
    if (generating.value) return
    if (!inputText.value.trim()) {
      error.value = '请输入中文名称（用 + 或逗号分隔）'
      useUiStore().notify(error.value, 'error')
      return
    }
    flushPersist()
    await runGenerate(
      {
        text: inputText.value,
        prefix: prefix.value,
        suffix: suffix.value,
        roles: roles.value,
      },
      true,
    )
  }

  /** 布局调整后，基于上一次生成的名单与角色重绘预览 */
  async function refreshCollage() {
    if (!generatedBase || generating.value) return
    await runGenerate(generatedBase, false)
  }

  async function copyEnglish() {
    const text = result.value?.english
    if (!text) return
    const ui = useUiStore()
    try {
      await navigator.clipboard.writeText(text)
    } catch {
      const ta = document.createElement('textarea')
      ta.value = text
      document.body.appendChild(ta)
      ta.select()
      document.execCommand('copy')
      document.body.removeChild(ta)
    }
    copied.value = true
    ui.notify('已复制英文结果', 'success')
    setTimeout(() => {
      copied.value = false
    }, 1500)
  }

  function resetDefaults() {
    prefix.value = ROSTER_DEFAULT_PREFIX
    suffix.value = ROSTER_DEFAULT_SUFFIX
    void persist()
  }

  return {
    prefix,
    suffix,
    roles,
    loaded,
    loading,
    saveState,
    layout,
    inputText,
    result,
    generating,
    error,
    copied,
    load,
    persist,
    schedulePersist,
    flushPersist,
    addRole,
    removeRole,
    setPhoto,
    pickPhoto,
    generate,
    refreshCollage,
    copyEnglish,
    resetDefaults,
  }
})
