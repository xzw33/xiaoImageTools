<script setup lang="ts">
import { onMounted } from 'vue'
import AppIcon from '@/components/AppIcon.vue'
import SectionCard from '@/components/SectionCard.vue'
import { useScriptsStore } from '@/stores/scripts'
import { useUiStore } from '@/stores/ui'

const store = useScriptsStore()
const ui = useUiStore()

const formatExample = `{
  "schemaVersion": 1,
  "title": "可选标题",
  "notes": "可选说明",
  "groups": [{
    "name": "角色名",
    "images": [{
      "url": "https://...",
      "fileName": "角色-立绘.webp"
    }]
  }]
}`

onMounted(() => {
  void store.load()
})
</script>

<template>
  <div class="panel-sections">
    <SectionCard title="脚本库" subtitle="脚本文件保存在应用内" icon="code">
      <p class="field-hint">
        当前共有 {{ store.library.scripts.length }} 份脚本。上传脚本后，在“图片下载”页选择并执行它。
      </p>
      <div class="path-actions">
        <button type="button" class="btn btn-secondary btn-xs" @click="store.openScriptsFolder()">
          <AppIcon name="folder" :size="13" />打开脚本目录
        </button>
        <button type="button" class="btn btn-ghost btn-xs" @click="ui.goTo('downloads')">
          <AppIcon name="download" :size="13" />前往图片下载
        </button>
      </div>
    </SectionCard>

    <SectionCard title="标准返回格式" subtitle="下载器只接收这个 JSON 对象" icon="info">
      <p class="field-hint">
        脚本必须 <code>export default async function plan(ctx)</code> 并返回下面的对象。下载器只下载 <code>groups[].images[]</code>，其他字段只用于说明。
      </p>
      <pre class="script-format-code">{{ formatExample }}</pre>
      <ul class="rule-list">
        <li><code>schemaVersion</code> 固定为 1；<code>groups</code> 与每个 <code>images</code> 数组必需。</li>
        <li><code>group.name</code> 用作组名和子文件夹名；<code>image.fileName</code> 是最终文件名，包含扩展名。</li>
        <li>URL 必须使用 HTTPS，并在该脚本设置的允许域名内。</li>
      </ul>
    </SectionCard>

    <SectionCard title="脚本沙箱" icon="info">
      <ul class="rule-list">
        <li><code>ctx.link</code> 是脚本管理里填写的入口链接。</li>
        <li><code>ctx.fetchText</code> / <code>ctx.fetchJson</code> 读取允许域名内的页面或 JSON。</li>
        <li><code>ctx.select(html, selector)</code> 和 <code>ctx.resolveUrl(base, relative)</code> 辅助解析。</li>
        <li>脚本不能直接读写文件、启动进程或访问白名单外的域名。</li>
        <li>脚本只负责解析和返回数据；下载、组目录映射、覆盖/跳过和进度由图片下载模块完成。</li>
      </ul>
    </SectionCard>
  </div>
</template>
