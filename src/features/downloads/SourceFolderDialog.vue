<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from 'vue'
import AppIcon from '@/components/AppIcon.vue'
import { normalizeCompositeError } from '@/lib/types'
import type { SourceFolderEntry } from '@/lib/types'
import { useDownloadsStore } from '@/stores/downloads'

const props = withDefaults(
  defineProps<{
    title?: string
    confirmLabel?: string
    requiredSubfolders?: string[]
    initialSegments?: string[]
  }>(),
  {
    title: '选择来源文件夹中的目录',
    confirmLabel: '选择此文件夹',
    requiredSubfolders: () => [],
    initialSegments: () => [],
  },
)
const emit = defineEmits<{ cancel: []; confirm: [segments: string[]] }>()

const store = useDownloadsStore()
const current = ref<string[]>([...props.initialSegments])
const entries = ref<SourceFolderEntry[]>([])
const loading = ref(false)
const error = ref<string | null>(null)
const creating = ref(false)
const newFolderName = ref('')
const creatingFolder = ref(false)
const nameInput = ref<HTMLInputElement | null>(null)
let loadSeq = 0

const rootName = computed(
  () => store.sourceRoot.split(/[\\/]/).filter(Boolean).pop() ?? '来源文件夹',
)
const pathLabel = computed(() => [rootName.value, ...current.value].join(' / '))
const missingRequired = computed(() =>
  props.requiredSubfolders.filter(
    (name) => !entries.value.some((entry) => entry.name.toLowerCase() === name.toLowerCase()),
  ),
)
const canConfirm = computed(
  () =>
    !loading.value &&
    !creatingFolder.value &&
    missingRequired.value.length === 0 &&
    Boolean(store.sourceRoot) &&
    !store.sourceRootError,
)

async function loadFolders() {
  loading.value = true
  error.value = null
  const seq = ++loadSeq
  try {
    const list = await store.listSourceFolders(current.value)
    if (seq !== loadSeq) return
    entries.value = list
  } catch (e) {
    if (seq !== loadSeq) return
    entries.value = []
    error.value = normalizeCompositeError(e).message
  } finally {
    if (seq === loadSeq) loading.value = false
  }
}

function goToRoot() {
  current.value = []
  creating.value = false
  void loadFolders()
}

function goTo(index: number) {
  current.value = current.value.slice(0, index + 1)
  creating.value = false
  void loadFolders()
}

function openFolder(entry: SourceFolderEntry) {
  current.value = [...entry.segments]
  creating.value = false
  void loadFolders()
}

function startCreate(prefill = '') {
  error.value = null
  creating.value = true
  newFolderName.value = prefill
  void nextTick(() => nameInput.value?.focus())
}

async function createFolder(name = newFolderName.value) {
  if (creatingFolder.value) return
  creatingFolder.value = true
  error.value = null
  try {
    await store.createSourceFolder(current.value, name)
    if (name === newFolderName.value) {
      creating.value = false
      newFolderName.value = ''
    }
    await loadFolders()
  } catch (e) {
    error.value = normalizeCompositeError(e).message
  } finally {
    creatingFolder.value = false
  }
}

function cancelCreate() {
  creating.value = false
  newFolderName.value = ''
  error.value = null
}

function confirm() {
  if (!canConfirm.value) return
  emit('confirm', [...current.value])
}

function onKeydown(event: KeyboardEvent) {
  if (event.key === 'Escape') emit('cancel')
}

onMounted(() => {
  window.addEventListener('keydown', onKeydown)
  void loadFolders()
})

onBeforeUnmount(() => window.removeEventListener('keydown', onKeydown))
</script>

