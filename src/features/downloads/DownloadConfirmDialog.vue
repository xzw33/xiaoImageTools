<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import AppIcon from '@/components/AppIcon.vue'
import type { DownloadTargetCheck, ImageDownloadPayload } from '@/lib/types'

const props = defineProps<{
  payload: ImageDownloadPayload
  groupNames: string[]
  destinationLabel: string
  check: DownloadTargetCheck
  busy: boolean
}>()
const emit = defineEmits<{ back: []; confirm: [overwrite: boolean] }>()

const overwrite = ref(false)
const hasConflicts = computed(() => props.check.conflicts.length > 0)
const hasMissing = computed(() => props.check.missingFolders.length > 0)
const fileCount = computed(() =>
  props.payload.groups
    .filter((group) => props.groupNames.includes(group.name))
    .reduce((total, group) => total + group.images.length, 0),
)

function back() {
  if (!props.busy) emit('back')
}

function confirm() {
  if (props.busy || hasMissing.value) return
  emit('confirm', hasConflicts.value ? overwrite.value : false)
}

function onKeydown(event: KeyboardEvent) {
  if (event.key === 'Escape') back()
}

onMounted(() => window.addEventListener('keydown', onKeydown))
onBeforeUnmount(() => window.removeEventListener('keydown', onKeydown))
</script>

<template>
  <Teleport to="body">
    <div class="download-modal-backdrop" @click.self="back">
      <section class="download-modal download-confirm-dialog" role="dialog" aria-modal="true" aria-labelledby="download-confirm-title">
        <header class="download-modal-head">
          <div>
            <span class="download-eyebrow">确认下载</span>
            <h3 id="download-confirm-title">下载到指定的来源文件夹</h3>
            <p>{{ destinationLabel }}</p>
          </div>
          <button type="button" class="icon-btn sm" title="关闭" aria-label="关闭下载确认" :disabled="busy" @click="back">
            <AppIcon name="x" :size="16" />
          </button>
        </header>

        <div class="download-confirm-summary">
          <div class="confirm-stat">
            <strong>{{ fileCount }}</strong>
            <span>张图片</span>
          </div>
          <div class="confirm-stat">
            <strong>{{ groupNames.length }}</strong>
            <span>个组</span>
          </div>
        </div>

        <div v-if="hasMissing" class="download-inline-error">
          <AppIcon name="alert" :size="13" />
          <span>缺少组文件夹：{{ check.missingFolders.join('、') }}。请返回文件夹弹窗手动创建。</span>
        </div>

        <div v-else-if="hasConflicts" class="download-conflict-box">
          <div class="download-conflict-head">
            <AppIcon name="alert" :size="14" />
            <strong>发现 {{ check.conflicts.length }} 个同名文件</strong>
          </div>
          <div class="download-conflict-list">
            <span v-for="name in check.conflicts.slice(0, 8)" :key="name" :title="name">{{ name }}</span>
            <span v-if="check.conflicts.length > 8">…另有 {{ check.conflicts.length - 8 }} 个</span>
          </div>
          <label class="download-overwrite-check">
            <input v-model="overwrite" type="checkbox" :disabled="busy" />
            <span>覆盖已存在的同名文件（不勾选则跳过这些文件）</span>
          </label>
        </div>
        <div v-else class="info-note">
          <AppIcon name="check" :size="14" />
          <span>目标位置没有同名文件冲突；现有文件不会被改动。</span>
        </div>

        <footer class="download-modal-footer">
          <button type="button" class="btn btn-ghost btn-sm" :disabled="busy" @click="back">
            <AppIcon name="chevron-left" :size="14" />返回文件夹
          </button>
          <button type="button" class="btn btn-primary btn-sm" :disabled="busy || hasMissing" @click="confirm">
            <AppIcon :name="busy ? 'loader' : 'download'" :size="14" :class="{ spin: busy }" />开始下载
          </button>
        </footer>
      </section>
    </div>
  </Teleport>
</template>
