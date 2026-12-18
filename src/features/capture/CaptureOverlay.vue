<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from 'vue'
import { convertFileSrc, invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { normalizeCompositeError } from '@/lib/types'
import type { CaptureOverlayContext, ScreenRect } from '@/lib/types'

type Edge = 'left' | 'right' | 'top' | 'bottom'

interface Selection {
  x: number
  y: number
  width: number
  height: number
}

const MIN_SELECTION = 2
const DRAG_THRESHOLD = 4
const EDGE_HIT = 8

const rootEl = ref<HTMLDivElement | null>(null)
const context = ref<CaptureOverlayContext | null>(null)
const sourceUrl = ref<string | null>(null)
const selection = ref<Selection | null>(null)
const locked = ref(false)
const dragging = ref(false)
const dragMode = ref<'pending' | 'manual' | 'edge' | 'move' | null>(null)
const activeEdge = ref<Edge | null>(null)
const hoverEdge = ref<Edge | null>(null)
const hoverInside = ref(false)
const submitting = ref(false)
const error = ref<string | null>(null)
let dragOrigin = { x: 0, y: 0 }
let clickCandidate: Selection | null = null
let resizeInitial: Selection | null = null
let moveInitial: Selection | null = null
let revealed = false
let activatedAt = 0
let unlistenActivate: (() => void) | null = null

const imageWidth = computed(() => context.value?.imageWidth ?? 0)
const imageHeight = computed(() => context.value?.imageHeight ?? 0)

const hasSelection = computed(() => {
  const sel = selection.value
  return sel !== null && sel.width >= MIN_SELECTION && sel.height >= MIN_SELECTION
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

const toolbarStyle = computed(() => {
  const sel = selection.value
  if (!sel) return {}
  return {
    left: `${sel.x + sel.width}px`,
    top: `${sel.y + sel.height}px`,
  }
})

const cursorStyle = computed(() => {
  if (dragging.value && dragMode.value === 'move') return 'grabbing'
  const edge = activeEdge.value ?? hoverEdge.value
  if (edge === 'left' || edge === 'right') return 'ew-resize'
  if (edge === 'top' || edge === 'bottom') return 'ns-resize'
  if (locked.value && hoverInside.value) return 'move'
  return 'crosshair'
})

function rootMetrics(): DOMRect {
  return rootEl.value!.getBoundingClientRect()
}

function fullMonitorSelection(): Selection {
  const rect = rootMetrics()
  return { x: 0, y: 0, width: rect.width, height: rect.height }
}

function physicalToCss(rect: ScreenRect): Selection {
  const ctx = context.value
  const root = rootMetrics()
  const sx = root.width / ctx!.imageWidth
  const sy = root.height / ctx!.imageHeight
  return {
    x: rect.x * sx,
    y: rect.y * sy,
    width: rect.width * sx,
    height: rect.height * sy,
  }
}

/** 未锁定选区时，按鼠标位置选择 Z 序最前的应用窗口；无应用则整块显示器 */
function selectionAtPoint(point: { x: number; y: number }): Selection {
  const ctx = context.value
  if (!ctx) return fullMonitorSelection()
  const root = rootMetrics()
  const ix = (point.x * ctx.imageWidth) / root.width
  const iy = (point.y * ctx.imageHeight) / root.height
  for (const win of ctx.windows) {
    if (ix >= win.x && ix < win.x + win.width && iy >= win.y && iy < win.y + win.height) {
      return physicalToCss(win)
    }
  }
  return fullMonitorSelection()
}

const pixelRect = computed(() => {
  const sel = selection.value
  const ctx = context.value
  if (!sel || !ctx || ctx.imageWidth <= 0 || ctx.imageHeight <= 0) return null
  const root = rootMetrics()
  if (root.width <= 0 || root.height <= 0) return null
  const sx = ctx.imageWidth / root.width
  const sy = ctx.imageHeight / root.height
  const left = Math.max(0, Math.floor(sel.x * sx))
  const top = Math.max(0, Math.floor(sel.y * sy))
  const right = Math.min(ctx.imageWidth, Math.ceil((sel.x + sel.width) * sx))
  const bottom = Math.min(ctx.imageHeight, Math.ceil((sel.y + sel.height) * sy))
  return { x: left, y: top, width: right - left, height: bottom - top }
})

const pixelSizeLabel = computed(() => {
  const rect = pixelRect.value
  if (!rect || rect.width <= 0 || rect.height <= 0) return ''
  return `${rect.width} × ${rect.height} px`
})

function localPoint(event: PointerEvent): { x: number; y: number } {
  const rect = rootMetrics()
  return {
    x: Math.min(rect.width, Math.max(0, event.clientX - rect.left)),
    y: Math.min(rect.height, Math.max(0, event.clientY - rect.top)),
  }
}

function normalizedRect(a: { x: number; y: number }, b: { x: number; y: number }): Selection {
  return {
    x: Math.min(a.x, b.x),
    y: Math.min(a.y, b.y),
    width: Math.abs(b.x - a.x),
    height: Math.abs(b.y - a.y),
  }
}

function pointInsideSelection(point: { x: number; y: number }): boolean {
  const sel = selection.value
  if (!sel) return false
  return (
    point.x >= sel.x &&
    point.x <= sel.x + sel.width &&
    point.y >= sel.y &&
    point.y <= sel.y + sel.height
  )
}

function detectEdge(point: { x: number; y: number }): Edge | null {
  const sel = selection.value
  if (!sel) return null
  const candidates: { edge: Edge; dist: number }[] = []
  const withinY = point.y >= sel.y - EDGE_HIT && point.y <= sel.y + sel.height + EDGE_HIT
  const withinX = point.x >= sel.x - EDGE_HIT && point.x <= sel.x + sel.width + EDGE_HIT
  if (withinY) {
    const dl = Math.abs(point.x - sel.x)
    if (dl <= EDGE_HIT) candidates.push({ edge: 'left', dist: dl })
    const dr = Math.abs(point.x - (sel.x + sel.width))
    if (dr <= EDGE_HIT) candidates.push({ edge: 'right', dist: dr })
  }
  if (withinX) {
    const dt = Math.abs(point.y - sel.y)
    if (dt <= EDGE_HIT) candidates.push({ edge: 'top', dist: dt })
    const db = Math.abs(point.y - (sel.y + sel.height))
    if (db <= EDGE_HIT) candidates.push({ edge: 'bottom', dist: db })
  }
  candidates.sort((a, b) => a.dist - b.dist)
  return candidates[0]?.edge ?? null
}

function onPointerDown(event: PointerEvent) {
  if (event.button !== 0 || submitting.value || !context.value || !sourceUrl.value) return
  const point = localPoint(event)
  error.value = null

  if (selection.value) {
    const edge = detectEdge(point)
    if (edge) {
      activeEdge.value = edge
      hoverEdge.value = edge
      dragging.value = true
      dragMode.value = 'edge'
      dragOrigin = point
      resizeInitial = { ...selection.value }
      locked.value = true
      rootEl.value?.setPointerCapture(event.pointerId)
      event.preventDefault()
      return
    }
  }

  if (locked.value) {
    if (pointInsideSelection(point)) {
      dragging.value = true
      dragMode.value = 'move'
      dragOrigin = point
      moveInitial = selection.value ? { ...selection.value } : null
      activeEdge.value = null
      hoverEdge.value = null
      hoverInside.value = true
      rootEl.value?.setPointerCapture(event.pointerId)
      event.preventDefault()
      return
    }
    locked.value = false
  }

  clickCandidate = selectionAtPoint(point)
  selection.value = clickCandidate
  dragging.value = true
  dragMode.value = 'pending'
  dragOrigin = point
  activeEdge.value = null
  hoverEdge.value = null
  hoverInside.value = false
  rootEl.value?.setPointerCapture(event.pointerId)
  event.preventDefault()
}

function onPointerMove(event: PointerEvent) {
  const point = localPoint(event)

  if (!dragging.value) {
    if (!locked.value) {
      if (context.value && sourceUrl.value) {
        selection.value = selectionAtPoint(point)
      }
      hoverEdge.value = null
      hoverInside.value = false
    } else {
      hoverEdge.value = detectEdge(point)
      hoverInside.value = !hoverEdge.value && pointInsideSelection(point)
    }
    return
  }

  if (dragMode.value === 'move' && moveInitial) {
    const root = rootMetrics()
    const maxX = Math.max(0, root.width - moveInitial.width)
    const maxY = Math.max(0, root.height - moveInitial.height)
    const x = Math.min(maxX, Math.max(0, moveInitial.x + point.x - dragOrigin.x))
    const y = Math.min(maxY, Math.max(0, moveInitial.y + point.y - dragOrigin.y))
    selection.value = { x, y, width: moveInitial.width, height: moveInitial.height }
    return
  }

  if (dragMode.value === 'edge' && activeEdge.value && resizeInitial) {
    const root = rootMetrics()
    const next = { ...resizeInitial }
    const right = resizeInitial.x + resizeInitial.width
    const bottom = resizeInitial.y + resizeInitial.height
    switch (activeEdge.value) {
      case 'left': {
        const x = Math.min(Math.max(0, point.x), right - MIN_SELECTION)
        next.x = x
        next.width = right - x
        break
      }
      case 'right': {
        const edgeX = Math.min(root.width, Math.max(resizeInitial.x + MIN_SELECTION, point.x))
        next.width = edgeX - resizeInitial.x
        break
      }
      case 'top': {
        const y = Math.min(Math.max(0, point.y), bottom - MIN_SELECTION)
        next.y = y
        next.height = bottom - y
        break
      }
      case 'bottom': {
        const edgeY = Math.min(root.height, Math.max(resizeInitial.y + MIN_SELECTION, point.y))
        next.height = edgeY - resizeInitial.y
        break
      }
    }
    selection.value = next
    return
  }

  const dx = Math.abs(point.x - dragOrigin.x)
  const dy = Math.abs(point.y - dragOrigin.y)
  if (dragMode.value === 'pending' && (dx >= DRAG_THRESHOLD || dy >= DRAG_THRESHOLD)) {
    dragMode.value = 'manual'
  }
  if (dragMode.value === 'manual') {
    selection.value = normalizedRect(dragOrigin, point)
  }
}

function onPointerUp(event: PointerEvent) {
  if (!dragging.value) return
  const mode = dragMode.value
  dragging.value = false
  dragMode.value = null
  if (rootEl.value?.hasPointerCapture(event.pointerId)) {
    rootEl.value.releasePointerCapture(event.pointerId)
  }

  if (mode === 'move') {
    moveInitial = null
    activeEdge.value = null
    locked.value = true
    const point = localPoint(event)
    hoverEdge.value = detectEdge(point)
    hoverInside.value = !hoverEdge.value && pointInsideSelection(point)
    return
  }

  if (mode === 'edge') {
    activeEdge.value = null
    resizeInitial = null
    const point = localPoint(event)
    hoverEdge.value = detectEdge(point)
    hoverInside.value = !hoverEdge.value && pointInsideSelection(point)
    locked.value = true
    return
  }

  if (mode === 'manual') {
    const sel = selection.value
    if (!sel || sel.width < MIN_SELECTION || sel.height < MIN_SELECTION) {
      selection.value = clickCandidate ?? fullMonitorSelection()
    }
    locked.value = true
    clickCandidate = null
    resizeInitial = null
    moveInitial = null
    activeEdge.value = null
    hoverInside.value = false
    return
  }

  const sel = clickCandidate ?? fullMonitorSelection()
  selection.value = sel
  locked.value = true
  clickCandidate = null
  hoverInside.value = true
}

function revealOverlay() {
  if (revealed) return
  revealed = true
  if (activatedAt > 0) console.debug('[capture] img->show start', performance.now() - activatedAt, 'ms')
  void nextTick()
    .then(() => invoke('show_capture_overlay'))
    .then(() => {
      if (context.value && !locked.value) {
        selection.value = physicalToCss(context.value.initialRect)
      }
      if (activatedAt > 0) console.debug('[capture] activated->shown', performance.now() - activatedAt, 'ms')
    })
    .catch((e) => {
      error.value = normalizeCompositeError(e).message
    })
}

function onImageLoad() {
  if (activatedAt > 0) console.debug('[capture] activated->img load', performance.now() - activatedAt, 'ms')
  revealOverlay()
}

function onImageError() {
  error.value = '无法加载屏幕截图'
  revealOverlay()
}

/** 进入一次截图：重置全部交互状态并拉取最新 context（窗口复用，每次都要清空旧状态） */
async function activate() {
  revealed = false
  activatedAt = performance.now()
  error.value = null
  submitting.value = false
  selection.value = null
  locked.value = false
  dragging.value = false
  dragMode.value = null
  activeEdge.value = null
  hoverEdge.value = null
  hoverInside.value = false
  clickCandidate = null
  resizeInitial = null
  moveInitial = null
  sourceUrl.value = null
  await nextTick()
  try {
    const ctx = await invoke<CaptureOverlayContext>('get_capture_overlay_context')
    context.value = ctx
    sourceUrl.value = convertFileSrc(ctx.sourcePath)
    selection.value = physicalToCss(ctx.initialRect)
  } catch (e) {
    // context 尚未就绪（预热态）时静默，等下一次 activate
    error.value = normalizeCompositeError(e).message
  }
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
  // 预热窗口在后台创建时也会挂载：仅注册监听，绝不主动 show（否则隐藏窗口会被弹出）
  unlistenActivate = await listen('capture-overlay:activate', () => {
    void activate()
  })
  // 兜底：若窗口是在截图请求之后才 ready（事件早于监听注册），state 里已有 context 则直接进入截图
  try {
    await invoke<CaptureOverlayContext>('get_capture_overlay_context')
    await activate()
  } catch {
    // 预热态 state 为空，保持隐藏静默等待事件
  }
})

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKeydown)
  unlistenActivate?.()
})
</script>

<template>
  <div
    ref="rootEl"
    class="capture-overlay"
    :style="{ cursor: cursorStyle }"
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

    <div v-if="selection" class="capture-overlay-drag" :style="selectionStyle">
      <span class="capture-overlay-handle left" />
      <span class="capture-overlay-handle right" />
      <span class="capture-overlay-handle top" />
      <span class="capture-overlay-handle bottom" />
    </div>

    <div v-if="sourceUrl && !locked" class="capture-overlay-hint">
      移动鼠标选择应用窗口 · 单击选中 · 按住拖动框选区域 · Esc 取消
    </div>

    <div
      v-if="selection && sourceUrl && hasSelection"
      class="capture-overlay-toolbar"
      :style="toolbarStyle"
      @pointerdown.stop
      @pointermove.stop
      @pointerup.stop
    >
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

    <div
      v-if="error"
      class="capture-overlay-error"
      @pointerdown.stop
      @pointermove.stop
      @pointerup.stop
    >
      <p>{{ error }}</p>
      <button type="button" class="capture-overlay-btn" @click="cancel">关闭</button>
    </div>
  </div>
</template>
