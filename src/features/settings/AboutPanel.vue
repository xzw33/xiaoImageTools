<script setup lang="ts">
import AppIcon from '@/components/AppIcon.vue'
import SectionCard from '@/components/SectionCard.vue'

const points = [
  '大图数据永不跨 IPC，预览使用后端代理图',
  '前端零像素合成，不创建 ImageData / OffscreenCanvas',
  'CPU 密集任务全部放入阻塞线程池',
  'jobId + CancellationToken 支持随时取消',
  '进度通过 Channel 流式推送，不广播',
  'crates/core 独立于 Tauri，可独立单测',
]
</script>

<template>
  <div class="panel-sections">
    <SectionCard title="设计要点" icon="check">
      <ul class="check-list">
        <li v-for="point in points" :key="point">
          <AppIcon name="check" :size="13" />
          <span>{{ point }}</span>
        </li>
      </ul>
    </SectionCard>

    <SectionCard title="模块结构" icon="layers">
      <div class="tree">
        <div><strong>crates/core</strong><span>布局 · 合成 · 水印 · 编码 · 截图</span></div>
        <div><strong>src-tauri</strong><span>薄适配层 · commands · JobRegistry</span></div>
        <div><strong>src</strong><span>features · stores · composables · UI</span></div>
      </div>
    </SectionCard>
  </div>
</template>
