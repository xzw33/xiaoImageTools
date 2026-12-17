<script setup lang="ts">
import { computed } from 'vue'
import { convertFileSrc } from '@tauri-apps/api/core'
import AppIcon from '@/components/AppIcon.vue'
import SectionCard from '@/components/SectionCard.vue'
import SegmentedControl from '@/components/SegmentedControl.vue'
import SliderField from '@/components/SliderField.vue'
import ToggleSwitch from '@/components/ToggleSwitch.vue'
import { useCompositeStore } from '@/stores/composite'
import type { Anchor } from '@/lib/types'
import { pickWatermarkImage } from '../useComposite'

const store = useCompositeStore()
const watermark = computed(() => store.config.watermark)

const anchorCells: { key: string; value: Anchor | null; label: string }[] = [
  { key: 'tl', value: 'topLeft', label: '左上' },
  { key: 'tc', value: null, label: '' },
  { key: 'tr', value: 'topRight', label: '右上' },
  { key: 'ml', value: null, label: '' },
  { key: 'mc', value: 'center', label: '居中' },
  { key: 'mr', value: null, label: '' },
  { key: 'bl', value: 'bottomLeft', label: '左下' },
  { key: 'bc', value: null, label: '' },
  { key: 'br', value: 'bottomRight', label: '右下' },
]

function toInt(value: unknown, fallback: number): number {
  const num = Math.round(Number(value))
  if (!Number.isFinite(num)) return fallback
  return Math.min(20000, Math.max(-20000, num))
}

const wmName = computed(() => watermark.value?.path.split(/[\\/]/).pop() ?? '')

function selectAnchor(anchor: Anchor | null) {
  if (anchor && watermark.value) watermark.value.anchor = anchor
}

const scalePercent = computed({
  get: () => Math.round((watermark.value?.scale ?? 0.18) * 100),
  set: (percent: number) => {
    if (!watermark.value) return
    watermark.value.scale = Math.min(1, Math.max(0.01, percent / 100))
  },
})

const opacityPercent = computed({
  get: () => Math.round((watermark.value?.opacity ?? 0.85) * 100),
  set: (percent: number) => {
    if (!watermark.value) return
    watermark.value.opacity = Math.min(1, Math.max(0, percent / 100))
  },
})

const offsetX = computed({
  get: () => watermark.value?.offset.x ?? 0,
  set: (value: number) => {
    if (watermark.value) watermark.value.offset.x = toInt(value, watermark.value.offset.x)
  },
})

const offsetY = computed({
  get: () => watermark.value?.offset.y ?? 0,
  set: (value: number) => {
    if (watermark.value) watermark.value.offset.y = toInt(value, watermark.value.offset.y)
  },
})

const tilingOn = computed({
  get: () => !!watermark.value?.tiling,
  set: (on: boolean) => {
    if (!watermark.value) return
    watermark.value.tiling = on ? { spacingX: 24, spacingY: 24, angle: 0 } : undefined
  },
})

const spacingX = computed({
  get: () => watermark.value?.tiling?.spacingX ?? 24,
  set: (value: number) => {
    if (!watermark.value?.tiling) return
    const num = Math.round(Number(value))
    if (Number.isFinite(num)) watermark.value.tiling.spacingX = Math.min(1000, Math.max(0, num))
  },
})

const spacingY = computed({
  get: () => watermark.value?.tiling?.spacingY ?? 24,
  set: (value: number) => {
    if (!watermark.value?.tiling) return
    const num = Math.round(Number(value))
    if (Number.isFinite(num)) watermark.value.tiling.spacingY = Math.min(1000, Math.max(0, num))
  },
})

const tilingAngle = computed({
  get: () => watermark.value?.tiling?.angle ?? 0,
  set: (value: number) => {
    if (!watermark.value?.tiling) return
    const num = Math.round(Number(value))
    if (Number.isFinite(num)) watermark.value.tiling.angle = Math.min(180, Math.max(-180, num))
  },
})

const ratioLabel = computed(() => {
  const meta = store.watermarkMeta
  if (!meta) return ''
  return `${meta.width} × ${meta.height} px`
})
</script>

