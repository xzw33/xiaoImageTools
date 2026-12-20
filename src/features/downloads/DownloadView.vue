<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import AppIcon from '@/components/AppIcon.vue'
import type { DownloadSummary, DownloadTargetCheck } from '@/lib/types'
import { useDownloadsStore } from '@/stores/downloads'
import { useScriptsStore } from '@/stores/scripts'
import { useUiStore } from '@/stores/ui'
import DownloadConfirmDialog from './DownloadConfirmDialog.vue'
import DownloadProgressDialog from './DownloadProgressDialog.vue'
import PlanPreviewDialog from './PlanPreviewDialog.vue'
import SourceFolderDialog from './SourceFolderDialog.vue'

type FolderDialogState = {
  title: string
  confirmLabel: string
  requiredSubfolders: string[]
  initialSegments: string[]
}

const store = useDownloadsStore()
const scripts = useScriptsStore()
const ui = useUiStore()

const folderDialog = ref<FolderDialogState | null>(null)
const folderPurpose = ref<'target' | 'manage'>('manage')
const pendingGroupNames = ref<string[]>([])
const pendingTarget = ref<{
  segments: string[]
  groupNames: string[]
  check: DownloadTargetCheck
} | null>(null)

const busy = computed(() => store.activeJobId !== null)
const showProgress = computed(() => store.activeOperation === 'download' && store.activeJobId !== null)
const selectedScript = computed(
  () => scripts.library.scripts.find((script) => script.id === store.selectedScriptId) ?? null,
)
const previewScript = computed(
  () => scripts.library.scripts.find((script) => script.id === store.payloadScriptId) ?? null,
)
const showPreview = computed(
  () =>
    store.payload !== null &&
    store.payloadId !== null &&
    previewScript.value !== null &&
    !folderDialog.value &&
    !pendingTarget.value &&
    !showProgress.value,
)
const rootName = computed(
  () => store.sourceRoot.split(/[\\/]/).filter(Boolean).pop() ?? '来源文件夹',
)
const destinationLabel = computed(() => {
  const segments = pendingTarget.value?.segments ?? []
  return [rootName.value, ...segments].join(' / ')
})
const resultScriptName = computed(
  () => scripts.library.scripts.find((script) => script.id === store.lastResultScriptId)?.name ?? '',
)

watch(
  () => scripts.library.scripts,
  (items) => {
    if (items.length === 0) return
    if (!items.some((script) => script.id === store.selectedScriptId)) {
      store.selectedScriptId = items[0].id
    }
  },
  { immediate: true },
)

watch(
  () => store.selectedScriptId,
  (scriptId) => {
    if (store.payload && store.payloadScriptId !== scriptId) store.clearPayload()
  },
)

async function runSelectedScript() {
  const script = selectedScript.value
  if (!script || busy.value) return
  pendingGroupNames.value = []
  await store.runScript(script.id)
}

async function retryPreview() {
  const scriptId = store.payloadScriptId ?? store.selectedScriptId
  if (!scriptId || busy.value) return
  await store.runScript(scriptId)
}

function closePreview() {
  if (!busy.value) store.clearPayload()
}

function chooseTargetFolder(groupNames: string[]) {
  const payload = store.payload
  if (!payload) return
  pendingGroupNames.value = [...groupNames]
  folderPurpose.value = 'target'
  folderDialog.value = {
    title: '选择下载文件夹',
    confirmLabel: '使用此文件夹',
    requiredSubfolders: payload.groups.length > 1 ? [...groupNames] : [],
    initialSegments: [],
  }
}

function openFolderManager() {
  folderPurpose.value = 'manage'
  folderDialog.value = {
    title: '来源文件夹管理',
    confirmLabel: '完成',
    requiredSubfolders: [],
    initialSegments: [],
  }
}

function cancelFolderDialog() {
  folderDialog.value = null
}

