<script setup lang="ts">
import { computed, onMounted } from 'vue'
import { convertFileSrc } from '@tauri-apps/api/core'
import AppIcon from '@/components/AppIcon.vue'
import WorkspaceView from '@/features/composite/WorkspaceView.vue'
import { useRosterStore } from '@/stores/roster'
import { useUiStore } from '@/stores/ui'

const store = useRosterStore()
const ui = useUiStore()
onMounted(() => {
  void store.load()
})

const resultReady = computed(() => store.result !== null)

const saveLabel = computed(() => {
  if (store.saveState === 'saving') return '保存中…'
  if (store.saveState === 'error') return '保存失败'
  if (store.saveState === 'saved') return '已自动保存'
  return store.loaded ? '已加载' : '读取中…'
})
</script>

<template>
  <div class="roster-view">
    <div class="studio-tabbar" role="tablist" aria-label="角色拼图功能">
      <button
        type="button"
        role="tab"
        class="studio-tab"
        :class="{ active: ui.rosterTab === 'studio' }"
        :aria-selected="ui.rosterTab === 'studio'"
        @click="ui.setRosterTab('studio')"
      >
        <AppIcon name="users" :size="15" />角色拼图
      </button>
      <button
        type="button"
        role="tab"
        class="studio-tab"
        :class="{ active: ui.rosterTab === 'compose' }"
        :aria-selected="ui.rosterTab === 'compose'"
        @click="ui.setRosterTab('compose')"
      >
        <AppIcon name="layers" :size="15" />图片合成
      </button>
    </div>

    <div v-if="ui.rosterTab === 'studio'" class="page-view roster-page">
    <section class="page-section">
      <div class="page-section-head">
        <div>
          <h3>角色管理</h3>
          <p>维护每个角色的英文名、中文名与照片；所有修改自动保存到本地。</p>
        </div>
        <button type="button" class="btn btn-primary" @click="store.addRole()">
          <AppIcon name="plus" :size="16" />添加角色
        </button>
      </div>

      <div class="role-list">
        <div class="role-list-head">
          <div class="role-list-title">
            <AppIcon name="users" :size="15" />
            <span>角色库</span>
            <span class="count-pill">{{ store.roles.length }}</span>
          </div>
          <span class="role-list-sync" :class="store.saveState">{{ saveLabel }}</span>
        </div>

        <div v-if="store.loading && !store.loaded" class="role-empty">
          <AppIcon name="loader" :size="20" class="spin" />
          <span>正在读取角色库…</span>
        </div>

        <div v-else-if="store.roles.length === 0" class="role-empty">
          <div class="role-empty-icon"><AppIcon name="users" :size="22" /></div>
          <p>还没有角色。点击“添加角色”录入中英文名，并上传照片。</p>
          <button type="button" class="btn btn-secondary btn-sm" @click="store.addRole()">
            <AppIcon name="plus" :size="14" />添加第一个角色
          </button>
        </div>

        <div v-else class="role-list-scroll">
          <div v-for="(role, index) in store.roles" :key="role.id" class="role-row">
            <button
              type="button"
              class="role-avatar"
              :class="{ filled: !!role.photo }"
              :title="role.photo ? '点击更换照片' : '点击上传照片'"
              @click="store.pickPhoto(role.id)"
            >
              <img
                v-if="role.photo"
                :src="convertFileSrc(role.photo)"
                :alt="role.chinese || '角色照片'"
                draggable="false"
              />
              <AppIcon v-else name="image" :size="18" />
            </button>
            <label class="role-field">
              <span>英文</span>
              <input
                class="input"
                type="text"
                v-model="role.english"
                placeholder="English name"
                @input="store.schedulePersist()"
                @change="store.flushPersist()"
              />
            </label>
            <label class="role-field">
              <span>中文</span>
              <input
                class="input"
                type="text"
                v-model="role.chinese"
                placeholder="中文名"
                @input="store.schedulePersist()"
                @change="store.flushPersist()"
              />
            </label>
            <div class="role-row-actions">
              <span class="role-index">#{{ index + 1 }}</span>
              <button type="button" class="btn btn-secondary btn-xs" @click="store.pickPhoto(role.id)">
                <AppIcon name="upload" :size="13" />{{ role.photo ? '更换' : '上传' }}
              </button>
              <button
                type="button"
                class="icon-btn sm danger-hover"
                title="删除角色"
                @click="store.removeRole(role.id)"
              >
                <AppIcon name="trash" :size="15" />
              </button>
            </div>
          </div>
        </div>
      </div>
    </section>

    <section class="page-section">
      <div class="page-section-head">
        <div>
          <h3>生成英文 + 拼图</h3>
          <p>输入中文名单，按角色库匹配英文名，并生成 1200×1200 拼图。</p>
        </div>
      </div>

      <div class="gen-card">
        <div>
          <label class="gen-label" for="roster-names">中文名称（用 + 或逗号分隔）</label>
          <textarea
            id="roster-names"
            class="textarea"
            rows="3"
            v-model="store.inputText"
            placeholder="例如：菲比+洛可可+其他角色"
            @keydown.ctrl.enter="store.generate()"
          />
        </div>
        <div class="gen-actions">
          <button type="button" class="btn btn-primary" :disabled="store.generating" @click="store.generate()">
            <AppIcon
              :name="store.generating ? 'loader' : 'sparkles'"
              :size="15"
              :class="{ spin: store.generating }"
            />
            {{ store.generating ? '生成中…' : '生成结果' }}
          </button>
          <button type="button" class="btn btn-secondary" :disabled="!resultReady" @click="store.copyEnglish()">
            <AppIcon :name="store.copied ? 'check' : 'copy'" :size="15" />
            {{ store.copied ? '已复制' : '复制英文' }}
          </button>
          <span v-if="store.result" class="gen-stats">
            匹配 {{ store.result.matched }}/{{ store.result.total }} 个角色 · {{ store.result.elapsedMs }} ms
          </span>
        </div>
      </div>

      <div class="result-box" :class="{ empty: !resultReady }">
        {{ store.result ? store.result.english : '请输入中文并生成' }}
      </div>

      <div v-if="store.result && store.result.unknownNames.length > 0" class="result-warn">
        <AppIcon name="alert" :size="13" />
        <span>未找到角色：{{ store.result.unknownNames.join('、') }}（已用“未知”占位，照片位置留空）</span>
      </div>
      <div v-if="store.error" class="result-warn error">
        <AppIcon name="alert" :size="13" />
        <span>{{ store.error }}</span>
      </div>
    </section>

    <section class="page-section">
      <div class="page-section-head">
        <div>
          <h3>拼接结果（1200 × 1200）</h3>
          <p>列数 = ceil(√n) · 间距 4px · 底色 #f8f9fa · 照片拉伸填满单元格，缺失照片留空。</p>
        </div>
        <button type="button" class="btn btn-secondary" :disabled="!resultReady" @click="store.exportImage()">
          <AppIcon name="download" :size="15" />另存为 JPG
        </button>
      </div>

      <div class="collage-stage">
        <img
          v-if="store.result"
          class="collage-image"
          :src="convertFileSrc(store.result.imagePath)"
          alt="角色拼图结果"
          draggable="false"
        />
        <div v-else class="collage-empty">
          <div class="collage-empty-icon"><AppIcon name="grid" :size="24" /></div>
          <span>生成后在此预览拼图</span>
          <small>固定 1200 × 1200 · JPEG</small>
        </div>
      </div>
    </section>
    </div>

    <div v-else class="roster-compose">
      <WorkspaceView />
    </div>
  </div>
</template>
