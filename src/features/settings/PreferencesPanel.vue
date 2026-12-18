<script setup lang="ts">
import AppIcon from '@/components/AppIcon.vue'
import SectionCard from '@/components/SectionCard.vue'
</script>

<template>
  <div class="panel-sections">
    <SectionCard title="快捷键与操作" icon="keyboard">
      <div class="kv-list">
        <div class="kv-row">
          <span>全局截图</span>
          <span class="keys"><kbd>F1</kbd><span>或</span><kbd>Alt</kbd><span>+</span><kbd>Q</kbd></span>
        </div>
        <div class="kv-row"><span>拖入图片</span><span>窗口任意位置拖放</span></div>
        <div class="kv-row"><span>移动水印</span><span>预览中直接拖拽水印框</span></div>
        <div class="kv-row"><span>取消导出</span><span>右上角“取消导出”</span></div>
      </div>
    </SectionCard>

    <SectionCard title="数据与隐私" icon="lock">
      <div class="info-note">
        <AppIcon name="info" :size="14" />
        <span>所有图片处理都在本机 Rust 核心中完成，不上传网络、不经过 base64 传输。</span>
      </div>
      <p class="field-hint">前端只持有配置对象、文件路径与代理图 URL。</p>
    </SectionCard>
  </div>
</template>
