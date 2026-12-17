<script setup lang="ts">
import { computed } from 'vue'
import { PHASE_LABELS, type ProgressState } from '@/lib/types'

const props = defineProps<{ progress: ProgressState | null; label?: string }>()

const pct = computed(() =>
  props.progress && props.progress.total > 0
    ? Math.min(100, Math.round((props.progress.current / props.progress.total) * 100))
    : 0,
)

const text = computed(() => {
  if (props.progress) {
    return `${PHASE_LABELS[props.progress.phase]} ${props.progress.current}/${props.progress.total}`
  }
  return props.label ?? '空闲'
})
</script>

<template>
  <div class="progress-inline" :class="{ active: !!progress }">
    <div class="progress-meta">
      <span>{{ text }}</span>
      <span v-if="progress">{{ pct }}%</span>
    </div>
    <div class="progress-track">
      <div class="progress-fill" :style="{ width: `${pct}%` }" />
    </div>
  </div>
</template>
