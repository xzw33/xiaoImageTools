<script setup lang="ts">
import { computed } from 'vue'
import AppIcon from '@/components/AppIcon.vue'
import { getNavItem } from '@/nav'
import { useUiStore } from '@/stores/ui'

const ui = useUiStore()
const item = computed(() => getNavItem(ui.activeView))
</script>

<template>
  <header class="app-topbar">
    <div class="topbar-title">
      <div class="topbar-icon"><AppIcon :name="item.icon" :size="17" /></div>
      <div class="topbar-heading">
        <h1>{{ item.label }}</h1>
        <p>{{ item.description }}</p>
      </div>
    </div>
    <div class="topbar-right">
      <component :is="item.actions" v-if="item.actions" />
      <div class="topbar-divider" />
      <button
        type="button"
        class="icon-btn"
        :title="ui.theme === 'dark' ? '切换到浅色模式' : '切换到深色模式'"
        @click="ui.toggleTheme()"
      >
        <AppIcon :name="ui.theme === 'dark' ? 'sun' : 'moon'" :size="17" />
      </button>
      <button
        type="button"
        class="icon-btn"
        :class="{ active: !ui.panelCollapsed }"
        title="显示 / 隐藏设置面板"
        @click="ui.panelCollapsed = !ui.panelCollapsed"
      >
        <AppIcon name="panel-right" :size="17" />
      </button>
    </div>
  </header>
</template>
