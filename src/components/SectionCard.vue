<script setup lang="ts">
import { ref } from 'vue'
import AppIcon from './AppIcon.vue'
import type { IconName } from '@/lib/icons'

const props = withDefaults(
  defineProps<{
    title: string
    icon?: IconName
    subtitle?: string
    defaultOpen?: boolean
  }>(),
  { defaultOpen: true },
)

const open = ref(props.defaultOpen)
</script>

<template>
  <section class="section-card" :class="{ collapsed: !open }">
    <button type="button" class="section-head" @click="open = !open">
      <span v-if="icon" class="section-icon"><AppIcon :name="icon" :size="15" /></span>
      <span class="section-heading">
        <span class="section-title">{{ title }}</span>
        <span v-if="subtitle" class="section-sub">{{ subtitle }}</span>
      </span>
      <AppIcon name="chevron-down" :size="15" class="section-chevron" />
    </button>
    <div v-show="open" class="section-body">
      <slot />
    </div>
  </section>
</template>
