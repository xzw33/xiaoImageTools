<script setup lang="ts">
import AppIcon from '@/components/AppIcon.vue'
import SectionCard from '@/components/SectionCard.vue'
import ToggleSwitch from '@/components/ToggleSwitch.vue'
import { useCaptureStore } from '@/stores/capture'
import { captureToInputs } from './useCapture'

const capture = useCaptureStore()
</script>

<template>
  <div class="panel-sections">
    <SectionCard title="截图选项" icon="camera">
      <div class="field switch-row">
        <div>
          <div class="field-label">截图后自动加入队列</div>
          <p class="field-hint">开启后截图完成会直接切换到角色拼图的“图片合成”标签并触发预览。</p>
        </div>
        <ToggleSwitch v-model="capture.autoAddToComposite" />
      </div>
      <button type="button" class="btn btn-primary btn-block" :disabled="capture.capturing" @click="captureToInputs">
        <AppIcon :name="capture.capturing ? 'loader' : 'camera'" :size="16" :class="{ spin: capture.capturing }" />
        {{ capture.capturing ? '正在截取…' : '立即截图' }}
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
        <div class="kv-row"><span>采集引擎</span><span>Windows Graphics Capture → GDI 回退</span></div>
        <div class="kv-row"><span>输出位置</span><code>%APPDATA%/com.xiaotools.app/capture-tmp</code></div>
        <div class="kv-row"><span>文件格式</span><span>PNG（无损）</span></div>
      </div>
    </SectionCard>
  </div>
</template>