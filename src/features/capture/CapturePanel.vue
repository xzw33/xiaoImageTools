<script setup lang="ts">
import AppIcon from '@/components/AppIcon.vue'
import SectionCard from '@/components/SectionCard.vue'
import { useCaptureStore } from '@/stores/capture'
import { captureAndSave, captureRegion } from './useCapture'

const capture = useCaptureStore()
</script>

<template>
  <div class="panel-sections">
    <SectionCard title="截图选项" icon="camera">
      <p class="field-hint">点击“框选截图”后：移动鼠标选择应用窗口，单击确认当前应用；按住拖动可手动框选，点住选区内部可拖动移动，拖动四条边可调整大小；Enter 确认、Esc 取消。截图保存到 capture-tmp 并记录在“最近截图”中。</p>
      <button type="button" class="btn btn-primary btn-block" :disabled="capture.capturing" @click="captureRegion">
        <AppIcon :name="capture.capturing ? 'loader' : 'camera'" :size="16" :class="{ spin: capture.capturing }" />
        {{ capture.capturing ? '正在准备…' : '框选截图' }}
      </button>
      <button type="button" class="btn btn-secondary btn-block" :disabled="capture.capturing" @click="captureAndSave">
        <AppIcon name="monitor" :size="16" />全屏截图
      </button>
      <div class="info-note" v-if="!capture.shortcutActive">
        <AppIcon name="info" :size="14" />
        <span>全局快捷键未启用（可能被其他程序占用，或当前不在桌面客户端中）。</span>
      </div>
    </SectionCard>

    <SectionCard title="快捷键" icon="keyboard">
      <div class="kv-list">
        <div class="kv-row">
          <span>全局框选截图</span>
          <span class="keys"><kbd>F1</kbd><span>或</span><kbd>Alt</kbd><span>+</span><kbd>Q</kbd></span>
        </div>
        <div class="kv-row"><span>采集引擎</span><span>Windows Graphics Capture → GDI 回退</span></div>
        <div class="kv-row"><span>输出位置</span><code>%APPDATA%/com.xiaotools.app/capture-tmp</code></div>
        <div class="kv-row"><span>文件格式</span><span>PNG（无损）</span></div>
      </div>
    </SectionCard>
  </div>
</template>