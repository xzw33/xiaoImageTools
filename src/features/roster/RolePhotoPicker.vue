<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from 'vue'
import { convertFileSrc } from '@tauri-apps/api/core'
import AppIcon from '@/components/AppIcon.vue'
import { normalizeCompositeError } from '@/lib/types'
import type { RoleItem, RosterSourceImage } from '@/lib/types'
import { useRosterStore } from '@/stores/roster'
import { useUiStore } from '@/stores/ui'
import {
  buildRosterSourceTree,
  collectRosterSourceGroups,
  filterRosterSourceGroups,
  folderKey,
  listRosterSourceImages,
  visibleRosterSourceFolders,
} from './useRosterSource'
import type { RosterSourceTree } from './useRosterSource'

const props = defineProps<{ role: RoleItem }>()
const emit = defineEmits<{ close: [] }>()

const store = useRosterStore()
const ui = useUiStore()

const tree = ref<RosterSourceTree | null>(null)
const sourceDir = ref('')
const skipped = ref(0)
const loading = ref(false)
const importing = ref(false)
const error = ref<string | null>(null)
const query = ref('')
const selectedSegments = ref<string[] | null>(null)
const expandedKeys = ref<Set<string>>(new Set())
const selectedImage = ref<RosterSourceImage | null>(null)
const brokenPaths = ref<Set<string>>(new Set())
const searchInput = ref<HTMLInputElement | null>(null)
const closeButton = ref<HTMLButtonElement | null>(null)

let previousFocus: HTMLElement | null = null

const roleLabel = computed(() => {
  const parts = [props.role.chinese.trim(), props.role.english.trim()].filter(Boolean)
  return parts.length > 0 ? parts.join(' · ') : '未命名角色'
})
const sourcePathText = computed(() => sourceDir.value || ui.rosterSourceDir || '使用默认来源目录')
const rootSelected = computed(() => selectedSegments.value === null)
const selectedKey = computed(() =>
  selectedSegments.value === null ? null : folderKey(selectedSegments.value),
)
const visibleFolders = computed(() =>
  tree.value ? visibleRosterSourceFolders(tree.value, expandedKeys.value) : [],
)
const groups = computed(() =>
  tree.value
    ? filterRosterSourceGroups(
        collectRosterSourceGroups(tree.value, selectedSegments.value),
        query.value,
      )
    : [],
)
const totalCount = computed(() => tree.value?.totalCount ?? 0)

async function loadSource() {
  if (loading.value) return
  loading.value = true
  error.value = null
  try {
    const listing = await listRosterSourceImages(ui.rosterSourceDir)
    const nextTree = buildRosterSourceTree(listing.images)
    const firstLoad = tree.value === null
    tree.value = nextTree
    sourceDir.value = listing.dir
    skipped.value = listing.skipped
    brokenPaths.value = new Set()
    if (firstLoad) {
      expandedKeys.value = new Set(nextTree.folders.map((folder) => folderKey(folder.segments)))
    }
    if (
      selectedSegments.value !== null &&
      collectRosterSourceGroups(nextTree, selectedSegments.value).length === 0
    ) {
      selectedSegments.value = null
    }
    const current = selectedImage.value
    if (current && !listing.images.some((image) => image.path === current.path)) {
      selectedImage.value = null
    }
  } catch (e) {
    error.value = normalizeCompositeError(e).message
    tree.value = null
    skipped.value = 0
    selectedSegments.value = null
    selectedImage.value = null
    brokenPaths.value = new Set()
  } finally {
    loading.value = false
  }
}

function isExpanded(segments: string[]) {
  return expandedKeys.value.has(folderKey(segments))
}

function toggleFolder(segments: string[]) {
  if (loading.value || importing.value) return
  const next = new Set(expandedKeys.value)
  const key = folderKey(segments)
  if (next.has(key)) next.delete(key)
  else next.add(key)
  expandedKeys.value = next
}

function isFolderSelected(segments: string[]) {
  return selectedKey.value === folderKey(segments)
}

function selectFolder(segments: string[] | null) {
  if (loading.value || importing.value) return
  selectedSegments.value = segments === null ? null : [...segments]
  selectedImage.value = null
  if (segments) {
    const next = new Set(expandedKeys.value)
    for (let i = 1; i < segments.length; i += 1) {
      next.add(folderKey(segments.slice(0, i)))
    }
    expandedKeys.value = next
  }
}

function clearSearch() {
  query.value = ''
  searchInput.value?.focus()
}

function isBroken(path: string) {
  return brokenPaths.value.has(path)
}

function markBroken(path: string) {
  const next = new Set(brokenPaths.value)
  next.add(path)
  brokenPaths.value = next
  if (selectedImage.value?.path === path) selectedImage.value = null
}

function selectImage(image: RosterSourceImage) {
  if (importing.value || isBroken(image.path)) return
  selectedImage.value = image
}

