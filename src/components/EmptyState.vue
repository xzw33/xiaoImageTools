<script setup lang="ts">
import AppIcon from './AppIcon.vue'
import type { IconName } from '@/lib/icons'

defineProps<{
  icon: IconName
  title: string
  description?: string
}>()
</script>

<template>
  <div class="empty-state">
    <div class="empty-icon"><AppIcon :name="icon" :size="26" /></div>
    <h3 class="empty-title">{{ title }}</h3>
    <p v-if="description" class="empty-desc">{{ description }}</p>
    <div v-if="$slots.default" class="empty-actions"><slot /></div>
  </div>
</template>
