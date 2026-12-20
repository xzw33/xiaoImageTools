<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import AppIcon from '@/components/AppIcon.vue'
import ToggleSwitch from '@/components/ToggleSwitch.vue'
import SourceFolderDialog from '@/features/downloads/SourceFolderDialog.vue'
import { chooseRosterSourceDir, resolveRosterSourceDir } from '@/features/roster/useRosterSource'
import { useDownloadsStore } from '@/stores/downloads'
import { useUiStore } from '@/stores/ui'
import type { ThemePreference } from '@/lib/types'
import { normalizeCompositeError } from '@/lib/types'

const ui = useUiStore()
const folderStore = useDownloadsStore()
const closeToTray = computed({
  get: () => ui.closeToTray,
  set: (enabled: boolean) => ui.setCloseToTray(enabled),
})

const themes: { value: ThemePreference; title: string; description: string }[] = [
  { value: 'dark', title: '深色模式', description: '低亮度界面，适合长时间处理图片' },
  { value: 'light', title: '浅色模式', description: '明亮清爽，适合光线充足的环境' },
]

const resolvedSourceDir = ref('')
const sourceDirLoading = ref(false)
const sourceDirError = ref<string | null>(null)
const choosingSourceDir = ref(false)
const openingFolderDialog = ref(false)
const showFolderDialog = ref(false)
let sourceResolveSeq = 0

const shownSourceDir = computed(() => resolvedSourceDir.value || ui.rosterSourceDir || '')
const sourceDirLabel = computed(() => {
  if (sourceDirLoading.value) return '正在读取目录…'
  if (shownSourceDir.value) return shownSourceDir.value
  return '使用默认来源目录'
})

async function refreshRosterSourceDir() {
  const seq = ++sourceResolveSeq
  sourceDirLoading.value = true
  sourceDirError.value = null
  try {
    const dir = await resolveRosterSourceDir(ui.rosterSourceDir)
    if (seq !== sourceResolveSeq) return
    resolvedSourceDir.value = dir
  } catch (e) {
    if (seq !== sourceResolveSeq) return
    resolvedSourceDir.value = ''
    sourceDirError.value = normalizeCompositeError(e).message
  } finally {
    if (seq === sourceResolveSeq) sourceDirLoading.value = false
  }
}

watch(
  () => ui.rosterSourceDir,
  () => {
    void refreshRosterSourceDir()
  },
  { immediate: true },
)

async function chooseRosterSource() {
  choosingSourceDir.value = true
  try {
    const dir = await chooseRosterSourceDir()
    if (dir !== null) ui.setRosterSourceDir(dir)
  } catch (e) {
    ui.notify(`选择图片来源文件夹失败：${normalizeCompositeError(e).message}`, 'error')
  } finally {
    choosingSourceDir.value = false
  }
}

function restoreDefaultSourceDir() {
  ui.setRosterSourceDir(null)
}

async function openCreateFolderDialog() {
  if (openingFolderDialog.value) return
  openingFolderDialog.value = true
  try {
    await folderStore.refreshSourceRoot()
    if (folderStore.sourceRootError) {
      ui.notify(`无法打开来源文件夹：${folderStore.sourceRootError}`, 'error')
      return
    }
    showFolderDialog.value = true
  } finally {
    openingFolderDialog.value = false
  }
}
</script>

