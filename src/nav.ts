import type { Component } from 'vue'
import type { IconName } from '@/lib/icons'
import type { ViewId } from '@/stores/ui'
import ComposeActions from '@/features/composite/components/ComposeActions.vue'
import ComposePanel from '@/features/composite/components/ComposePanel.vue'
import WorkspaceView from '@/features/composite/WorkspaceView.vue'
import CapturePanel from '@/features/capture/CapturePanel.vue'
import CaptureView from '@/features/capture/CaptureView.vue'
import HistoryPanel from '@/features/history/HistoryPanel.vue'
import HistoryView from '@/features/history/HistoryView.vue'
import AboutPanel from '@/features/settings/AboutPanel.vue'
import AboutView from '@/features/settings/AboutView.vue'
import PreferencesPanel from '@/features/settings/PreferencesPanel.vue'
import RoleStudioPanel from '@/features/roster/RoleStudioPanel.vue'
import RoleStudioView from '@/features/roster/RoleStudioView.vue'
import PreferencesView from '@/features/settings/PreferencesView.vue'

export interface NavItem {
  id: ViewId
  label: string
  description: string
  icon: IconName
  group: '创作' | '系统'
  main: Component
  panel: Component
  panelTitle: string
  actions?: Component
}

/**
 * 功能注册表：新增功能时在此追加条目，并在 ViewId 中加入对应的 id。
 * main 渲染在中间工作区，panel 渲染在右侧设置面板，actions 可选地显示在顶栏右侧。
 */
export const NAV_ITEMS: NavItem[] = [
  {
    id: 'compose',
    label: '合成工作台',
    description: '网格排布多张图片，叠加背景与水印，实时预览',
    icon: 'layers',
    group: '创作',
    main: WorkspaceView,
    panel: ComposePanel,
    panelTitle: '合成设置',
    actions: ComposeActions,
  },
  {
    id: 'roster',
    label: '角色拼图',
    description: '中英文角色库、照片上传与 1200×1200 拼图',
    icon: 'users',
    group: '创作',
    main: RoleStudioView,
    panel: RoleStudioPanel,
    panelTitle: '角色拼图设置',
  },
  {
    id: 'capture',
    label: '屏幕截图',
    description: '截取当前屏幕，保存为 PNG 并加入合成队列',
    icon: 'camera',
    group: '创作',
    main: CaptureView,
    panel: CapturePanel,
    panelTitle: '截图设置',
  },
  {
    id: 'history',
    label: '历史记录',
    description: '查看本次会话导出的图片与结果信息',
    icon: 'clock',
    group: '创作',
    main: HistoryView,
    panel: HistoryPanel,
    panelTitle: '记录设置',
  },
  {
    id: 'preferences',
    label: '偏好设置',
    description: '主题外观、快捷键与默认策略',
    icon: 'sliders',
    group: '系统',
    main: PreferencesView,
    panel: PreferencesPanel,
    panelTitle: '操作指南',
  },
  {
    id: 'about',
    label: '关于',
    description: '版本信息、核心能力与技术栈',
    icon: 'info',
    group: '系统',
    main: AboutView,
    panel: AboutPanel,
    panelTitle: '架构说明',
  },
]

export const NAV_GROUPS: { label: string; items: NavItem[] }[] = [
  { label: '创作', items: NAV_ITEMS.filter((item) => item.group === '创作') },
  { label: '系统', items: NAV_ITEMS.filter((item) => item.group === '系统') },
]

export function getNavItem(id: ViewId): NavItem {
  return NAV_ITEMS.find((item) => item.id === id) ?? NAV_ITEMS[0]
}