<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted } from 'vue'
import AppIcon from '@/components/AppIcon.vue'
import { formatBytes, useUpdateStore } from '@/stores/update'

const store = useUpdateStore()

const info = computed(() => store.info)
const closable = computed(() => !store.inProgress)
const percentText = computed(() => (store.percent != null ? `${store.percent}%` : ''))
const sizeText = computed(() => {
  if (store.status === 'installing') return ''
  const dl = formatBytes(store.downloadedBytes)
  if (store.downloadedBytes <= 0 && !store.totalBytes) return ''
  return store.totalBytes ? `${dl} / ${formatBytes(store.totalBytes)}` : dl
})
const notes = computed(() => info.value?.body?.trim() || '修复问题并提升稳定性。')
const dateText = computed(() => {
  if (!info.value?.date) return ''
  const d = new Date(info.value.date)
  return Number.isNaN(d.getTime()) ? '' : d.toLocaleDateString('zh-CN')
})

function onKeydown(event: KeyboardEvent) {
  if (event.key === 'Escape') store.dismissDialog()
}
onMounted(() => window.addEventListener('keydown', onKeydown))
onBeforeUnmount(() => window.removeEventListener('keydown', onKeydown))
</script>

<template>
  <Teleport to="body">
    <Transition name="upd">
      <div v-if="store.dialogOpen && info" class="upd-backdrop" @click.self="store.dismissDialog()">
        <section class="upd-dialog" role="dialog" aria-modal="true" aria-labelledby="upd-title">
          <button
            v-if="closable"
            type="button"
            class="icon-btn sm upd-close"
            title="稍后提醒"
            @click="store.dismissDialog()"
          >
            <AppIcon name="x" :size="16" />
          </button>

          <header class="upd-head">
            <div class="upd-icon"><AppIcon name="sparkles" :size="22" /></div>
            <div class="upd-head-text">
              <span class="upd-eyebrow">软件更新</span>
              <h3 id="upd-title">发现新版本 <span>v{{ info.version }}</span></h3>
              <p>当前版本 v{{ info.currentVersion }}</p>
            </div>
          </header>

          <div class="upd-notes">
            <div class="upd-notes-label">
              <span>更新内容</span>
              <span v-if="dateText">{{ dateText }}</span>
            </div>
            <div class="upd-notes-body">{{ notes }}</div>
          </div>

          <div v-if="store.inProgress" class="upd-progress">
            <div class="upd-progress-head">
              <span>{{ store.status === 'downloading' ? '正在下载更新…' : '正在安装更新…' }}</span>
              <span v-if="store.status === 'downloading' && percentText">
                {{ percentText }}<template v-if="sizeText"> · {{ sizeText }}</template>
              </span>
              <span v-else-if="sizeText">{{ sizeText }}</span>
            </div>
            <div
              class="upd-progress-track"
              :class="{
                indeterminate: store.status === 'downloading' && store.percent == null,
                installing: store.status === 'installing',
              }"
            >
              <div
                class="upd-progress-fill"
                :style="{
                  width:
                    store.status === 'installing'
                      ? '100%'
                      : store.percent != null
                        ? store.percent + '%'
                        : '35%',
                }"
              />
            </div>
            <p class="upd-progress-hint">
              {{
                store.status === 'downloading'
                  ? '下载完成后会自动校验签名并启动安装，应用随后重启。'
                  : '安装完成后应用会自动重启，请稍候…'
              }}
            </p>
          </div>

          <div v-if="store.error" class="upd-error">
            <AppIcon name="alert" :size="15" />
            <span>{{ store.error }}</span>
          </div>

          <footer v-if="!store.inProgress" class="upd-actions">
            <button type="button" class="btn btn-secondary" @click="store.dismissDialog()">
              {{ store.status === 'error' ? '关闭' : '稍后提醒' }}
            </button>
            <button type="button" class="btn btn-primary" @click="store.installUpdate()">
              <AppIcon :name="store.status === 'error' ? 'refresh' : 'download'" :size="15" />
              {{ store.status === 'error' ? '重试更新' : '立即更新' }}
            </button>
          </footer>
        </section>
      </div>
    </Transition>
  </Teleport>
</template>
