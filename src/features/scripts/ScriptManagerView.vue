<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { open } from '@tauri-apps/plugin-dialog'
import AppIcon from '@/components/AppIcon.vue'
import { normalizeCompositeError } from '@/lib/types'
import type { ScriptInfo } from '@/lib/types'
import { useDownloadsStore } from '@/stores/downloads'
import { useScriptsStore } from '@/stores/scripts'
import { useUiStore } from '@/stores/ui'
import ScriptEditDialog from './ScriptEditDialog.vue'

const store = useScriptsStore()
const downloads = useDownloadsStore()
const ui = useUiStore()

const showEditor = ref(false)
const editingScript = ref<ScriptInfo | null>(null)
const replacingId = ref<string | null>(null)
const removingId = ref<string | null>(null)
const actionError = ref<string | null>(null)

const busy = computed(
  () =>
    downloads.activeJobId !== null ||
    replacingId.value !== null ||
    removingId.value !== null,
)

function openUpload() {
  store.error = null
  editingScript.value = null
  showEditor.value = true
}

function openEdit(script: ScriptInfo) {
  store.error = null
  editingScript.value = script
  showEditor.value = true
}

async function replaceScript(script: ScriptInfo) {
  if (busy.value) return
  actionError.value = null
  replacingId.value = script.id
  try {
    const selected = await open({
      multiple: false,
      title: `替换脚本：${script.name}`,
      filters: [{ name: 'JavaScript 脚本', extensions: ['js'] }],
    })
    if (!selected || Array.isArray(selected)) return
    const ok = await store.replaceScript(script.id, selected)
    if (ok) ui.notify('脚本已替换', 'success')
  } catch (e) {
    actionError.value = normalizeCompositeError(e).message
  } finally {
    replacingId.value = null
  }
}

async function removeScript(script: ScriptInfo) {
  if (busy.value) return
  actionError.value = null
  removingId.value = script.id
  try {
    const ok = await store.removeScript(script.id)
    if (ok) ui.notify('脚本已删除', 'success')
  } finally {
    removingId.value = null
  }
}

onMounted(() => {
  void store.load()
})
</script>

<template>
  <div class="page-view downloads-page scripts-page">
    <section class="page-section">
      <div class="page-section-head downloads-head">
        <div>
          <h3>脚本管理</h3>
          <p>上传并管理外部 JavaScript 脚本。脚本负责解析网站并返回标准 JSON；这里的脚本文件存放在应用数据目录中。</p>
        </div>
        <div class="downloads-head-actions">
          <button type="button" class="btn btn-ghost btn-sm" :disabled="busy" @click="store.openScriptsFolder()">
            <AppIcon name="folder" :size="14" />打开脚本目录
          </button>
          <button type="button" class="btn btn-primary btn-sm" :disabled="busy" @click="openUpload">
            <AppIcon name="upload" :size="14" />上传脚本…
          </button>
        </div>
      </div>

      <div v-if="downloads.activeJobId" class="download-inline-note">
        <AppIcon name="loader" :size="13" class="spin" />
        <span>图片下载正在运行，请等待结束或取消后再修改脚本。</span>
      </div>
      <p v-if="actionError" class="download-inline-error">
        <AppIcon name="alert" :size="13" />{{ actionError }}
      </p>
      <p v-if="store.error" class="download-inline-error">
        <AppIcon name="alert" :size="13" />{{ store.error }}
      </p>

      <div v-if="store.loading && !store.loaded" class="download-empty">
        <AppIcon name="loader" :size="22" class="spin" />
        <p>正在读取脚本库…</p>
      </div>

      <div v-else-if="store.library.scripts.length === 0" class="download-empty">
        <div class="role-empty-icon"><AppIcon name="code" :size="22" /></div>
        <strong>还没有上传脚本</strong>
        <p>
          上传一份 <code>.js</code> 脚本，并填写脚本名称、入口链接和允许访问的域名。脚本返回标准 JSON 后，可在“图片下载”页选择执行。
        </p>
        <div class="download-empty-actions">
          <button type="button" class="btn btn-primary btn-sm" @click="openUpload">
            <AppIcon name="upload" :size="14" />上传脚本…
          </button>
        </div>
      </div>

      <div v-else class="download-link-list">
        <article v-for="script in store.library.scripts" :key="script.id" class="download-link-card script-library-card">
          <div class="download-link-head">
            <div class="download-link-title">
              <div class="download-link-icon"><AppIcon name="code" :size="17" /></div>
              <div>
                <strong>{{ script.name }}</strong>
                <span class="download-link-url" :title="script.sourceUrl">{{ script.sourceUrl }}</span>
              </div>
            </div>
            <div class="download-link-actions">
              <button
                type="button"
                class="btn btn-secondary btn-xs"
                :disabled="busy"
                @click="replaceScript(script)"
              >
                <AppIcon name="refresh" :size="13" />{{ replacingId === script.id ? '替换中…' : '替换脚本…' }}
              </button>
              <button type="button" class="btn btn-ghost btn-xs" :disabled="busy" @click="openEdit(script)">
                <AppIcon name="sliders" :size="13" />编辑信息
              </button>
              <button
                type="button"
                class="btn btn-ghost btn-xs danger-text"
                :disabled="busy"
                @click="removeScript(script)"
              >
                <AppIcon name="trash" :size="13" />{{ removingId === script.id ? '删除中…' : '删除' }}
              </button>
            </div>
          </div>
          <div class="download-link-meta">
            <span><AppIcon name="lock" :size="12" />允许域名：{{ script.allowedHosts.join('、') }}</span>
            <span><AppIcon name="code" :size="12" />应用内文件：{{ script.fileName }}</span>
          </div>
        </article>
      </div>
    </section>

    <ScriptEditDialog v-if="showEditor" :script="editingScript" @close="showEditor = false" />
  </div>
</template>
