<script setup lang="ts">
import { computed } from 'vue'
import AppIcon from '@/components/AppIcon.vue'
import ProgressBar from '@/features/progress/ProgressBar.vue'
import { useCompositeStore } from '@/stores/composite'
import { PHASE_LABELS } from '@/lib/types'
import InputQueue from './components/InputQueue.vue'
import PreviewStage from './components/PreviewStage.vue'

const store = useCompositeStore()

const canvasLabel = computed(() =>
  store.outputSize ? `${store.outputSize.width} × ${store.outputSize.height} px` : '—',
)
const proxyLabel = computed(() =>
  store.previewSize ? `${store.previewSize.width} × ${store.previewSize.height} px` : '—',
)
const elapsedLabel = computed(() =>
  store.previewElapsedMs != null ? `${store.previewElapsedMs} ms` : '—',
)

const busyLabel = computed(() => {
  if (store.exportJobId) {
    return store.progress
      ? `导出 · ${PHASE_LABELS[store.progress.phase]}`
      : '准备导出…'
  }
  if (store.status === 'previewing') {
    return store.progress
      ? `预览 · ${PHASE_LABELS[store.progress.phase]}`
      : '准备预览…'
  }
  return '空闲'
})
</script>

<template>
  <div class="compose-view">
    <InputQueue />
    <PreviewStage />
    <footer class="status-bar">
      <div class="status-metrics">
        <span class="metric"><AppIcon name="grid" :size="13" />画布 <strong>{{ canvasLabel }}</strong></span>
        <span class="metric"><AppIcon name="image" :size="13" />代理图 <strong>{{ proxyLabel }}</strong></span>
        <span class="metric"><AppIcon name="zap" :size="13" />上次耗时 <strong>{{ elapsedLabel }}</strong></span>
      </div>
      <ProgressBar :progress="store.progress" :label="busyLabel" />
    </footer>
  </div>
</template>