<template>
  <SectionCard title="水印" subtitle="位置、比例与平铺" icon="sparkles">
    <div v-if="!watermark" class="wm-empty">
      <div class="wm-empty-art"><AppIcon name="sparkles" :size="22" /></div>
      <p>添加透明 PNG 作为水印，可单点定位或平铺全图。</p>
      <button type="button" class="btn btn-secondary btn-sm" @click="pickWatermarkImage">
        <AppIcon name="plus" :size="15" />添加水印图片
      </button>
    </div>

    <template v-else>
      <div class="wm-file">
        <div class="wm-thumb">
          <img :src="convertFileSrc(watermark.path)" :alt="wmName" draggable="false" />
        </div>
        <div class="wm-file-info">
          <span class="wm-file-name" :title="watermark.path">{{ wmName }}</span>
          <span v-if="ratioLabel" class="wm-file-meta">{{ ratioLabel }}</span>
          <div class="wm-file-buttons">
            <button type="button" class="btn btn-ghost btn-xs" @click="pickWatermarkImage">更换</button>
            <button type="button" class="btn btn-ghost btn-xs danger-text" @click="store.removeWatermark()">移除</button>
          </div>
        </div>
      </div>

      <div class="field">
        <div class="field-head">
          <label class="field-label">锚点位置</label>
          <span class="field-meta">可在预览中直接拖动</span>
        </div>
        <div class="anchor-grid">
          <template v-for="cell in anchorCells" :key="cell.key">
            <button
              v-if="cell.value"
              type="button"
              class="anchor-cell"
              :class="{ active: watermark.anchor === cell.value }"
              :title="cell.label"
              @click="selectAnchor(cell.value)"
            >
              <span class="anchor-dot" />
              <span class="anchor-text">{{ cell.label }}</span>
            </button>
            <span v-else class="anchor-spacer" />
          </template>
        </div>
      </div>

      <div class="field two-col">
        <label class="mini-field">
          <span>水平偏移 <em>向内为正</em></span>
          <div class="input-unit">
            <input type="number" :value="offsetX" @change="offsetX = Number(($event.target as HTMLInputElement).value)" />
            <span>px</span>
          </div>
        </label>
        <label class="mini-field">
          <span>垂直偏移 <em>向内为正</em></span>
          <div class="input-unit">
            <input type="number" :value="offsetY" @change="offsetY = Number(($event.target as HTMLInputElement).value)" />
            <span>px</span>
          </div>
        </label>
      </div>

      <div class="field">
        <div class="field-head">
          <label class="field-label">水印宽度</label>
          <span class="field-meta">占输出宽度的比例</span>
        </div>
        <SliderField v-model="scalePercent" :min="1" :max="100" :step="1" suffix="%" />
      </div>

      <div class="field">
        <div class="field-head"><label class="field-label">不透明度</label></div>
        <SliderField v-model="opacityPercent" :min="0" :max="100" :step="1" suffix="%" />
      </div>

      <div class="field switch-row">
        <div>
          <div class="field-label">平铺水印</div>
          <p class="field-hint">按固定间距重复覆盖整张画布，可设置旋转角度。</p>
        </div>
        <ToggleSwitch v-model="tilingOn" />
      </div>

      <template v-if="tilingOn && watermark.tiling">
        <div class="field two-col">
          <label class="mini-field">
            <span>水平间距</span>
            <div class="input-unit">
              <input type="number" min="0" max="1000" :value="spacingX" @change="spacingX = Number(($event.target as HTMLInputElement).value)" />
              <span>px</span>
            </div>
          </label>
          <label class="mini-field">
            <span>垂直间距</span>
            <div class="input-unit">
              <input type="number" min="0" max="1000" :value="spacingY" @change="spacingY = Number(($event.target as HTMLInputElement).value)" />
              <span>px</span>
            </div>
          </label>
        </div>
        <div class="field">
          <div class="field-head"><label class="field-label">旋转角度</label></div>
          <SliderField v-model="tilingAngle" :min="-180" :max="180" :step="5" suffix="°" />
        </div>
      </template>

      <button
        v-if="watermark.offset.x !== 0 || watermark.offset.y !== 0"
        type="button"
        class="btn btn-ghost btn-xs wm-reset"
        @click="store.resetWatermarkOffset()"
      >
        <AppIcon name="target" :size="13" />重置偏移
      </button>
    </template>
  </SectionCard>
</template>
