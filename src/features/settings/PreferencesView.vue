<script setup lang="ts">
import { computed } from 'vue'
import AppIcon from '@/components/AppIcon.vue'
import ToggleSwitch from '@/components/ToggleSwitch.vue'
import { useUiStore } from '@/stores/ui'
import type { ThemePreference } from '@/lib/types'

const ui = useUiStore()
const closeToTray = computed({
  get: () => ui.closeToTray,
  set: (enabled: boolean) => ui.setCloseToTray(enabled),
})

const themes: { value: ThemePreference; title: string; description: string }[] = [
  { value: 'dark', title: '深色模式', description: '低亮度界面，适合长时间处理图片' },
  { value: 'light', title: '浅色模式', description: '明亮清爽，适合光线充足的环境' },
]
</script>

<template>
  <div class="page-view">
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