<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { open } from '@tauri-apps/plugin-dialog'
import AppIcon from '@/components/AppIcon.vue'
import { normalizeCompositeError } from '@/lib/types'
import type { ScriptInfo } from '@/lib/types'
import { useScriptsStore } from '@/stores/scripts'
import { useUiStore } from '@/stores/ui'

const props = defineProps<{ script: ScriptInfo | null }>()
const emit = defineEmits<{ close: [] }>()

const store = useScriptsStore()
const ui = useUiStore()

const name = ref(props.script?.name ?? '')
const sourceUrl = ref(props.script?.sourceUrl ?? '')
const allowedHostsText = ref(props.script?.allowedHosts.join('\n') ?? '')
const sourcePath = ref('')
const choosing = ref(false)
const saving = ref(false)
const localError = ref<string | null>(null)

const isEdit = computed(() => props.script !== null)
const title = computed(() => (isEdit.value ? '编辑脚本信息' : '上传脚本'))
const sourceFileName = computed(() => sourcePath.value.split(/[\\/]/).pop() ?? sourcePath.value)

function nameFromPath(path: string) {
  const file = path.split(/[\\/]/).pop() ?? path
  return file.replace(/\.js$/i, '')
}

function hostFromUrl(value: string) {
  const match = /^https?:\/\/([^/?#]+)/i.exec(value.trim())
  if (!match) return ''
  return match[1].replace(/:\d+$/, '').toLowerCase()
}

function fillHostFromUrl() {
  if (allowedHostsText.value.trim()) return
  const host = hostFromUrl(sourceUrl.value)
  if (host) allowedHostsText.value = host
}

function parseHosts() {
  return allowedHostsText.value
    .split(/[\n,，;；\s]+/)
    .map((host) => host.trim())
    .filter(Boolean)
}

async function chooseScriptFile() {
  if (choosing.value) return
  localError.value = null
  choosing.value = true
  try {
    const selected = await open({
      multiple: false,
      title: '选择 JavaScript 脚本',
      filters: [{ name: 'JavaScript 脚本', extensions: ['js'] }],
    })
    if (!selected || Array.isArray(selected)) return
    sourcePath.value = selected
    if (!name.value.trim()) name.value = nameFromPath(selected)
  } catch (e) {
    localError.value = normalizeCompositeError(e).message
  } finally {
    choosing.value = false
  }
}

async function submit() {
  if (saving.value) return
  localError.value = null
  if (!isEdit.value && !sourcePath.value) {
    localError.value = '请先选择一份 .js 脚本文件'
    return
  }
  saving.value = true
  try {
    const hosts = parseHosts()
    const ok = isEdit.value
      ? await store.updateScriptMetadata(props.script!.id, name.value, sourceUrl.value, hosts)
      : await store.uploadScript(name.value, sourceUrl.value, hosts, sourcePath.value)
    if (!ok) return
    ui.notify(isEdit.value ? '脚本信息已更新' : '脚本已上传', 'success')
    emit('close')
  } finally {
    saving.value = false
  }
}

function close() {
  if (!saving.value) emit('close')
}

function onKeydown(event: KeyboardEvent) {
  if (event.key === 'Escape') close()
}

onMounted(() => window.addEventListener('keydown', onKeydown))
onBeforeUnmount(() => window.removeEventListener('keydown', onKeydown))
</script>

<template>
  <Teleport to="body">
    <div class="download-modal-backdrop" @click.self="close">
      <section class="download-modal script-edit-dialog" role="dialog" aria-modal="true" aria-labelledby="script-edit-title">
        <header class="download-modal-head">
          <div>
            <h3 id="script-edit-title">{{ title }}</h3>
            <p>脚本由外部编辑器维护；上传时只校验语法，不执行顶层代码。</p>
          </div>
          <button type="button" class="icon-btn sm" title="关闭" aria-label="关闭脚本弹窗" :disabled="saving" @click="close">
            <AppIcon name="x" :size="16" />
          </button>
        </header>

        <div class="download-form">
          <label v-if="!isEdit" class="download-field">
            <span>脚本文件</span>
            <div class="download-file-row">
              <div class="path-box" :class="{ empty: !sourcePath }">
                <AppIcon name="code" :size="14" />
                <span class="path-text">{{ sourcePath ? sourceFileName : '尚未选择 .js 文件' }}</span>
              </div>
              <button type="button" class="btn btn-secondary btn-sm" :disabled="choosing || saving" @click="chooseScriptFile">
                <AppIcon name="upload" :size="14" />{{ choosing ? '选择中…' : '选择文件…' }}
              </button>
            </div>
            <small :title="sourcePath">上传后会复制到应用数据目录；原文件保留。</small>
          </label>
          <div v-else class="download-field">
            <span>脚本文件</span>
            <div class="path-box">
              <AppIcon name="code" :size="14" />
              <span class="path-text">{{ props.script!.fileName }}</span>
            </div>
            <small>要替换脚本正文，请在列表使用“替换脚本…”。</small>
          </div>
          <label class="download-field">
            <span>脚本名称</span>
            <input v-model="name" class="input" type="text" placeholder="例如：蓝色星原角色列表" :disabled="saving" />
          </label>
          <label class="download-field">
            <span>入口链接</span>
            <input
              v-model="sourceUrl"
              class="input"
              type="url"
              placeholder="https://..."
              :disabled="saving"
              @blur="fillHostFromUrl"
            />
            <small>执行脚本时作为 ctx.link 传入；脚本内部用该入口读取列表页面。</small>
          </label>
          <label class="download-field">
            <span>允许访问的域名</span>
            <textarea
              v-model="allowedHostsText"
              class="textarea sm download-hosts-input"
              rows="4"
              placeholder="每行一个域名，例如：&#10;promilia.wiki&#10;*.example.com"
              :disabled="saving"
            />
            <small>入口链接的主机必须包含在内；脚本读取页面、图片下载及重定向都只能访问这里的 HTTPS 域名。</small>
          </label>
        </div>

        <p v-if="localError" class="download-inline-error"><AppIcon name="alert" :size="13" />{{ localError }}</p>
        <p v-if="store.error" class="download-inline-error"><AppIcon name="alert" :size="13" />{{ store.error }}</p>

        <footer class="download-modal-footer">
          <button type="button" class="btn btn-ghost btn-sm" :disabled="saving" @click="close">取消</button>
          <button
            type="button"
            class="btn btn-primary btn-sm"
            :disabled="saving || choosing || (!isEdit && !sourcePath)"
            @click="submit"
          >
            <AppIcon name="check" :size="14" />{{ saving ? '保存中…' : isEdit ? '保存信息' : '上传脚本' }}
          </button>
        </footer>
      </section>
    </div>
  </Teleport>
</template>
