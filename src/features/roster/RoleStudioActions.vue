<script setup lang="ts">
import ComposeActions from '@/features/composite/components/ComposeActions.vue'
import { useUiStore } from '@/stores/ui'

const ui = useUiStore()
</script>

<template>
  <ComposeActions v-if="ui.rosterTab === 'compose'" />
</template>
