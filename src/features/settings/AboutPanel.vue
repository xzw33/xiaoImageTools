<script setup lang="ts">
import { computed } from 'vue'
import AppIcon from '@/components/AppIcon.vue'
import SectionCard from '@/components/SectionCard.vue'
import { useUpdateStore } from '@/stores/update'

const update = useUpdateStore()

const points = [
  '大图数据永不跨 IPC，预览使用后端代理图',
  '前端零像素合成，不创建 ImageData / OffscreenCanvas',
  'CPU 密集任务全部放入阻塞线程池',
  'jobId + CancellationToken 支持随时取消',
  '进度通过 Channel 流式推送，不广播',
  'crates/core 独立于 Tauri，可独立单测',
]

const statusLabel = computed(() => {
  switch (update.status) {
    case 'checking':
      return '检查中'
    case 'available':
      return '有可用更新'
    case 'downloading':
      return '下载中'
    case 'installing':
      return '安装中'
    case 'up-to-date':
      return '已是最新'
    case 'error':
      return update.info ? '更新失败' : '检查失败'
    default:
      return '未检查'
  }
})

const statusTone = computed(() => {
  if (update.status === 'error') return 'error'
  if (update.status === 'available') return 'accent'
  if (update.status === 'up-to-date') return 'ok'
  return ''
})

const lastCheckedLabel = computed(() => {
  if (!update.lastCheckedAt) return '尚未检查'
  return new Date(update.lastCheckedAt).toLocaleTimeString('zh-CN', { hour12: false })
})
</script>

<template>
  <div class="panel-sections">
    <SectionCard title="软件更新" subtitle="自动检查并安装新版本" icon="download">
      <div class="update-panel">
        <div class="update-panel-row">
          <div>
            <div class="field-label">当前版本</div>
            <p class="field-hint">xiaoImageTools v{{ update.currentVersion || '0.2.4' }}</p>
          </div>
          <span class="tag" :class="statusTone">{{ statusLabel }}</span>
        </div>

        <div v-if="update.status === 'available' && update.info" class="update-available">
          <AppIcon name="sparkles" :size="18" />
          <div>
            <strong>发现新版本 v{{ update.info.version }}</strong>
            <span>自动下载、安装并重启应用</span>
          </div>
          <button type="button" class="btn btn-primary btn-xs" @click="update.installUpdate()">
            立即更新
          </button>
        </div>

        <div v-if="update.inProgress" class="upd-progress">
          <div class="upd-progress-head">
            <span>{{ update.status === 'downloading' ? '正在下载更新…' : '正在安装更新…' }}</span>
            <span v-if="update.percent != null">{{ update.percent }}%</span>
          </div>
          <div class="upd-progress-track">
            <div
              class="upd-progress-fill"
              :style="{ width: (update.percent != null ? update.percent : 35) + '%' }"
            />
          </div>
        </div>

        <p v-if="update.error" class="update-error">
          <AppIcon name="alert" :size="13" /><span>{{ update.error }}</span>
        </p>

        <button
          type="button"
          class="btn btn-secondary btn-block"
          :disabled="update.busy"
          @click="update.checkForUpdates()"
        >
          <AppIcon
            :name="update.status === 'checking' ? 'loader' : 'refresh'"
            :size="15"
            :class="{ spin: update.status === 'checking' }"
          />
          {{ update.status === 'checking' ? '正在检查更新…' : '检查更新' }}
        </button>
        <p class="field-hint">
          启动时自动检查，新版本发布后会在应用内弹窗提示。上次检查：{{ lastCheckedLabel }}
        </p>
      </div>
    </SectionCard>

    <SectionCard title="设计要点" icon="check">
      <ul class="check-list">
        <li v-for="point in points" :key="point">
          <AppIcon name="check" :size="13" />
          <span>{{ point }}</span>
        </li>
      </ul>
    </SectionCard>

    <SectionCard title="模块结构" icon="layers">
      <div class="tree">
        <div><strong>crates/core</strong><span>布局 · 合成 · 水印 · 编码 · 截图 · 下载脚本</span></div>
        <div><strong>src-tauri</strong><span>薄适配层 · commands · JobRegistry</span></div>
        <div><strong>src</strong><span>features · stores · composables · UI</span></div>
      </div>
    </SectionCard>
  </div>
</template>
