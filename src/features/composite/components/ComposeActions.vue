<script setup lang="ts">
import { computed } from 'vue'
import AppIcon from '@/components/AppIcon.vue'
import { useCompositeStore } from '@/stores/composite'
import { validateCompositeConfig } from '@/lib/validators'
import { PHASE_LABELS } from '@/lib/types'
import { cancelComposite, exportComposite } from '../useComposite'

const store = useCompositeStore()
const issues = computed(() => validateCompositeConfig(store.config))
const exporting = computed(() => store.exportJobId !== null)
const canExport = computed(() => issues.value.length === 0 && !exporting.value)

const statusText = computed(() => {
  if (store.exportJobId) {
    const p = store.progress
    return p ? `导出中 · ${PHASE_LABELS[p.phase]} ${p.current}/${p.total}` : '准备导出…'
  }
  if (store.status === 'previewing') return '正在更新预览'
  if (store.error) return '预览异常'
  if (store.config.inputs.length === 0) return '等待生成'
  return '预览已同步'
})

const statusTone = computed(() => {
  if (store.error) return 'error'
  if (store.exportJobId || store.status === 'previewing') return 'busy'
  return 'ok'
})
</script>

<template>
  <div class="topbar-actions">
    <div class="status-pill" :class="statusTone">
      <span class="status-dot" />{{ statusText }}
    </div>
    <button v-if="exporting" type="button" class="btn btn-secondary" @click="cancelComposite">
      <AppIcon name="x" :size="15" />取消导出
    </button>
    <button
      type="button"
      class="btn btn-primary"
      :disabled="!canExport"
      :title="issues[0]?.message ?? '按当前布局、背景、水印与输出设置导出全分辨率图片'"
      @click="exportComposite"
    >
      <AppIcon name="download" :size="16" />导出图片
    </button>
  </div>
</template>