async function confirmFolder(segments: string[]) {
  const purpose = folderPurpose.value
  folderDialog.value = null
  if (purpose === 'manage') return
  const payload = store.payload
  const payloadId = store.payloadId
  if (!payload || !payloadId) return
  const groupNames = [...pendingGroupNames.value]
  const check = await store.checkTarget(payloadId, groupNames, segments)
  if (!check) return
  if (check.missingFolders.length > 0) {
    ui.notify(`缺少组文件夹：${check.missingFolders.join('、')}`, 'error')
    folderDialog.value = {
      title: '选择下载文件夹',
      confirmLabel: '使用此文件夹',
      requiredSubfolders: payload.groups.length > 1 ? groupNames : [],
      initialSegments: segments,
    }
    return
  }
  pendingTarget.value = { segments, groupNames, check }
}

function backToFolder() {
  const pending = pendingTarget.value
  if (!pending) return
  pendingTarget.value = null
  folderPurpose.value = 'target'
  folderDialog.value = {
    title: '选择下载文件夹',
    confirmLabel: '使用此文件夹',
    requiredSubfolders:
      (store.payload?.groups.length ?? 0) > 1 ? [...pending.groupNames] : [],
    initialSegments: [...pending.segments],
  }
}

function resultTone(summary: DownloadSummary) {
  if (summary.cancelled) return 'cancelled'
  if (summary.failed > 0) return 'partial'
  return 'success'
}

function resultTitle(summary: DownloadSummary) {
  if (summary.cancelled) return '下载已取消'
  if (summary.failed > 0) return '下载完成，但有图片失败'
  return '下载完成'
}

async function confirmDownload(overwrite: boolean) {
  const pending = pendingTarget.value
  const payloadId = store.payloadId
  if (!pending || !payloadId) return
  pendingTarget.value = null
  const summary = await store.startDownload(
    payloadId,
    pending.groupNames,
    pending.segments,
    overwrite,
  )
  if (!summary) return
  store.clearPayload()
  if (summary.cancelled) {
    ui.notify('下载已取消，已完成图片已保留', 'info')
  } else if (summary.failed > 0) {
    ui.notify(`下载完成：成功 ${summary.succeeded}，失败 ${summary.failed}`, 'info')
  } else if (summary.skipped > 0) {
    ui.notify(`下载完成：成功 ${summary.succeeded}，跳过 ${summary.skipped}`, 'info')
  } else {
    ui.notify(`下载完成：${summary.succeeded} 张图片`, 'success')
  }
}

function goToScripts() {
  ui.goTo('scripts')
}

function goToPreferences() {
  ui.goTo('preferences')
}

onMounted(async () => {
  await Promise.all([store.load(), scripts.load()])
})
</script>

