<script setup lang="ts">
import { convertFileSrc } from '@tauri-apps/api/core'
import AppIcon from '@/components/AppIcon.vue'
import EmptyState from '@/components/EmptyState.vue'
import { DEFAULT_SHORTCUT_LABEL, useCaptureStore } from '@/stores/capture'
import { revealOutput } from '@/features/composite/useComposite'
import { captureAndSave, captureRegion } from './useCapture'

const capture = useCaptureStore()
</script>

<template>
  <div class="page-view">
    <section class="capture-hero">
      <div class="capture-hero-art">
        <div class="capture-ring">
          <AppIcon name="camera" :size="34" />
        </div>
        <span class="capture-glow" />
      </div>
      <div class="capture-hero-text">
        <span class="eyebrow">屏幕采集</span>
        <h2>框选截取当前屏幕</h2>
        <p>使用 Windows Graphics Capture 捕获鼠标所在显示器，失败时自动回退 GDI BitBlt。点击“框选截图”后移动鼠标可选择应用窗口，按住拖动可手动框选，点住选区内部可拖动移动，拖动四条边可调整大小；Enter 确认、Esc 取消。</p>
        <div class="capture-hero-actions">
          <button type="button" class="btn btn-primary btn-lg" :disabled="capture.capturing" @click="captureRegion">
            <AppIcon :name="capture.capturing ? 'loader' : 'camera'" :size="18" :class="{ spin: capture.capturing }" />
            {{ capture.capturing ? '正在准备…' : '框选截图' }}
          </button>
          <button type="button" class="btn btn-secondary btn-lg" :disabled="capture.capturing" @click="captureAndSave">
            <AppIcon name="monitor" :size="18" />全屏截图
          </button>
          <span class="capture-shortcut">
            <kbd>Ctrl</kbd><span>+</span><kbd>Shift</kbd><span>+</span><kbd>A</kbd>
          </span>
        </div>
        <p v-if="capture.error" class="capture-error"><AppIcon name="alert" :size="14" />{{ capture.error }}</p>
      </div>
    </section>

    <section class="page-section">
      <div class="page-section-head">
        <div>
          <h3>最近截图</h3>
          <p>本次会话的截图记录，可定位到输出文件。</p>
        </div>
        <button v-if="capture.recent.length > 0" type="button" class="btn btn-ghost btn-sm" @click="capture.clearRecent()">
          <AppIcon name="trash" :size="14" />清空记录
        </button>
      </div>

      <div v-if="capture.recent.length === 0" class="page-empty">
        <EmptyState icon="monitor" title="暂无截图" description="点击上方“框选截图”或按快捷键即可开始：移动鼠标选应用，单击确认当前应用，拖动可手动框选。" />
      </div>
      <div v-else class="capture-grid">
        <article v-for="path in capture.recent" :key="path" class="capture-card">
          <div class="capture-thumb">
            <img :src="convertFileSrc(path)" alt="截图预览" draggable="false" />
          </div>
          <div class="capture-card-foot">
            <span class="capture-name" :title="path">{{ path.split(/[\\/]/).pop() }}</span>
            <div class="capture-card-actions">
              <button type="button" class="icon-btn sm" title="定位文件" @click="revealOutput(path)">
                <AppIcon name="folder" :size="15" />
              </button>
            </div>
          </div>
        </article>
      </div>
    </section>
  </div>
</template>
