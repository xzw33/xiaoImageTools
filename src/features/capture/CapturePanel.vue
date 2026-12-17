<script setup lang="ts">
import AppIcon from '@/components/AppIcon.vue'
import SectionCard from '@/components/SectionCard.vue'
import { useCaptureStore } from '@/stores/capture'
import { captureWithSnapora } from './useCapture'

const capture = useCaptureStore()
</script>

<template>
  <div class="panel-sections">
    <SectionCard title="截图选项" icon="camera">
      <p class="field-hint">点击“开始截图”打开 Snapora 截图遮罩：支持框选、窗口吸附、多种标注工具与置顶贴图；确认后自动写入剪贴板并保存到 capture-tmp 和“最近截图”。</p>
      <button type="button" class="btn btn-primary btn-block" :disabled="capture.capturing" @click="captureWithSnapora">
        <AppIcon :name="capture.capturing ? 'loader' : 'camera'" :size="16" :class="{ spin: capture.capturing }" />
        {{ capture.capturing ? '截图进行中…' : '开始截图' }}
      </button>
      <div class="info-note" v-if="!capture.shortcutActive">
        <AppIcon name="info" :size="14" />
        <span>全局快捷键未启用（可能被其他程序占用，或当前不在桌面客户端中）。</span>
      </div>
    </SectionCard>

    <SectionCard title="快捷键" icon="keyboard">
      <div class="kv-list">
        <div class="kv-row">
          <span>全局截图</span>
          <span class="keys"><kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>A</kbd></span>
        </div>
        <div class="kv-row"><span>采集引擎</span><span>Snapora（xcap 多屏采集）</span></div>
        <div class="kv-row"><span>输出位置</span><code>%APPDATA%/com.xiaotools.app/capture-tmp</code></div>
        <div class="kv-row"><span>文件格式</span><span>PNG（无损）</span></div>
      </div>
    </SectionCard>
  </div>
</template>