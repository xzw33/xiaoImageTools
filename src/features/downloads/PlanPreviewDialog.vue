<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import AppIcon from '@/components/AppIcon.vue'
import type { ImageDownloadPayload, ScriptInfo } from '@/lib/types'
import { useDownloadsStore } from '@/stores/downloads'

const props = defineProps<{ payload: ImageDownloadPayload; script: ScriptInfo; busy: boolean }>()
const emit = defineEmits<{ close: []; retry: []; chooseFolder: [groupNames: string[]] }>()

const selectedNames = ref<string[]>([])
const store = useDownloadsStore()

const selectableGroups = computed(() => props.payload.groups.filter((group) => group.images.length > 0))
const allSelected = computed(
  () =>
    selectableGroups.value.length > 0 &&
    selectableGroups.value.every((group) => selectedNames.value.includes(group.name)),
)
const selectedFileCount = computed(() =>
  props.payload.groups
    .filter((group) => selectedNames.value.includes(group.name))
    .reduce((total, group) => total + group.images.length, 0),
)
const title = computed(() => props.payload.title || props.script.name)
const hasGroups = computed(() => props.payload.groups.length > 0)

watch(
  () => props.payload,
  () => {
    selectedNames.value = selectableGroups.value.map((group) => group.name)
  },
  { immediate: true },
)

function toggleAll() {
  selectedNames.value = allSelected.value
    ? []
    : selectableGroups.value.map((group) => group.name)
}

function close() {
  if (!props.busy) emit('close')
}

function onKeydown(event: KeyboardEvent) {
  if (event.key === 'Escape') close()
}

onMounted(() => window.addEventListener('keydown', onKeydown))
onBeforeUnmount(() => window.removeEventListener('keydown', onKeydown))
</script>

<template>
  <Teleport to="body">
    <div class="download-modal-backdrop" @click.self="close">
      <section class="download-modal plan-dialog" role="dialog" aria-modal="true" aria-labelledby="plan-dialog-title">
        <header class="download-modal-head">
          <div>
            <span class="download-eyebrow">脚本返回数据</span>
            <h3 id="plan-dialog-title">{{ title }}</h3>
            <p :title="script.sourceUrl">{{ script.name }} · 已返回标准格式，尚未下载任何图片</p>
          </div>
          <button type="button" class="icon-btn sm" title="关闭" aria-label="关闭脚本结果" :disabled="busy" @click="close">
            <AppIcon name="x" :size="16" />
          </button>
        </header>

        <div v-if="props.payload.notes" class="plan-notes">{{ props.payload.notes }}</div>

        <div v-if="!hasGroups" class="download-empty">
          <div class="role-empty-icon"><AppIcon name="alert" :size="22" /></div>
          <strong>脚本没有返回任何组</strong>
          <p>返回数据需要包含 <code>groups</code> 数组；不会开始下载。</p>
        </div>

        <template v-else>
          <div class="plan-toolbar">
            <label class="plan-check-all">
              <input
                type="checkbox"
                :checked="allSelected"
                :disabled="selectableGroups.length === 0 || busy"
                @change="toggleAll"
              />
              <span>全选有图片的组</span>
            </label>
            <span class="plan-summary">
              已选 {{ selectedNames.length }} / {{ props.payload.groups.length }} 个组，{{ selectedFileCount }} 张图片
            </span>
          </div>

          <div class="plan-entry-list">
            <article v-for="group in props.payload.groups" :key="group.name" class="plan-entry">
              <label class="plan-entry-head">
                <input
                  v-model="selectedNames"
                  type="checkbox"
                  :value="group.name"
                  :disabled="group.images.length === 0 || busy"
                />
                <span class="plan-entry-name">{{ group.name }}</span>
                <span class="plan-entry-count tag">{{ group.images.length }} 张图片</span>
              </label>
              <details v-if="group.images.length > 0" class="plan-entry-files">
                <summary>查看文件名</summary>
                <ul>
                  <li v-for="image in group.images" :key="image.fileName">
                    <span class="plan-file-name">{{ image.fileName }}</span>
                    <span class="plan-file-url" :title="image.url">{{ image.url }}</span>
                  </li>
                </ul>
              </details>
              <p v-else class="plan-entry-empty">脚本没有为这个组返回图片，不参与下载。</p>
            </article>
          </div>
          <p class="plan-placement-hint">
            <AppIcon name="info" :size="13" />
            只有一个组时直接下载到所选文件夹；多个组时会选择父文件夹，并在其中使用以组名命名的子文件夹。子文件夹需要你手动准备。
          </p>
        </template>

        <footer class="download-modal-footer plan-footer">
          <button v-if="busy" type="button" class="btn btn-secondary btn-sm" @click="store.cancelActive()">
            <AppIcon name="x" :size="14" />取消执行
          </button>
          <button v-else type="button" class="btn btn-ghost btn-sm" @click="emit('retry')">
            <AppIcon name="refresh" :size="14" />重新执行脚本
          </button>
          <div class="plan-footer-actions">
            <button type="button" class="btn btn-ghost btn-sm" :disabled="busy" @click="close">取消</button>
            <button
              type="button"
              class="btn btn-primary btn-sm"
              :disabled="busy || selectedFileCount === 0"
              @click="emit('chooseFolder', [...selectedNames])"
            >
              <AppIcon name="folder" :size="14" />选择文件夹并下载…
            </button>
          </div>
        </footer>
      </section>
    </div>
  </Teleport>
</template>
