<script setup lang="ts">
import SectionCard from '@/components/SectionCard.vue'
import SegmentedControl from '@/components/SegmentedControl.vue'
import SliderField from '@/components/SliderField.vue'
import { useRosterStore } from '@/stores/roster'
import type { CollageLayoutMode, FitMode } from '@/lib/types'

const store = useRosterStore()

const modeOptions: { label: string; value: CollageLayoutMode; hint: string }[] = [
  { label: '竖向', value: 'vertical', hint: '每行 1 张，向下排列' },
  { label: '横向', value: 'horizontal', hint: '所有图片排成一行' },
  { label: '换行', value: 'wrap', hint: '按设置的列数自动换行' },
]

const fitOptions: { label: string; value: FitMode; hint: string }[] = [
  { label: '适应', value: 'contain', hint: '保持比例完整显示' },
  { label: '填充', value: 'cover', hint: '保持比例铺满单元格并居中裁剪' },
  { label: '拉伸', value: 'stretch', hint: '不保持比例直接铺满单元格' },
]
</script>

<template>
  <SectionCard title="拼图布局" subtitle="排列方式、画布尺寸与单元格" icon="grid">
    <div class="field">
      <div class="field-head">
        <label class="field-label">布局方式</label>
      </div>
      <SegmentedControl v-model="store.layout.mode" :options="modeOptions" />
      <p class="field-hint">{{ modeOptions.find((o) => o.value === store.layout.mode)?.hint }}</p>
    </div>

    <div v-if="store.layout.mode === 'wrap'" class="field">
      <div class="field-head">
        <label class="field-label">每行列数</label>
        <span class="field-meta">超过列数后换行</span>
      </div>
      <div class="input-unit">
        <input type="number" min="1" max="50" v-model.number="store.layout.columns" />
        <span>列</span>
      </div>
    </div>

    <div class="field two-col">
      <label class="mini-field">
        <span>画布宽度</span>
        <div class="input-unit">
          <input type="number" min="1" max="20000" v-model.number="store.layout.width" />
          <span>px</span>
        </div>
      </label>
      <label class="mini-field">
        <span>画布高度</span>
        <div class="input-unit">
          <input type="number" min="1" max="20000" v-model.number="store.layout.height" />
          <span>px</span>
        </div>
      </label>
    </div>

    <div class="field">
      <div class="field-head"><label class="field-label">单元格间距</label></div>
      <SliderField v-model="store.layout.gap" :min="0" :max="200" :step="1" suffix="px" />
    </div>

    <div class="field">
      <div class="field-head"><label class="field-label">画布外边距</label></div>
      <SliderField v-model="store.layout.padding" :min="0" :max="200" :step="1" suffix="px" />
    </div>

    <div class="field">
      <div class="field-head">
        <label class="field-label">图片适应方式</label>
      </div>
      <SegmentedControl v-model="store.layout.fit" :options="fitOptions" />
      <p class="field-hint">修改布局后会自动重新生成拼接结果，背景与水印设置保持不变。</p>
    </div>
  </SectionCard>
</template>
