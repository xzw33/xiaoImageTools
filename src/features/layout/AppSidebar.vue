<script setup lang="ts">
import AppIcon from '@/components/AppIcon.vue'
import { NAV_GROUPS } from '@/nav'
import { useCaptureStore } from '@/stores/capture'
import { useCompositeStore } from '@/stores/composite'
import { useRosterStore } from '@/stores/roster'
import { useUiStore } from '@/stores/ui'
import { useUpdateStore } from '@/stores/update'

const ui = useUiStore()
const store = useCompositeStore()
const capture = useCaptureStore()
const roster = useRosterStore()
const updater = useUpdateStore()
</script>

<template>
  <aside class="app-sidebar">
    <div class="brand">
      <div class="brand-mark">
        <svg viewBox="0 0 32 32" width="22" height="22" aria-hidden="true">
          <path d="M7 7l18 18M25 7L7 25" stroke="currentColor" stroke-width="3.2" stroke-linecap="round" fill="none" />
        </svg>
      </div>
      <div class="brand-text">
        <strong>xiaoImageTools</strong>
        <span>截图 · 合成工作台</span>
      </div>
    </div>

    <nav class="sidebar-nav">
      <div v-for="group in NAV_GROUPS" :key="group.label" class="nav-group">
        <div class="nav-group-label">{{ group.label }}</div>
        <button
          v-for="item in group.items"
          :key="item.id"
          type="button"
          class="nav-item"
          :class="{ active: ui.activeView === item.id }"
          @click="ui.goTo(item.id)"
        >
          <span class="nav-icon"><AppIcon :name="item.icon" :size="17" /></span>
          <span class="nav-label">{{ item.label }}</span>
          <span v-if="item.id === 'compose' && store.config.inputs.length > 0" class="nav-count">
            {{ store.config.inputs.length }}
          </span>
          <span v-else-if="item.id === 'roster' && roster.roles.length > 0" class="nav-count">
            {{ roster.roles.length }}
          </span>
        </button>
      </div>
    </nav>

    <div class="sidebar-footer">
      <div class="shortcut-card">
        <div class="shortcut-card-head">
          <AppIcon name="camera" :size="14" />
          <span>快速截图</span>
          <span class="shortcut-dot" :class="{ on: capture.shortcutActive }" />
        </div>
        <div class="shortcut-keys">
          <kbd>Ctrl</kbd><span>+</span><kbd>Shift</kbd><span>+</span><kbd>A</kbd>
        </div>
        <span class="shortcut-status">{{ capture.shortcutActive ? '全局快捷键已启用' : '可通过按钮触发截图' }}</span>
      </div>
      <div class="sidebar-version">xiaoImageTools v{{ updater.currentVersion || '0.2.0' }}</div>
    </div>
  </aside>
</template>