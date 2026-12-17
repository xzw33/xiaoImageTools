<script setup lang="ts">
import AppIcon from '@/components/AppIcon.vue'
import SectionCard from '@/components/SectionCard.vue'
import { useCaptureStore } from '@/stores/capture'
import { captureRegion } from './useCapture'

const capture = useCaptureStore()
</script>

<template>
  <div class="panel-sections">
    <SectionCard title="截图选项" icon="camera">
      <p class="field-hint">点击“框选截图”后：悬浮选择应用窗口、单击确认应用、拖动画矩形；选区可整体拖动并拖动四边调整大小，按钮位于选区内部右下角；Enter/双击确认，Esc/右键取消。结果写入剪贴板与 capture-tmp，并记录在“最近截图”。</p>
      <button type="button" class="btn btn-primary btn-block" :disabled="capture.capturing" @click="captureRegion">
        <AppIcon :name="capture.capturing ? 'loader' : 'camera'" :size="16" :class="{ spin: capture.capturing }" />
        {{ capture.capturing ? '正在准备…' : '框选截图' }}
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
          <span class="keys"><kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>A</kbd></span>
        </div>
        <div class="kv-row"><span>采集引擎</span><span>Windows Graphics Capture → GDI 回退</span></div>
        <div class="kv-row"><span>输出位置</span><code>%APPDATA%/com.xiaotools.app/capture-tmp</code></div>
        <div class="kv-row"><span>文件格式</span><span>PNG（无损）</span></div>
      </div>
    </SectionCard>
  </div>
</template>