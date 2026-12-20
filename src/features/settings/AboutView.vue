<script setup lang="ts">
import { onMounted } from 'vue'
import AppIcon from '@/components/AppIcon.vue'
import type { IconName } from '@/lib/icons'
import { useUpdateStore } from '@/stores/update'

const update = useUpdateStore()
onMounted(() => {
  void update.loadVersion()
})

const stack = [
  { name: 'Tauri 2', desc: '轻量桌面壳' },
  { name: 'Rust', desc: '图像处理核心' },
  { name: 'Vue 3', desc: '组合式前端' },
  { name: 'Pinia', desc: '状态管理' },
  { name: 'Vite', desc: '构建工具' },
  { name: 'Updater', desc: '自动更新' },
]

const highlights: { icon: IconName; title: string; desc: string }[] = [
  { icon: 'zap', title: '大图不进 IPC', desc: '像素数据始终留在 Rust 侧，前端只拿文件路径与配置' },
  { icon: 'layers', title: '网格合成', desc: '列数、间距、边距、单元格、目标宽度灵活组合' },
  { icon: 'sparkles', title: '水印叠加', desc: '锚点 + 偏移 + 缩放 + 透明度，支持旋转平铺' },
  { icon: 'save', title: '多格式导出', desc: 'PNG / JPEG / WebP，可指定路径或自动保存' },
]
</script>

<template>
  <div class="page-view">
    <section class="about-hero">
      <div class="about-logo">
        <svg viewBox="0 0 32 32" width="30" height="30" aria-hidden="true">
          <path d="M7 7l18 18M25 7L7 25" stroke="currentColor" stroke-width="3.2" stroke-linecap="round" fill="none" />
        </svg>
      </div>
      <div class="about-text">
        <h2>xiaoImageTools <span>v{{ update.currentVersion || '0.2.3' }}</span></h2>
        <p>截图与多图合成工具。截取屏幕、按网格拼接多张图片，叠加背景与水印，一键导出。</p>
      </div>
    </section>

    <section class="page-section">
      <div class="page-section-head">
        <div>
          <h3>核心能力</h3>
          <p>架构原则：Rust 持有全部像素数据与系统能力，前端只持有配置意图与文件引用。</p>
        </div>
      </div>
      <div class="about-grid">
        <article v-for="item in highlights" :key="item.title" class="about-card">
          <span class="about-card-icon"><AppIcon :name="item.icon" :size="18" /></span>
          <div>
            <strong>{{ item.title }}</strong>
            <p>{{ item.desc }}</p>
          </div>
        </article>
      </div>
    </section>

    <section class="page-section">
      <div class="page-section-head">
        <div><h3>技术栈</h3></div>
      </div>
      <div class="stack-row">
        <span v-for="item in stack" :key="item.name" class="stack-chip">
          <strong>{{ item.name }}</strong><em>{{ item.desc }}</em>
        </span>
      </div>
    </section>
  </div>
</template>
