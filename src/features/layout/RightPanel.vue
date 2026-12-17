<script setup lang="ts">
import { computed } from 'vue'
import AppIcon from '@/components/AppIcon.vue'
import { getNavItem } from '@/nav'
import { useUiStore } from '@/stores/ui'

const ui = useUiStore()
const item = computed(() => getNavItem(ui.activeView))
const panelTitle = computed(() =>
  item.value.id === 'roster' && ui.rosterTab === 'compose' ? '合成设置' : item.value.panelTitle,
)
</script>

<template>
  <aside class="right-panel">
    <div class="panel-head">
      <div class="panel-heading">
        <span class="panel-eyebrow">设置面板</span>
        <strong>{{ panelTitle }}</strong>
      </div>
      <button type="button" class="icon-btn sm" title="收起面板" @click="ui.panelCollapsed = true">
        <AppIcon name="chevron-right" :size="17" />
      </button>
    </div>
    <div class="panel-scroll">
      <component :is="item.panel" />
    </div>
  </aside>
</template>
