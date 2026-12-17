<script setup lang="ts">
import { computed } from 'vue'
import AppIcon from '@/components/AppIcon.vue'
import SectionCard from '@/components/SectionCard.vue'
import SegmentedControl from '@/components/SegmentedControl.vue'
import SliderField from '@/components/SliderField.vue'
import { useCompositeStore } from '@/stores/composite'
import type { OutputFormat } from '@/lib/types'
import { pickOutputPath } from '../useComposite'

const store = useCompositeStore()
const output = computed(() => store.config.output)

const formatOptions: { label: string; value: OutputFormat }[] = [
  { label: 'PNG', value: 'png' },
  { label: 'JPEG', value: 'jpeg' },
  { label: 'WebP', value: 'webp' },
]

const formatHints: Record<OutputFormat, string> = {
  png: '无损压缩，支持透明背景，适合截图与界面稿。',
  jpeg: '有损压缩、体积小，不支持透明背景。',
  webp: '无损 WebP，支持透明背景，体积通常小于 PNG。',
}

function replaceExtension(path: string, ext: string): string {
  const slash = Math.max(path.lastIndexOf('/'), path.lastIndexOf('\\'))
  const dot = path.lastIndexOf('.')
  if (dot > slash) return `${path.slice(0, dot)}.${ext}`
  return `${path}.${ext}`
}

const format = computed({
  get: () => output.value.format,
  set: (next: OutputFormat) => {
    if (output.value.format === next) return
    output.value.format = next
    if ((next === 'jpeg' || next === 'webp') && output.value.quality === undefined) {
      output.value.quality = 90
    }
    if (output.value.path) {
      output.value.path = replaceExtension(output.value.path, next === 'jpeg' ? 'jpg' : next)
    }
  },
})

const quality = computed({
  get: () => output.value.quality ?? 90,
  set: (value: number) => {
    output.value.quality = Math.round(Math.min(100, Math.max(1, value)))
  },
})

const outputPath = computed(() => output.value.path ?? '')
const outputFileName = computed(() => outputPath.value.split(/[\\/]/).pop() ?? '')
const outputDir = computed(() => {
  const path = outputPath.value
  if (!path) return ''
  const normalized = path.replace(/\\/g, '/')
  const idx = normalized.lastIndexOf('/')
  return idx > 0 ? normalized.slice(0, idx) : path
})

function clearPath() {
  output.value.path = undefined
}
</script>

<template>
  <SectionCard title="输出" subtitle="格式、质量与保存位置" icon="save">
    <div class="field">
      <div class="field-head"><label class="field-label">图片格式</label></div>
      <SegmentedControl v-model="format" :options="formatOptions" />
      <p class="field-hint">{{ formatHints[format] }}</p>
    </div>

    <div v-if="format === 'jpeg'" class="field">
      <div class="field-head">
        <label class="field-label">输出质量</label>
        <span class="field-meta">1 – 100</span>
      </div>
      <SliderField v-model="quality" :min="1" :max="100" :step="1" suffix="%" />
    </div>

    <div class="field">
      <div class="field-head"><label class="field-label">保存位置</label></div>
      <div class="path-box" :class="{ empty: !outputPath }" :title="outputPath || '自动保存到应用数据目录'">
        <AppIcon name="folder" :size="15" />
        <span class="path-text">{{ outputPath || '自动保存到应用数据目录' }}</span>
      </div>
      <div class="path-meta" v-if="outputPath">
        <span class="path-name">{{ outputFileName }}</span>
        <span class="path-dir" :title="outputDir">{{ outputDir }}</span>
      </div>
      <div class="path-actions">
        <button type="button" class="btn btn-secondary btn-sm" @click="pickOutputPath">
          <AppIcon name="save" :size="14" />{{ outputPath ? '更改位置' : '选择位置' }}
        </button>
        <button v-if="outputPath" type="button" class="btn btn-ghost btn-sm" @click="clearPath">恢复自动</button>
      </div>
      <p class="field-hint">留空时保存到 <code>%APPDATA%/com.xiaotools.app/composite-tmp</code>，文件名自动生成。</p>
    </div>
  </SectionCard>
</template>