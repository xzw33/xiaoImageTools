<script setup lang="ts">
import { convertFileSrc } from '@tauri-apps/api/core'
import AppIcon from '@/components/AppIcon.vue'
import EmptyState from '@/components/EmptyState.vue'
import { useCompositeStore } from '@/stores/composite'
import { useUiStore } from '@/stores/ui'
import { revealOutput } from '@/features/composite/useComposite'

const store = useCompositeStore()
const ui = useUiStore()

function formatTime(timestamp: number): string {
  return new Date(timestamp).toLocaleString('zh-CN', { hour12: false })
}

function fileName(path: string): string {
  return path.split(/[\\/]/).pop() ?? path
}
</script>

<template>
  <div class="page-view">
    <section class="page-section">
      <div class="page-section-head">
        <div>
          <h3>导出记录</h3>
          <p>本次会话中导出的全分辨率图片，共 {{ store.history.length }} 条。</p>
        </div>
        <button v-if="store.history.length > 0" type="button" class="btn btn-ghost btn-sm danger-text" @click="store.clearHistory()">
          <AppIcon name="trash" :size="14" />清空历史
        </button>
      </div>

      <div v-if="store.history.length === 0" class="page-empty">
        <EmptyState icon="clock" title="还没有导出记录" description="在角色拼图的“图片合成”中点击“导出图片”后，结果会记录在这里。">
          <button type="button" class="btn btn-primary" @click="ui.goToCompose()">
            <AppIcon name="layers" :size="15" />前往图片合成
          </button>
        </EmptyState>
      </div>

      <div v-else class="history-list">
        <article v-for="entry in store.history" :key="entry.id" class="history-item">
          <div class="history-thumb">
            <img :src="convertFileSrc(entry.outputPath)" :alt="fileName(entry.outputPath)" draggable="false" />
          </div>
          <div class="history-info">
            <div class="history-title-row">
              <strong class="history-name" :title="entry.outputPath">{{ fileName(entry.outputPath) }}</strong>
              <span class="format-badge">{{ entry.format.toUpperCase() }}</span>
            </div>
            <div class="history-meta">
              <span><AppIcon name="grid" :size="12" />{{ entry.width }} × {{ entry.height }}</span>
              <span><AppIcon name="clock" :size="12" />{{ formatTime(entry.createdAt) }}</span>
              <span><AppIcon name="zap" :size="12" />{{ entry.elapsedMs }} ms</span>
            </div>
            <div class="history-path" :title="entry.outputPath">{{ entry.outputPath }}</div>
          </div>
          <button type="button" class="btn btn-secondary btn-sm" @click="revealOutput(entry.outputPath)">
            <AppIcon name="folder" :size="14" />定位文件
          </button>
        </article>
      </div>
    </section>
  </div>
</template>