async function importSelected() {
  const image = selectedImage.value
  if (!image || importing.value) return
  importing.value = true
  try {
    const ok = await store.setPhoto(props.role.id, image.path)
    if (ok) emit('close')
  } finally {
    importing.value = false
  }
}

function confirmImage(image: RosterSourceImage) {
  if (importing.value || isBroken(image.path)) return
  selectedImage.value = image
  void importSelected()
}

async function pickOther() {
  if (importing.value) return
  importing.value = true
  try {
    const ok = await store.pickPhoto(props.role.id)
    if (ok) emit('close')
  } finally {
    importing.value = false
  }
}

function requestClose() {
  if (!importing.value) emit('close')
}

function goToSettings() {
  if (importing.value) return
  emit('close')
  ui.goTo('preferences')
}

function onKeydown(event: KeyboardEvent) {
  if (event.key === 'Escape' && !importing.value) emit('close')
}

onMounted(() => {
  previousFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null
  window.addEventListener('keydown', onKeydown)
  void nextTick(() => closeButton.value?.focus())
  void loadSource().then(() => {
    if (error.value) void nextTick(() => closeButton.value?.focus())
    else void nextTick(() => searchInput.value?.focus())
  })
})

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKeydown)
  previousFocus?.focus()
})
</script>

<template>
  <Teleport to="body">
    <div class="source-picker-backdrop" @click.self="requestClose">
      <section
        class="source-picker-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="source-picker-title"
      >
        <header class="source-picker-head">
          <div>
            <h3 id="source-picker-title">选择角色照片</h3>
            <p>为 <span class="source-picker-target">{{ roleLabel }}</span> 选择图片</p>
          </div>
          <button
            ref="closeButton"
            type="button"
            class="icon-btn sm"
            title="关闭"
            aria-label="关闭图片选择器"
            :disabled="importing"
            @click="requestClose"
          >
            <AppIcon name="x" :size="16" />
          </button>
        </header>

        <div class="source-picker-source" :title="sourcePathText">
          <AppIcon name="folder" :size="14" />
          <span>来源：{{ sourcePathText }}</span>
          <button type="button" class="btn btn-ghost btn-xs" :disabled="importing" @click="goToSettings">
            更改来源
          </button>
        </div>

        <div class="source-picker-toolbar">
          <div class="source-picker-search">
            <AppIcon name="search" :size="14" />
            <input
              ref="searchInput"
              v-model="query"
              type="text"
              placeholder="搜索文件名或文件夹（当前所选目录）"
              aria-label="搜索图片文件名或文件夹"
              :disabled="loading || importing || !tree"
            />
            <button
              v-if="query"
              type="button"
              class="source-picker-search-clear"
              title="清空搜索"
              aria-label="清空搜索"
              :disabled="importing"
              @click="clearSearch"
            >
              <AppIcon name="x" :size="12" />
            </button>
          </div>
          <button
            type="button"
            class="btn btn-secondary btn-sm"
            :disabled="loading || importing"
            @click="loadSource()"
          >
            <AppIcon name="refresh" :size="13" :class="{ spin: loading }" />刷新
          </button>
        </div>

        <div class="source-picker-body">
          <nav class="source-picker-tree" aria-label="来源文件夹">
            <button
              type="button"
              class="source-picker-tree-node source-picker-tree-root"
              :class="{ active: rootSelected }"
              :aria-current="rootSelected ? 'true' : undefined"
              :disabled="!tree || loading || importing"
              @click="selectFolder(null)"
            >
              <AppIcon name="grid" :size="14" />
              <span class="source-picker-tree-name">全部图片</span>
              <span class="source-picker-tree-count">{{ totalCount }}</span>
            </button>
            <div
              v-for="row in visibleFolders"
              :key="folderKey(row.folder.segments)"
              class="source-picker-tree-row"
              :style="{ paddingLeft: `${row.depth * 16}px` }"
            >
              <button
                v-if="row.folder.children.length > 0"
                type="button"
                class="source-picker-tree-toggle"
                :aria-label="isExpanded(row.folder.segments) ? '折叠文件夹' : '展开文件夹'"
                :aria-expanded="isExpanded(row.folder.segments)"
                :disabled="loading || importing"
                @click="toggleFolder(row.folder.segments)"
              >
                <AppIcon
                  :name="isExpanded(row.folder.segments) ? 'chevron-down' : 'chevron-right'"
                  :size="13"
                />
              </button>
              <span v-else class="source-picker-tree-toggle" aria-hidden="true" />
              <button
                type="button"
                class="source-picker-tree-node"
                :class="{ active: isFolderSelected(row.folder.segments) }"
                :aria-current="isFolderSelected(row.folder.segments) ? 'true' : undefined"
                :title="row.folder.segments.join(' / ')"
                :disabled="loading || importing"
                @click="selectFolder(row.folder.segments)"
              >
                <AppIcon name="folder" :size="14" />
                <span class="source-picker-tree-name">{{ row.folder.name }}</span>
                <span class="source-picker-tree-count">{{ row.folder.totalCount }}</span>
              </button>
            </div>
          </nav>

          <div class="source-picker-results">
            <div v-if="loading" class="source-picker-state">
              <AppIcon name="loader" :size="22" class="spin" />
              <span>正在读取图片来源…</span>
            </div>

            <div v-else-if="error" class="source-picker-state error">
              <div class="role-empty-icon"><AppIcon name="alert" :size="22" /></div>
              <strong>读取来源目录失败</strong>
              <p>{{ error }}</p>
              <div class="source-picker-state-actions">
                <button type="button" class="btn btn-secondary btn-sm" @click="goToSettings">
                  前往设置
                </button>
              </div>
            </div>

            <div v-else-if="tree && tree.totalCount === 0" class="source-picker-state">
              <div class="role-empty-icon"><AppIcon name="folder" :size="22" /></div>
              <strong>来源目录里还没有可用图片</strong>
              <p>把图片放入来源文件夹或其子文件夹，或前往设置更换来源后点击刷新。</p>
              <div class="source-picker-state-actions">
                <button type="button" class="btn btn-secondary btn-sm" @click="goToSettings">
                  前往设置
                </button>
              </div>
            </div>

            <div v-else-if="groups.length === 0" class="source-picker-state">
              <div class="role-empty-icon"><AppIcon name="search" :size="22" /></div>
              <strong>没有匹配的图片</strong>
              <p>当前所选文件夹中没有文件名或路径包含“{{ query.trim() }}”的图片。</p>
              <div class="source-picker-state-actions">
                <button type="button" class="btn btn-secondary btn-sm" @click="clearSearch">
                  清空搜索
                </button>
              </div>
            </div>

            <template v-else>
              <p v-if="skipped > 0" class="source-picker-skipped">
                <AppIcon name="alert" :size="13" />
                已忽略 {{ skipped }} 个无法预览的文件
              </p>
              <section
                v-for="group in groups"
                :key="folderKey(group.segments) || 'root'"
                class="source-picker-group"
              >
                <h4 class="source-picker-group-title">
                  <AppIcon name="folder" :size="13" />
                  <span>{{ group.label }}</span>
                  <small>{{ group.images.length }}</small>
                </h4>
                <div class="source-picker-photo-grid">
                  <button
                    v-for="image in group.images"
                    :key="image.path"
                    type="button"
                    class="source-picker-photo-card"
                    :class="{
                      selected: selectedImage?.path === image.path,
                      broken: isBroken(image.path),
                    }"
                    :title="image.fileName"
                    :disabled="importing || isBroken(image.path)"
                    :aria-pressed="selectedImage?.path === image.path"
                    @click="selectImage(image)"
                    @dblclick="confirmImage(image)"
                  >
                    <span class="source-picker-photo-thumb">
                      <img
                        v-if="!isBroken(image.path)"
                        :src="convertFileSrc(image.thumbnailPath)"
                        :alt="image.fileName"
                        loading="lazy"
                        draggable="false"
                        @error="markBroken(image.path)"
                      />
                      <AppIcon v-else name="image" :size="20" />
                      <span
                        v-if="selectedImage?.path === image.path"
                        class="source-picker-photo-check"
                      >
                        <AppIcon name="check" :size="12" />
                      </span>
                    </span>
                    <span class="source-picker-photo-name">{{ image.fileName }}</span>
                  </button>
                </div>
              </section>
            </template>
          </div>
        </div>

        <footer class="source-picker-footer">
          <div class="source-picker-selection">
            <AppIcon :name="selectedImage ? 'check' : 'info'" :size="14" />
            <span v-if="selectedImage" :title="selectedImage.fileName">{{ selectedImage.fileName }}</span>
            <span v-else>单击图片选中，双击或点击按钮使用</span>
          </div>
          <div class="source-picker-actions">
            <button
              type="button"
              class="btn btn-secondary btn-sm"
              :disabled="importing"
              @click="pickOther"
            >
              <AppIcon name="upload" :size="13" />从其他位置选择…
            </button>
            <button
              type="button"
              class="btn btn-ghost btn-sm"
              :disabled="importing"
              @click="requestClose"
            >
              取消
            </button>
            <button
              type="button"
              class="btn btn-primary btn-sm"
              :disabled="!selectedImage || importing"
              @click="importSelected"
            >
              <AppIcon :name="importing ? 'loader' : 'check'" :size="14" :class="{ spin: importing }" />
              {{ importing ? '正在导入…' : '使用此图片' }}
            </button>
          </div>
        </footer>
      </section>
    </div>
  </Teleport>
</template>
