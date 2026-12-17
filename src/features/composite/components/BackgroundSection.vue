<script setup lang="ts">
import { computed } from 'vue'
import { convertFileSrc } from '@tauri-apps/api/core'
import AppIcon from '@/components/AppIcon.vue'
import SectionCard from '@/components/SectionCard.vue'
import SegmentedControl from '@/components/SegmentedControl.vue'
import SliderField from '@/components/SliderField.vue'
import { useCompositeStore } from '@/stores/composite'
import type { Background, FitMode } from '@/lib/types'
import { pickBackgroundImage } from '../useComposite'

const store = useCompositeStore()
const background = computed(() => store.config.background)

type BgType = Background['type']
const typeOptions: { label: string; value: BgType }[] = [
  { label: '纯色', value: 'color' },
  { label: '图片', value: 'image' },
  { label: '透明', value: 'transparent' },
]

const bgType = computed({
  get: () => background.value.type,
  set: (type: BgType) => {
    if (type === background.value.type) return
    if (type === 'color') {
      store.config.background = { type: 'color', rgba: [244, 246, 252, 255] }
    } else if (type === 'image') {
      store.config.background = { type: 'image', path: '', opacity: 1, fit: 'cover' }
    } else {
      store.config.background = { type: 'transparent' }
    }
  },
})

const fitOptions: { label: string; value: FitMode }[] = [
  { label: '适应', value: 'contain' },
  { label: '填充', value: 'cover' },
  { label: '拉伸', value: 'stretch' },
]

function channelToHex(value: number): string {
  return value.toString(16).padStart(2, '0')
}

const colorHex = computed({
  get: () => {
    if (background.value.type !== 'color') return '#f4f6fc'
    const [r, g, b] = background.value.rgba
    return `#${channelToHex(r)}${channelToHex(g)}${channelToHex(b)}`
  },
  set: (hex: string) => {
    if (background.value.type !== 'color') return
    const match = /^#?([0-9a-f]{6})$/i.exec(hex.trim())
    if (!match) return
    const raw = match[1]
    background.value.rgba = [
      parseInt(raw.slice(0, 2), 16),
      parseInt(raw.slice(2, 4), 16),
      parseInt(raw.slice(4, 6), 16),
      background.value.rgba[3],
    ]
  },
})

const colorAlpha = computed({
  get: () => (background.value.type === 'color' ? Math.round((background.value.rgba[3] / 255) * 100) : 100),
  set: (percent: number) => {
    if (background.value.type !== 'color') return
    const clamped = Math.min(100, Math.max(0, Math.round(percent)))
    background.value.rgba = [
      background.value.rgba[0],
      background.value.rgba[1],
      background.value.rgba[2],
      Math.round((clamped / 100) * 255),
    ]
  },
})

const imageOpacity = computed({
  get: () => (background.value.type === 'image' ? Math.round(background.value.opacity * 100) : 100),
  set: (percent: number) => {
    if (background.value.type !== 'image') return
    background.value.opacity = Math.min(1, Math.max(0, percent / 100))
  },
})

const imageFit = computed({
  get: (): FitMode => (background.value.type === 'image' ? background.value.fit : 'cover'),
  set: (fit: FitMode) => {
    if (background.value.type === 'image') background.value.fit = fit
  },
})

const imagePath = computed(() => (background.value.type === 'image' ? background.value.path : ''))
const imageName = computed(() => imagePath.value.split(/[\\/]/).pop() ?? '')

function clearBackgroundImage() {
  if (background.value.type !== 'image') return
  background.value.path = ''
}
</script>

<template>
  <SectionCard title="画布背景" subtitle="底色、背景图或透明" icon="droplet">
    <div class="field">
      <SegmentedControl v-model="bgType" :options="typeOptions" />
    </div>

    <template v-if="bgType === 'color'">
      <div class="field color-row">
        <label class="color-swatch" :style="{ background: colorHex }">
          <input type="color" :value="colorHex" @input="colorHex = ($event.target as HTMLInputElement).value" />
        </label>
        <div class="color-meta">
          <span class="field-label">底色</span>
          <input
            class="input mono"
            type="text"
            :value="colorHex.toUpperCase()"
            maxlength="7"
            @change="colorHex = ($event.target as HTMLInputElement).value"
          />
        </div>
      </div>
      <div class="field">
        <div class="field-head"><label class="field-label">不透明度</label></div>
        <SliderField v-model="colorAlpha" :min="0" :max="100" :step="1" suffix="%" />
      </div>
    </template>

    <template v-else-if="bgType === 'image'">
      <div class="bg-pick" :class="{ filled: !!imagePath }">
        <div v-if="imagePath" class="bg-pick-thumb" :style="{ backgroundImage: `url(${convertFileSrc(imagePath)})` }" />
        <div v-else class="bg-pick-thumb placeholder"><AppIcon name="image" :size="20" /></div>
        <div class="bg-pick-info">
          <span class="bg-pick-name" :title="imagePath">{{ imageName || '未选择背景图片' }}</span>
          <div class="bg-pick-buttons">
            <button type="button" class="btn btn-secondary btn-xs" @click="pickBackgroundImage">
              {{ imagePath ? '更换' : '选择图片' }}
            </button>
            <button v-if="imagePath" type="button" class="btn btn-ghost btn-xs" @click="clearBackgroundImage">移除</button>
          </div>
        </div>
      </div>
      <div class="field">
        <div class="field-head"><label class="field-label">背景不透明度</label></div>
        <SliderField v-model="imageOpacity" :min="0" :max="100" :step="1" suffix="%" />
      </div>
      <div class="field">
        <div class="field-head"><label class="field-label">铺放方式</label></div>
        <SegmentedControl v-model="imageFit" :options="fitOptions" size="sm" />
      </div>
    </template>

    <template v-else>
      <div class="info-note">
        <AppIcon name="info" :size="14" />
        <span>透明背景适合 PNG / WebP 输出；JPEG 不支持透明，透明区域会变成黑色。</span>
      </div>
    </template>
  </SectionCard>
</template>
