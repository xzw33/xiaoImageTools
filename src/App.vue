<script setup lang="ts">
import { computed, onMounted } from 'vue'
import AppIcon from '@/components/AppIcon.vue'
import AppSidebar from '@/features/layout/AppSidebar.vue'
import AppTopbar from '@/features/layout/AppTopbar.vue'
import RightPanel from '@/features/layout/RightPanel.vue'
import ToastHost from '@/features/layout/ToastHost.vue'
import UpdateDialog from '@/features/updater/UpdateDialog.vue'
import { prewarmCapture, setupGlobalShortcut } from '@/features/capture/useCapture'
import { setupCompositeWatcher } from '@/features/composite/useComposite'
import { setupRosterLayoutWatcher } from '@/features/roster/useRoster'
import { getNavItem } from '@/nav'
import { useUiStore } from '@/stores/ui'
import { useUpdateStore } from '@/stores/update'

const ui = useUiStore()
const updateStore = useUpdateStore()
const view = computed(() => getNavItem(ui.activeView))

setupCompositeWatcher()
setupRosterLayoutWatcher()

onMounted(() => {
  void setupGlobalShortcut()
  void prewarmCapture().catch((e) => console.error('prewarm snapora failed', e))
  updateStore.startAutoCheck()
})
</script>

<template>
  <div class="app-shell">
    <AppSidebar />
    <div class="app-main">
      <AppTopbar />
      <div class="app-body">
        <main class="workspace">
          <component :is="view.main" />
        </main>
        <RightPanel v-if="!ui.panelCollapsed" />
        <button
          v-else
          type="button"
          class="panel-rail"
          title="展开设置面板"
          @click="ui.panelCollapsed = false"
        >
          <AppIcon name="chevron-left" :size="16" />
          <span>设置</span>
        </button>
      </div>
    </div>
    <UpdateDialog />
    <ToastHost />
  </div>
</template>