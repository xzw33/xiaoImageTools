<script setup lang="ts">
import { onMounted, ref } from 'vue'
import AppIcon from '@/components/AppIcon.vue'
import SectionCard from '@/components/SectionCard.vue'
import { useDownloadsStore } from '@/stores/downloads'
import { useUiStore } from '@/stores/ui'
import SourceFolderDialog from './SourceFolderDialog.vue'

const store = useDownloadsStore()
const ui = useUiStore()
const showFolders = ref(false)

function goToPreferences() {
  ui.goTo('preferences')
}

onMounted(() => {
  void store.load()
})
</script>

<template>
  <div class="panel-sections">
    <SectionCard title="来源文件夹" subtitle="下载目标与角色图片选择器共用" icon="folder">
      <div class="path-box" :class="{ empty: !store.sourceRoot }" :title="store.sourceRoot || store.sourceRootError || ''">
        <AppIcon name="folder" :size="15" />
        <span class="path-text">{{ store.sourceRoot || (store.sourceRootError ? '来源文件夹不可用' : '读取中…') }}</span>
      </div>
      <p v-if="store.sourceRootError" class="download-panel-error">
        <AppIcon name="alert" :size="13" />{{ store.sourceRootError }}
      </p>
      <div class="path-actions">
        <button type="button" class="btn btn-secondary btn-xs" :disabled="!store.sourceRoot" @click="showFolders = true">
          <AppIcon name="folder" :size="13" />文件夹管理…
        </button>
        <button type="button" class="btn btn-ghost btn-xs" :disabled="!store.sourceRoot" @click="store.openSourceFolder()">
          <AppIcon name="arrow-up" :size="13" />打开
        </button>
        <button type="button" class="btn btn-ghost btn-xs" @click="goToPreferences">更改来源</button>
      </div>
      <p class="field-hint">游戏、分类、角色等目录都由你在这里手动创建；下载器不会自动建目录。</p>
    </SectionCard>

    <SectionCard title="文件夹规则" icon="info">
      <ul class="rule-list">
        <li>下载器只处理标准返回数据中的 groups[].images[]，不会解析网页。</li>
        <li>只有一个组时直接下载到所选文件夹。</li>
        <li>多个组时选择父文件夹，并在其中手动准备与 group.name 同名的子文件夹。</li>
        <li>images[].fileName 决定最终文件名；下载默认跳过同名文件，只有明确勾选覆盖才替换。</li>
        <li>只允许下载脚本白名单域名内的 HTTPS 图片；不支持登录态或绕过访问限制。</li>
      </ul>
    </SectionCard>

    <SourceFolderDialog
      v-if="showFolders"
      title="来源文件夹管理"
      confirm-label="完成"
      @cancel="showFolders = false"
      @confirm="showFolders = false"
    />
  </div>
</template>
