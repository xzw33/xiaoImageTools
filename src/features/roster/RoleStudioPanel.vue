<script setup lang="ts">
import { computed } from 'vue'
import AppIcon from '@/components/AppIcon.vue'
import SectionCard from '@/components/SectionCard.vue'
import BackgroundSection from '@/features/composite/components/BackgroundSection.vue'
import OutputSection from '@/features/composite/components/OutputSection.vue'
import WatermarkSection from '@/features/composite/components/WatermarkSection.vue'
import { useRosterStore } from '@/stores/roster'
import CollageLayoutSection from './CollageLayoutSection.vue'

const store = useRosterStore()

const withPhoto = computed(() => store.roles.filter((r) => !!r.photo).length)
const complete = computed(() => store.roles.filter((r) => r.chinese.trim() && r.english.trim()).length)

const saveLabel = computed(() => {
  if (store.saveState === 'saving') return '保存中…'
  if (store.saveState === 'error') return '保存失败'
  if (store.saveState === 'saved') return '已自动保存'
  return store.loaded ? '已加载' : '读取中…'
})
</script>

<template>
  <div class="panel-sections">
    <SectionCard title="前后缀设置" subtitle="生成文本 = 前缀 + 英文名 + 后缀" icon="sliders">
      <div class="field">
        <div class="field-head"><label class="field-label">前缀</label></div>
        <textarea
          class="textarea sm"
          rows="2"
          v-model="store.prefix"
          placeholder="例如：Asia|Female|level 8|"
          @input="store.schedulePersist()"
          @change="store.flushPersist()"
        />
      </div>
      <div class="field">
        <div class="field-head"><label class="field-label">后缀</label></div>
        <textarea
          class="textarea sm"
          rows="2"
          v-model="store.suffix"
          placeholder="例如：+ Random 4 stars | ..."
          @input="store.schedulePersist()"
          @change="store.flushPersist()"
        />
      </div>
      <div class="panel-row-between">
        <span class="autosave-state" :class="store.saveState">{{ saveLabel }}</span>
        <button type="button" class="btn btn-ghost btn-xs" @click="store.resetDefaults()">
          <AppIcon name="refresh" :size="13" />恢复默认
        </button>
      </div>
    </SectionCard>

    <SectionCard title="角色统计" icon="users">
      <div class="stat-row">
        <div class="stat-card">
          <span class="stat-value">{{ store.roles.length }}</span>
          <span class="stat-label">角色总数</span>
        </div>
        <div class="stat-card">
          <span class="stat-value">{{ withPhoto }}</span>
          <span class="stat-label">已上传照片</span>
        </div>
      </div>
      <div class="stat-card wide">
        <span class="stat-value small">{{ complete }} / {{ store.roles.length }}</span>
        <span class="stat-label">中英文均已填写</span>
      </div>
    </SectionCard>

    <CollageLayoutSection />

    <BackgroundSection />

    <WatermarkSection />

    <OutputSection />

    <SectionCard title="生成规则" icon="info">
      <ul class="rule-list">
        <li>中文输入支持 <code>+</code>、<code>，</code>、<code>,</code>、<code>、</code> 分隔，所有空白会被忽略。</li>
        <li>按中文名精确匹配角色；未找到时英文显示“未知”，照片位置留空。</li>
        <li>布局支持竖向单列、横向单行与按列数换行，画布尺寸、间距、边距与适应方式可调。</li>
        <li>背景、水印与输出格式作用于拼接结果，修改布局后自动刷新预览。</li>
        <li>照片上传后自动裁切并压缩为 320×320 JPEG 保存。</li>
        <li>点击角色头像或“选图”，可从偏好设置指定的图片来源中按文件夹树快速选择照片。</li>
      </ul>
    </SectionCard>

    <SectionCard title="数据存储" icon="folder">
      <div class="kv-list">
        <div class="kv-row"><span>角色库</span><code>roster.json</code></div>
        <div class="kv-row"><span>照片目录</span><code>roster-photos/</code></div>
        <div class="kv-row"><span>拼图缓存</span><code>roster-tmp/</code></div>
        <div class="kv-row"><span>默认图片来源</span><code>roster-source/</code></div>
        <div class="kv-row"><span>来源缩略图缓存</span><code>roster-source-thumbs/</code></div>
      </div>
      <p class="field-hint">均位于 <code>%APPDATA%/com.xiaotools.app</code> 下，修改后自动保存。</p>
    </SectionCard>
  </div>
</template>
