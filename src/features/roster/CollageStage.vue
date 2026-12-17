<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, reactive, ref } from 'vue'
import AppIcon from '@/components/AppIcon.vue'
import { useCompositeStore } from '@/stores/composite'
import { useRosterStore } from '@/stores/roster'
import { containRect, dragDeltaToOffsetDelta, outputRectToDisplay, watermarkRectInOutput } from '@/lib/coordinate'
import type { Size } from '@/lib/types'
import { previewComposite } from '@/features/composite/useComposite'

const composite = useCompositeStore()
const roster = useRosterStore()

const canvasEl = ref<HTMLDivElement | null>(null)
const containerSize = reactive<Size>({ width: 0, height: 0 })
let resizeObserver: ResizeObserver | null = null

onMounted(() => {
  if (!canvasEl.value) return
  resizeObserver = new ResizeObserver((entries) => {
    const rect = entries[0].contentRect
    containerSize.width = rect.width
    containerSize.height = rect.height
  })
  resizeObserver.observe(canvasEl.value)
})

onBeforeUnmount(() => resizeObserver?.disconnect())

const displaySize = computed<Size>(() => {
  if (!composite.previewSize) return { width: 0, height: 0 }
  const rect = containRect(containerSize, composite.previewSize)
  return { width: rect.width, height: rect.height }
})

const frameStyle = computed(() => ({
  width: `${displaySize.value.width}px`,
  height: `${displaySize.value.height}px`,
}))

const outputSize = computed<Size>(() => {
  if (roster.result) return { width: roster.result.width, height: roster.result.height }
  return composite.outputSize ?? composite.previewSize ?? { width: 0, height: 0 }
})

const overlayStyle = computed(() => {
  const wm = composite.config.watermark
  if (!wm || !composite.previewSize || displaySize.value.width <= 0) return null
  const out = outputSize.value
  const rectOut = watermarkRectInOutput({
    output: out,
    watermarkNatural: composite.watermarkMeta,
    scale: wm.scale,
    anchor: wm.anchor,
    offset: wm.offset,
  })
  const rect = outputRectToDisplay(rectOut, out, displaySize.value)
  if (rect.width <= 0 || rect.height <= 0) return null
  return {
    left: `${rect.x}px`,
    top: `${rect.y}px`,
    width: `${rect.width}px`,
    height: `${rect.height}px`,
  }
})

const dragging = ref(false)
let dragOrigin = { x: 0, y: 0, offsetX: 0, offsetY: 0 }

function onPointerDown(event: PointerEvent) {
  const wm = composite.config.watermark
  if (!wm) return
  dragging.value = true
  dragOrigin = { x: event.clientX, y: event.clientY, offsetX: wm.offset.x, offsetY: wm.offset.y }
  ;(event.currentTarget as HTMLElement).setPointerCapture(event.pointerId)
  event.preventDefault()
}

function onPointerMove(event: PointerEvent) {
  const wm = composite.config.watermark
  if (!dragging.value || !wm) return
  const delta = dragDeltaToOffsetDelta(
    { dx: event.clientX - dragOrigin.x, dy: event.clientY - dragOrigin.y },
    outputSize.value,
    displaySize.value,
    wm.anchor,
  )
  wm.offset.x = dragOrigin.offsetX + delta.x
  wm.offset.y = dragOrigin.offsetY + delta.y
}

function onPointerUp(event: PointerEvent) {
  if (!dragging.value) return
  dragging.value = false
  try {
    ;(event.currentTarget as HTMLElement).releasePointerCapture(event.pointerId)
  } catch {
    // ignore
  }
}

const busy = computed(
  () => composite.status === 'previewing' || roster.generating,
)
</script>

<template>
  <div class="preview-stage">
    <div ref="canvasEl" class="preview-canvas">
      <template v-if="roster.result && composite.previewUrl && displaySize.width > 0">
        <div class="preview-frame" :style="frameStyle">
          <img class="preview-image" :src="composite.previewUrl" alt="角色拼图结果" draggable="false" />
          <div
            v-if="overlayStyle"
            class="wm-overlay"
            :class="{ dragging }"
            :style="overlayStyle"
            title="拖拽调整水印位置"
            @pointerdown="onPointerDown"
            @pointermove="onPointerMove"
            @pointerup="onPointerUp"
            @pointercancel="onPointerUp"
          >
            <span class="wm-overlay-label">
              <AppIcon name="move" :size="11" />
              {{ composite.config.watermark?.tiling ? '平铺水印' : '水印' }}
            </span>
          </div>
        </div>
      </template>

      <div v-else-if="!roster.result" class="stage-center">
        <div class="collage-empty">
          <div class="collage-empty-icon"><AppIcon name="grid" :size="24" /></div>
          <span>生成后在此预览拼图</span>
          <small>输入名单并点击“生成结果”；右侧可调整布局、背景、水印与输出</small>
        </div>
      </div>

      <div v-else-if="composite.error && !composite.previewUrl" class="stage-center">
        <div class="stage-error-card">
          <div class="stage-error-icon"><AppIcon name="alert" :size="22" /></div>
          <h3>无法生成预览</h3>
          <p>{{ composite.error.message }}</p>
          <button type="button" class="btn btn-secondary" @click="previewComposite">
            <AppIcon name="refresh" :size="15" />重试
          </button>
        </div>
      </div>

      <div v-else class="stage-center">
        <div class="preview-loading">
          <AppIcon name="loader" :size="26" class="spin" />
          <p>{{ roster.generating ? '正在生成拼图…' : '正在生成预览…' }}</p>
        </div>
      </div>
    </div>

    <div v-if="composite.error && composite.previewUrl" class="stage-banner">
      <AppIcon name="alert" :size="15" />
      <span>预览失败：{{ composite.error.message }}</span>
      <button type="button" class="banner-close" title="关闭" @click="composite.error = null">
        <AppIcon name="x" :size="13" />
      </button>
    </div>

    <div v-if="busy && composite.previewUrl" class="stage-chip">
      <AppIcon name="loader" :size="13" class="spin" />更新中
    </div>
  </div>
</template>
