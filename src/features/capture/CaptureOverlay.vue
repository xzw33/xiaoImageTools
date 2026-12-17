<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { convertFileSrc, invoke } from '@tauri-apps/api/core'
import { normalizeCompositeError } from '@/lib/types'

interface Selection {
  x: number
  y: number
  width: number
  height: number
}

const rootEl = ref<HTMLDivElement | null>(null)
const sourcePath = ref<string | null>(null)
const sourceUrl = ref<string | null>(null)
const imageWidth = ref(0)
const imageHeight = ref(0)
const selection = ref<Selection | null>(null)
const dragging = ref(false)
const submitting = ref(false)
const error = ref<string | null>(null)
let dragOrigin = { x: 0, y: 0 }

const hasSelection = computed(() => {
  const sel = selection.value
  return sel !== null && sel.width >= 2 && sel.height >= 2
})

const selectionStyle = computed(() => {
  const sel = selection.value
  if (!sel) return {}
  return {
    left: `${sel.x}px`,
    top: `${sel.y}px`,
    width: `${sel.width}px`,
    height: `${sel.height}px`,
  }
})

/** 将框选的视口坐标换算为整屏截图的像素矩形 */
const pixelRect = computed(() => {
  const sel = selection.value
  const root = rootEl.value
  if (!sel || !root || imageWidth.value <= 0 || imageHeight.value <= 0) return null
  const rect = root.getBoundingClientRect()
  if (rect.width <= 0 || rect.height <= 0) return null
  const sx = imageWidth.value / rect.width
  const sy = imageHeight.value / rect.height
  const left = Math.max(0, Math.floor(sel.x * sx))
  const top = Math.max(0, Math.floor(sel.y * sy))
  const right = Math.min(imageWidth.value, Math.ceil((sel.x + sel.width) * sx))
  const bottom = Math.min(imageHeight.value, Math.ceil((sel.y + sel.height) * sy))
  return { x: left, y: top, width: right - left, height: bottom - top }
})

const pixelSizeLabel = computed(() => {
  const rect = pixelRect.value
  if (!rect || rect.width <= 0 || rect.height <= 0) return ''
  return `${rect.width} × ${rect.height} px`
})

function localPoint(event: PointerEvent): { x: number; y: number } {
  const rect = rootEl.value!.getBoundingClientRect()
  return {
    x: Math.min(rect.width, Math.max(0, event.clientX - rect.left)),
    y: Math.min(rect.height, Math.max(0, event.clientY - rect.top)),
  }
}

function onPointerDown(event: PointerEvent) {
  if (event.button !== 0 || submitting.value || !sourceUrl.value) return
  const point = localPoint(event)
  dragOrigin = point
  dragging.value = true
  error.value = null
  selection.value = { x: point.x, y: point.y, width: 0, height: 0 }
  rootEl.value?.setPointerCapture(event.pointerId)
  event.preventDefault()
}

function onPointerMove(event: PointerEvent) {
  if (!dragging.value) return
  const point = localPoint(event)
  selection.value = {
    x: Math.min(dragOrigin.x, point.x),
    y: Math.min(dragOrigin.y, point.y),
    width: Math.abs(point.x - dragOrigin.x),
    height: Math.abs(point.y - dragOrigin.y),
  }
}

function onPointerUp(event: PointerEvent) {
  if (!dragging.value) return
  dragging.value = false
  if (rootEl.value?.hasPointerCapture(event.pointerId)) {
    rootEl.value.releasePointerCapture(event.pointerId)
  }
  const sel = selection.value
  if (!sel || sel.width < 2 || sel.height < 2) selection.value = null
}

function onImageLoad(event: Event) {
  const img = event.target as HTMLImageElement
  imageWidth.value = img.naturalWidth
  imageHeight.value = img.naturalHeight
}

function onImageError() {
  error.value = '无法加载屏幕截图'
}

async function cancel() {
  try {
    await invoke('close_capture_overlay')
  } catch (e) {
    error.value = normalizeCompositeError(e).message
  }
}

async function confirm() {
  if (submitting.value) return
  const rect = pixelRect.value
  if (!rect || rect.width <= 0 || rect.height <= 0) return
  submitting.value = true
  error.value = null
  try {
    await invoke<string>('crop_capture_selection', rect)
    await invoke('close_capture_overlay')
  } catch (e) {
    error.value = normalizeCompositeError(e).message
    submitting.value = false
  }
}

function onKeydown(event: KeyboardEvent) {
  if (event.key === 'Escape') {
    event.preventDefault()
    void cancel()
  } else if (event.key === 'Enter') {
    event.preventDefault()
    void confirm()
  }
}

onMounted(async () => {
  window.addEventListener('keydown', onKeydown)
  try {
    const path = await invoke<string>('get_capture_overlay_source')
    sourcePath.value = path
    sourceUrl.value = convertFileSrc(path)
  } catch (e) {
    error.value = normalizeCompositeError(e).message
  }
})

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKeydown)
})
</script>

<template>
  <div
    ref="rootEl"
    class="capture-overlay"
    @pointerdown="onPointerDown"
    @pointermove="onPointerMove"
    @pointerup="onPointerUp"
    @pointercancel="onPointerUp"
  >
    <img
      v-if="sourceUrl"
      class="capture-overlay-shot"
      :src="sourceUrl"
      alt=""
      draggable="false"
      @load="onImageLoad"
      @error="onImageError"
    />

    <div v-if="!sourceUrl && !error" class="capture-overlay-message">正在准备截图…</div>

    <div v-if="sourceUrl && !selection" class="capture-overlay-veil" />
    <div v-if="selection" class="capture-overlay-drag" :style="selectionStyle" />

    <div v-if="sourceUrl && imageWidth > 0 && !selection" class="capture-overlay-hint">
      拖动鼠标框选截取区域 · Esc 取消
    </div>

    <div v-if="selection" class="capture-overlay-toolbar" @pointerdown.stop>
      <span class="capture-overlay-meta">{{ pixelSizeLabel || '请框选区域' }}</span>
      <button type="button" class="capture-overlay-btn" @click="cancel">
        取消 <kbd>Esc</kbd>
      </button>
      <button
        type="button"
        class="capture-overlay-btn primary"
        :disabled="!hasSelection || submitting"
        @click="confirm"
      >
        {{ submitting ? '截取中…' : '完成截取' }} <kbd>Enter</kbd>
      </button>
    </div>

    <div v-if="error" class="capture-overlay-error">
      <p>{{ error }}</p>
      <button type="button" class="capture-overlay-btn" @click="cancel">关闭</button>
    </div>
  </div>
</template>
