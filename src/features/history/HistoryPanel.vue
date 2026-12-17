<script setup lang="ts">
import AppIcon from '@/components/AppIcon.vue'
import SectionCard from '@/components/SectionCard.vue'
import { useCompositeStore } from '@/stores/composite'

const store = useCompositeStore()
</script>

<template>
  <div class="panel-sections">
    <SectionCard title="记录概览" icon="clock">
      <div class="stat-row">
        <div class="stat-card">
          <span class="stat-value">{{ store.history.length }}</span>
          <span class="stat-label">本次会话导出</span>
        </div>
        <div class="stat-card">
          <span class="stat-value">50</span>
          <span class="stat-label">最多保留条数</span>
        </div>
      </div>
      <button type="button" class="btn btn-secondary btn-block" :disabled="store.history.length === 0" @click="store.clearHistory()">
        <AppIcon name="trash" :size="15" />清空历史记录
      </button>
    </SectionCard>

    <SectionCard title="输出位置" icon="folder">
      <div class="info-note">
        <AppIcon name="info" :size="14" />
        <span>未指定路径的导出文件保存在 <code>%APPDATA%/com.xiaotools.app/composite-tmp</code>，预览代理图也在同一目录，方便统一查看或清理。</span>
      </div>
      <p class="field-hint">历史记录仅保留在当前会话，不会写入磁盘。</p>
    </SectionCard>
  </div>
</template>