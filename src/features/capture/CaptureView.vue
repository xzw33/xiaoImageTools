<script setup lang="ts">
import { convertFileSrc } from '@tauri-apps/api/core'
import AppIcon from '@/components/AppIcon.vue'
import EmptyState from '@/components/EmptyState.vue'
import { DEFAULT_SHORTCUT_LABEL, useCaptureStore } from '@/stores/capture'
import { revealOutput } from '@/features/composite/useComposite'
import { captureWithSnapora } from './useCapture'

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
        <h2>截图与标注</h2>
        <p>点击“开始截图”或按快捷键打开 Snapora 全屏遮罩：支持多屏采集、窗口吸附、框选与矩形/椭圆/箭头/画笔/文字/马赛克/水印标注。确认后自动写入系统剪贴板并保存到最近截图。</p>
        <div class="capture-hero-actions">
          <button type="button" class="btn btn-primary btn-lg" :disabled="capture.capturing" @click="captureWithSnapora">
            <AppIcon :name="capture.capturing ? 'loader' : 'camera'" :size="18" :class="{ spin: capture.capturing }" />
            {{ capture.capturing ? '截图进行中…' : '开始截图' }}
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
        <EmptyState icon="monitor" title="暂无截图" description="点击上方“开始截图”或按快捷键即可开始，完成后结果会写入剪贴板并记录在这里。" />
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
