<script setup lang="ts">
import { computed } from 'vue'
import AppIcon from '@/components/AppIcon.vue'
import { useDownloadsStore } from '@/stores/downloads'

const store = useDownloadsStore()

const percent = computed(() => {
  if (store.totalFiles <= 0) return 0
  return Math.min(100, Math.round((store.completedFiles / store.totalFiles) * 100))
})
const failures = computed(() =>
  store.fileResults.filter((result) => result.outcome === 'failed').slice(0, 5),
)
const isCancelling = computed(() => store.progressMessage === '正在取消…')
</script>

<template>
  <Teleport to="body">
    <div class="download-modal-backdrop">
      <section class="download-modal download-progress-dialog" role="dialog" aria-modal="true" aria-labelledby="download-progress-title">
        <header class="download-modal-head">
          <div>
            <span class="download-eyebrow">下载中</span>
            <h3 id="download-progress-title">{{ store.progressMessage || '正在下载…' }}</h3>
            <p>请保持应用运行；已完成文件会保留，取消只停止后续文件。</p>
          </div>
          <AppIcon name="loader" :size="22" class="spin download-progress-spinner" />
        </header>

        <div class="download-progress-count">
          <strong>{{ store.completedFiles }}</strong>
          <span>/ {{ store.totalFiles }} 个文件</span>
          <small>{{ percent }}%</small>
        </div>
        <div class="download-progress-track">
          <div class="download-progress-fill" :style="{ width: `${percent}%` }" />
        </div>
        <div class="download-progress-stats">
          <span class="ok">成功 {{ store.succeeded }}</span>
          <span>跳过 {{ store.skipped }}</span>
          <span :class="{ danger: store.failed > 0 }">失败 {{ store.failed }}</span>
        </div>
        <p v-if="store.currentFile" class="download-current-file" :title="store.currentFile">
          当前：{{ store.currentFile }}
        </p>
        <div v-if="failures.length > 0" class="download-progress-failures">
          <div v-for="failure in failures" :key="`${failure.groupName}/${failure.fileName}`">
            <AppIcon name="alert" :size="12" />
            <span>{{ failure.fileName }}</span>
            <small>{{ failure.message }}</small>
          </div>
        </div>

        <footer class="download-modal-footer">
          <span class="download-progress-hint">保留同目录中的其他文件</span>
          <button
            type="button"
            class="btn btn-secondary btn-sm"
            :disabled="isCancelling"
            @click="store.cancelActive()"
          >
            <AppIcon name="x" :size="14" />{{ isCancelling ? '正在取消…' : '取消下载' }}
          </button>
        </footer>
      </section>
    </div>
  </Teleport>
</template>
