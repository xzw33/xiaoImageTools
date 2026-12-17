<script setup lang="ts">
import { ref } from 'vue'
import { convertFileSrc } from '@tauri-apps/api/core'
import AppIcon from '@/components/AppIcon.vue'
import { useCompositeStore } from '@/stores/composite'
import { useCaptureStore } from '@/stores/capture'
import { pickInputImages } from '../useComposite'
import { captureToInputs } from '@/features/capture/useCapture'

const store = useCompositeStore()
const capture = useCaptureStore()
const dragIndex = ref<number | null>(null)
const brokenPaths = ref<Set<string>>(new Set())

function fileName(path: string) {
  return path.split(/[\\/]/).pop() ?? path
}

function onDragStart(index: number, event: DragEvent) {
  dragIndex.value = index
  event.dataTransfer?.setData('text/plain', String(index))
  if (event.dataTransfer) event.dataTransfer.effectAllowed = 'move'
}

function onDragOver(index: number, event: DragEvent) {
  event.preventDefault()
  if (dragIndex.value === null || dragIndex.value === index) return
  store.moveInput(dragIndex.value, index)
  dragIndex.value = index
}

function onDrop(event: DragEvent) {
  event.preventDefault()
  dragIndex.value = null
}

function onDragEnd() {
  dragIndex.value = null
}

function markBroken(path: string) {
  const next = new Set(brokenPaths.value)
  next.add(path)
  brokenPaths.value = next
}
</script>

<template>
  <header v-if="store.config.inputs.length > 0" class="input-queue">
    <div class="queue-head">
      <div class="queue-title">
        <AppIcon name="layers" :size="15" />
        <span>素材队列</span>
        <span class="count-pill">{{ store.config.inputs.length }}</span>
        <span class="queue-hint">拖拽卡片调整顺序</span>
      </div>
      <div class="queue-actions">
        <button type="button" class="btn btn-ghost btn-sm" @click="pickInputImages">
          <AppIcon name="plus" :size="15" />添加
        </button>
        <button type="button" class="btn btn-ghost btn-sm" :disabled="capture.capturing" @click="captureToInputs">
          <AppIcon :name="capture.capturing ? 'loader' : 'camera'" :size="15" :class="{ spin: capture.capturing }" />截图
        </button>
        <button type="button" class="btn btn-ghost btn-sm danger-text" @click="store.clearInputs()">
          <AppIcon name="trash" :size="15" />清空
        </button>
      </div>
    </div>
    <div class="queue-track">
      <div
        v-for="(path, index) in store.config.inputs"
        :key="path"
        class="queue-item"
        :class="{ dragging: dragIndex === index }"
        draggable="true"
        @dragstart="onDragStart(index, $event)"
        @dragover="onDragOver(index, $event)"
        @drop="onDrop"
        @dragend="onDragEnd"
      >
        <div class="queue-thumb">
          <img
            v-if="!brokenPaths.has(path)"
            :src="convertFileSrc(path)"
            :alt="fileName(path)"
            draggable="false"
            @error="markBroken(path)"
          />
          <AppIcon v-else name="image" :size="22" />
          <span class="queue-index">{{ index + 1 }}</span>
          <button type="button" class="thumb-remove" title="移除" @click.stop="store.removeInput(index)">
            <AppIcon name="x" :size="12" />
          </button>
        </div>
        <div class="queue-name" :title="path">{{ fileName(path) }}</div>
      </div>
      <button type="button" class="queue-add" title="添加图片" @click="pickInputImages">
        <AppIcon name="plus" :size="20" />
        <span>添加</span>
      </button>
    </div>
  </header>
</template>