<template>
  <div class="page-view">
    <section class="page-section">
      <div class="page-section-head">
        <div>
          <h3>角色图片来源</h3>
          <p>“角色管理”里的图片选择器会递归读取该文件夹，并按子文件夹层级分类展示。</p>
        </div>
      </div>
      <div class="source-dir-card">
        <div class="source-dir-head">
          <div>
            <strong>来源文件夹</strong>
            <span>只读取图片，不会修改或删除来源目录里的文件。</span>
          </div>
          <span class="tag">{{ ui.rosterSourceDir === null ? '默认' : '自定义' }}</span>
        </div>
        <div class="path-box" :class="{ empty: !shownSourceDir }" :title="shownSourceDir">
          <AppIcon name="folder" :size="15" />
          <span class="path-text">{{ sourceDirLabel }}</span>
        </div>
        <p v-if="sourceDirError" class="source-dir-error">
          <AppIcon name="alert" :size="13" />
          <span>{{ sourceDirError }}</span>
        </p>
        <p v-else class="field-hint">
          支持 PNG、JPEG、WebP、BMP，并递归扫描所有子文件夹；未设置时使用
          <code>%APPDATA%/com.xiaotools.app/roster-source</code>。
        </p>
        <div class="path-actions">
          <button
            type="button"
            class="btn btn-secondary btn-sm"
            :disabled="choosingSourceDir"
            @click="chooseRosterSource"
          >
            <AppIcon name="folder" :size="14" />{{
              choosingSourceDir ? '选择中…' : '选择文件夹…'
            }}
          </button>
          <button
            type="button"
            class="btn btn-secondary btn-sm"
            :disabled="
              sourceDirLoading ||
              choosingSourceDir ||
              openingFolderDialog ||
              !resolvedSourceDir ||
              Boolean(sourceDirError)
            "
            @click="openCreateFolderDialog"
          >
            <AppIcon name="plus" :size="14" />{{
              openingFolderDialog ? '读取中…' : '新建文件夹…'
            }}
          </button>
          <button
            v-if="ui.rosterSourceDir !== null"
            type="button"
            class="btn btn-ghost btn-sm"
            :disabled="sourceDirLoading"
            @click="restoreDefaultSourceDir"
          >
            <AppIcon name="refresh" :size="14" />恢复默认
          </button>
        </div>
      </div>
    </section>

    <SourceFolderDialog
      v-if="showFolderDialog"
      title="在来源文件夹中创建文件夹"
      confirm-label="完成"
      @cancel="showFolderDialog = false"
      @confirm="showFolderDialog = false"
    />

    <section class="page-section">
      <div class="page-section-head">
        <div>
          <h3>外观</h3>
          <p>主题选择会保存在本地，下次启动自动恢复。</p>
        </div>
      </div>
      <div class="theme-grid">
        <button
          v-for="t in themes"
          :key="t.value"
          type="button"
          class="theme-option"
          :class="{ active: ui.theme === t.value }"
          @click="ui.setTheme(t.value)"
        >
          <div class="theme-preview" :class="t.value">
            <span class="tp-sidebar" />
            <span class="tp-body"><i /><i /><i /></span>
            <span class="tp-panel" />
          </div>
          <div class="theme-option-text">
            <strong>
              <AppIcon :name="t.value === 'dark' ? 'moon' : 'sun'" :size="15" />
              {{ t.title }}
            </strong>
            <span>{{ t.description }}</span>
          </div>
          <span v-if="ui.theme === t.value" class="theme-check"><AppIcon name="check" :size="13" /></span>
        </button>
      </div>
    </section>

    <section class="page-section">
      <div class="page-section-head">
        <div>
          <h3>窗口与托盘</h3>
          <p>选择点击主窗口关闭按钮后的行为。</p>
        </div>
      </div>
      <div class="pref-list">
        <div class="pref-row">
          <div>
            <strong>关闭时最小化到托盘</strong>
            <span>开启：关闭按钮仅隐藏主窗口，应用继续常驻系统托盘；关闭：直接退出应用。</span>
          </div>
          <ToggleSwitch v-model="closeToTray" />
        </div>
      </div>
    </section>

    <section class="page-section">
      <div class="page-section-head">
        <div>
          <h3>输出与预览</h3>
          <p>当前版本的固定策略，后续版本会开放为可配置项。</p>
        </div>
      </div>
      <div class="pref-list">
        <div class="pref-row">
          <div>
            <strong>预览代理图</strong>
            <span>长边不超过 800 px，WebP 无损，前端只加载代理图</span>
          </div>
          <span class="tag">固定</span>
        </div>
        <div class="pref-row">
          <div>
            <strong>预览防抖</strong>
            <span>配置变更后 300 ms 自动刷新预览</span>
          </div>
          <span class="tag">固定</span>
        </div>
        <div class="pref-row">
          <div>
            <strong>临时输出目录</strong>
            <span><code>%APPDATA%/com.xiaotools.app/composite-tmp</code> 与 <code>%APPDATA%/com.xiaotools.app/capture-tmp</code></span>
          </div>
          <span class="tag">默认</span>
        </div>
      </div>
    </section>
  </div>
</template>
