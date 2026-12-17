<script setup lang="ts">
import AppIcon from '@/components/AppIcon.vue'
import { useUiStore } from '@/stores/ui'

const ui = useUiStore()
</script>

<template>
  <Transition name="toast">
    <div
      v-if="ui.toast"
      :key="ui.toast.id"
      class="toast"
      :class="ui.toast.tone"
      role="status"
      @click="ui.dismissToast()"
    >
      <AppIcon
        :name="ui.toast.tone === 'error' ? 'alert' : ui.toast.tone === 'success' ? 'check' : 'info'"
        :size="15"
      />
      <span>{{ ui.toast.message }}</span>
    </div>
  </Transition>
</template>