<template>
  <Teleport to="body">
    <div class="folder-dialog-backdrop" @click.self="emit('cancel')">
      <section class="folder-dialog" role="dialog" aria-modal="true" aria-labelledby="folder-dialog-title">
        <header class="folder-dialog-head">
          <div>
            <h3 id="folder-dialog-title">{{ title }}</h3>
            <p class="folder-dialog-root" :title="store.sourceRoot || store.sourceRootError || ''">
              <AppIcon name="folder" :size="13" />
              <span>{{ store.sourceRoot || '来源文件夹不可用' }}</span>
            </p>
          </div>
          <button type="button" class="icon-btn sm" title="关闭" aria-label="关闭文件夹弹窗" @click="emit('cancel')">
            <AppIcon name="x" :size="16" />
          </button>
        </header>

        <nav class="folder-dialog-breadcrumbs" aria-label="当前文件夹路径">
          <button type="button" class="folder-crumb" @click="goToRoot">{{ rootName }}</button>
          <template v-for="(segment, index) in current" :key="`${index}-${segment}`">
            <AppIcon name="chevron-right" :size="12" />
            <button type="button" class="folder-crumb" @click="goTo(index)">{{ segment }}</button>
          </template>
        </nav>

        <div class="folder-dialog-path" :title="pathLabel">{{ pathLabel }}</div>

        <p v-if="store.sourceRootError" class="folder-dialog-error">
          <AppIcon name="alert" :size="13" />{{ store.sourceRootError }}
        </p>

        <div v-if="requiredSubfolders.length > 0" class="folder-requirements">
          <p>该脚本返回多个组。请在当前父文件夹下准备好每个组的同名子文件夹，应用不会自动创建。</p>
          <div class="folder-requirement-list">
            <div
              v-for="name in requiredSubfolders"
              :key="name"
              class="folder-requirement"
              :class="{ missing: missingRequired.includes(name) }"
            >
              <AppIcon :name="missingRequired.includes(name) ? 'alert' : 'check'" :size="13" />
              <span class="folder-requirement-name" :title="name">{{ name }}</span>
              <button
                v-if="missingRequired.includes(name)"
                type="button"
                class="btn btn-secondary btn-xs"
                :disabled="creatingFolder"
                @click="createFolder(name)"
              >
                新建文件夹
              </button>
              <span v-else class="folder-requirement-state">已存在</span>
            </div>
          </div>
        </div>

        <div class="folder-dialog-toolbar">
          <span class="folder-dialog-label">当前目录中的文件夹</span>
          <button
            type="button"
            class="btn btn-secondary btn-xs"
            :disabled="loading || creatingFolder || !store.sourceRoot"
            @click="startCreate()"
          >
            <AppIcon name="plus" :size="13" />新建文件夹
          </button>
        </div>

        <form v-if="creating" class="folder-create-form" @submit.prevent="createFolder()">
          <input
            ref="nameInput"
            v-model="newFolderName"
            class="input"
            type="text"
            placeholder="输入文件夹名称"
            aria-label="新文件夹名称"
            :disabled="creatingFolder"
          />
          <button type="submit" class="btn btn-primary btn-xs" :disabled="creatingFolder">创建</button>
          <button type="button" class="btn btn-ghost btn-xs" :disabled="creatingFolder" @click="cancelCreate">
            取消
          </button>
        </form>

        <p v-if="error" class="folder-dialog-error">
          <AppIcon name="alert" :size="13" />{{ error }}
        </p>

        <div class="folder-dialog-list">
          <div v-if="loading" class="folder-dialog-state">
            <AppIcon name="loader" :size="18" class="spin" />正在读取文件夹…
          </div>
          <div v-else-if="entries.length === 0" class="folder-dialog-state">
            <AppIcon name="folder" :size="18" />
            当前目录下没有子文件夹
          </div>
          <template v-else>
            <button
              v-for="entry in entries"
              :key="entry.name"
              type="button"
              class="folder-entry"
              :title="entry.segments.join(' / ')"
              @click="openFolder(entry)"
            >
              <AppIcon name="folder" :size="15" />
              <span class="folder-entry-name">{{ entry.name }}</span>
              <AppIcon name="chevron-right" :size="13" />
            </button>
          </template>
        </div>

        <footer class="folder-dialog-footer">
          <span class="folder-dialog-hint">
            {{ requiredSubfolders.length > 0 && missingRequired.length > 0
              ? `还缺少 ${missingRequired.length} 个组文件夹`
              : '文件只会下载到选定目录内' }}
          </span>
          <div class="folder-dialog-actions">
            <button type="button" class="btn btn-ghost btn-sm" @click="emit('cancel')">取消</button>
            <button type="button" class="btn btn-primary btn-sm" :disabled="!canConfirm" @click="confirm">
              {{ confirmLabel }}
            </button>
          </div>
        </footer>
      </section>
    </div>
  </Teleport>
</template>
