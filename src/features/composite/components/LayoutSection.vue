<script setup lang="ts">
import { computed } from 'vue'
import SectionCard from '@/components/SectionCard.vue'
import SegmentedControl from '@/components/SegmentedControl.vue'
import SliderField from '@/components/SliderField.vue'
import ToggleSwitch from '@/components/ToggleSwitch.vue'
import { useCompositeStore } from '@/stores/composite'
import type { FitMode } from '@/lib/types'

const store = useCompositeStore()
const layout = computed(() => store.config.layout)

const fitOptions: { label: string; value: FitMode; hint: string }[] = [
  { label: '适应', value: 'contain', hint: '保持比例完整显示，空白处透明' },
  { label: '填充', value: 'cover', hint: '保持比例铺满单元格，超出部分居中裁剪' },
  { label: '拉伸', value: 'stretch', hint: '不保持比例，直接拉伸到单元格尺寸' },
]

function toInt(value: unknown, min: number, max: number, fallback: number): number {
  const num = Math.round(Number(value))
  if (!Number.isFinite(num)) return fallback
  return Math.min(max, Math.max(min, num))
}

const customCell = computed({
  get: () => !!layout.value.cellSize,
  set: (on: boolean) => {
    layout.value.cellSize = on ? { width: 512, height: 512 } : undefined
  },
})

const cellWidth = computed({
  get: () => layout.value.cellSize?.width ?? 512,
  set: (value: number) => {
    if (!layout.value.cellSize) return
    layout.value.cellSize.width = toInt(value, 1, 20000, 512)
  },
})

const cellHeight = computed({
  get: () => layout.value.cellSize?.height ?? 512,
  set: (value: number) => {
    if (!layout.value.cellSize) return
    layout.value.cellSize.height = toInt(value, 1, 20000, 512)
  },
})

const customWidth = computed({
  get: () => layout.value.targetWidth !== undefined,
  set: (on: boolean) => {
    layout.value.targetWidth = on ? 1920 : undefined
  },
})

const targetWidth = computed({
  get: () => layout.value.targetWidth ?? 1920,
  set: (value: number) => {
    if (layout.value.targetWidth === undefined) return
    layout.value.targetWidth = toInt(value, 1, 20000, 1920)
  },
})

const columns = computed({
  get: () => layout.value.columns,
  set: (value: number) => {
    layout.value.columns = toInt(value, 1, 20, 3)
  },
})
</script>

<template>
  <SectionCard title="网格布局" subtitle="行列、间距与缩放" icon="grid">
    <div class="field">
      <div class="field-head">
        <label class="field-label">列数</label>
        <span class="field-meta">超出的图片自动换行</span>
      </div>
      <SliderField v-model="columns" :min="1" :max="12" :step="1" suffix="列" />
    </div>

    <div class="field">
      <div class="field-head"><label class="field-label">单元格间距</label></div>
      <SliderField v-model="layout.gap" :min="0" :max="100" :step="1" suffix="px" />
    </div>

    <div class="field">
      <div class="field-head"><label class="field-label">画布外边距</label></div>
      <SliderField v-model="layout.padding" :min="0" :max="100" :step="1" suffix="px" />
    </div>

    <div class="field">
      <div class="field-head">
        <label class="field-label">图片适应方式</label>
      </div>
      <SegmentedControl v-model="layout.fit" :options="fitOptions" />
      <p class="field-hint">适应：完整显示；填充：裁剪铺满；拉伸：变形铺满。</p>
    </div>

    <div class="field switch-row">
      <div>
        <div class="field-label">自定义单元格尺寸</div>
        <p class="field-hint">关闭时按输入图最大尺寸自动推导。</p>
      </div>
      <ToggleSwitch v-model="customCell" />
    </div>
    <div v-if="customCell" class="field two-col">
      <label class="mini-field">
        <span>宽度</span>
        <div class="input-unit">
          <input type="number" min="1" max="20000" :value="cellWidth" @change="cellWidth = Number(($event.target as HTMLInputElement).value)" />
          <span>px</span>
        </div>
      </label>
      <label class="mini-field">
        <span>高度</span>
        <div class="input-unit">
          <input type="number" min="1" max="20000" :value="cellHeight" @change="cellHeight = Number(($event.target as HTMLInputElement).value)" />
          <span>px</span>
        </div>
      </label>
    </div>

    <div class="field switch-row">
      <div>
        <div class="field-label">指定输出宽度</div>
        <p class="field-hint">整体等比缩放到目标宽度，间距同步缩放。</p>
      </div>
      <ToggleSwitch v-model="customWidth" />
    </div>
    <div v-if="customWidth" class="field">
      <div class="input-unit">
        <input type="number" min="1" max="20000" :value="targetWidth" @change="targetWidth = Number(($event.target as HTMLInputElement).value)" />
        <span>px</span>
      </div>
    </div>
  </SectionCard>
</template>