<template>
  <div class="page-view downloads-page">
    <section class="page-section">
      <div class="page-section-head downloads-head">
        <div>
          <h3>图片下载</h3>
          <p>选择已上传的脚本并执行，接收标准 JSON 数据；本页只负责下载 groups[].images[] 中的图片，并按其中的组名与文件名处理。脚本管理在独立页面。</p>
        </div>
      </div>

      <div v-if="store.sourceRootError" class="download-inline-error download-source-error">
        <AppIcon name="alert" :size="13" />
        <span>来源文件夹不可用：{{ store.sourceRootError }}</span>
        <button type="button" class="btn btn-secondary btn-xs" @click="goToPreferences">前往偏好设置</button>
      </div>

      <div v-if="store.lastSummary" class="download-result-banner" :class="resultTone(store.lastSummary)">
        <AppIcon
          :name="store.lastSummary.cancelled ? 'info' : store.lastSummary.failed > 0 ? 'alert' : 'check'"
          :size="18"
        />
        <div class="download-result-text">
          <strong>结果{{ resultScriptName ? ` · ${resultScriptName}` : '' }}</strong>
          <span>
            成功 {{ store.lastSummary.succeeded }} · 跳过 {{ store.lastSummary.skipped }} · 失败 {{ store.lastSummary.failed }}
            <template v-if="store.lastSummary.elapsedMs"> · {{ store.lastSummary.elapsedMs }} ms</template>
          </span>
        </div>
        <button type="button" class="btn btn-ghost btn-xs" @click="store.lastSummary = null">关闭</button>
      </div>

      <div v-if="scripts.loading && !scripts.loaded" class="download-empty">
        <AppIcon name="loader" :size="22" class="spin" />
        <p>正在读取脚本库…</p>
      </div>

      <div v-else-if="scripts.library.scripts.length === 0" class="download-empty">
        <div class="role-empty-icon"><AppIcon name="code" :size="22" /></div>
        <strong>还没有可用脚本</strong>
        <p>
          请先到“脚本管理”上传 JavaScript 脚本并填写入口链接、允许域名。脚本返回标准 JSON 后，这里才能选择并下载图片。
        </p>
        <div class="download-empty-actions">
          <button type="button" class="btn btn-primary btn-sm" @click="goToScripts">
            <AppIcon name="code" :size="14" />前往脚本管理
          </button>
        </div>
      </div>

      <template v-else>
        <p v-if="scripts.error" class="download-inline-error">
          <AppIcon name="alert" :size="13" />{{ scripts.error }}
        </p>
        <p v-if="store.error" class="download-inline-error">
          <AppIcon name="alert" :size="13" />{{ store.error }}
        </p>

        <div class="download-script-picker">
          <div class="field">
            <label class="field-label" for="download-script-select">选择脚本</label>
            <div class="download-script-select-row">
              <select id="download-script-select" v-model="store.selectedScriptId" class="input" :disabled="busy">
                <option v-for="script in scripts.library.scripts" :key="script.id" :value="script.id">
                  {{ script.name }}
                </option>
              </select>
              <button type="button" class="btn btn-primary btn-sm" :disabled="!selectedScript || busy" @click="runSelectedScript">
                <AppIcon
                  :name="store.activeScriptId === selectedScript?.id && store.activeOperation === 'parse' ? 'loader' : 'play'"
                  :size="14"
                  :class="{ spin: store.activeScriptId === selectedScript?.id && store.activeOperation === 'parse' }"
                />
                {{ store.activeScriptId === selectedScript?.id && store.activeOperation === 'parse' ? '执行中…' : '执行脚本' }}
              </button>
              <button
                v-if="store.activeOperation === 'parse' && store.activeScriptId"
                type="button"
                class="btn btn-secondary btn-sm"
                @click="store.cancelActive()"
              >
                <AppIcon name="x" :size="14" />取消执行
              </button>
            </div>
            <p v-if="selectedScript" class="download-script-picker-meta">
              <span :title="selectedScript.sourceUrl">入口链接：{{ selectedScript.sourceUrl }}</span>
              <span>允许域名：{{ selectedScript.allowedHosts.join('、') }}</span>
            </p>
            <p class="field-hint">脚本由“脚本管理”维护；本页不编辑脚本，也不会解析网页。执行后显示标准 JSON 中的图片清单。</p>
          </div>
        </div>

        <div class="download-ready-note">
          <AppIcon name="info" :size="14" />
          <span>返回数据中的组名用于文件夹映射，image.fileName 用于最终文件名；下载前会检查目标文件夹和同名冲突。</span>
        </div>
      </template>
    </section>

    <SourceFolderDialog
      v-if="folderDialog"
      :title="folderDialog.title"
      :confirm-label="folderDialog.confirmLabel"
      :required-subfolders="folderDialog.requiredSubfolders"
      :initial-segments="folderDialog.initialSegments"
      @cancel="cancelFolderDialog"
      @confirm="confirmFolder"
    />
    <PlanPreviewDialog
      v-if="showPreview && store.payload && previewScript"
      :payload="store.payload"
      :script="previewScript"
      :busy="busy"
      @close="closePreview"
      @retry="retryPreview"
      @choose-folder="chooseTargetFolder"
    />
    <DownloadConfirmDialog
      v-if="pendingTarget && store.payload"
      :payload="store.payload"
      :group-names="pendingTarget.groupNames"
      :destination-label="destinationLabel"
      :check="pendingTarget.check"
      :busy="busy"
      @back="backToFolder"
      @confirm="confirmDownload"
    />
    <DownloadProgressDialog v-if="showProgress" />
  </div>
</template>
