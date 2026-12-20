import type { Component } from 'vue'
import type { IconName } from '@/lib/icons'
import type { ViewId } from '@/stores/ui'
import ComposeActions from '@/features/composite/components/ComposeActions.vue'
import CapturePanel from '@/features/capture/CapturePanel.vue'
import CaptureView from '@/features/capture/CaptureView.vue'
import HistoryPanel from '@/features/history/HistoryPanel.vue'
import HistoryView from '@/features/history/HistoryView.vue'
import DownloadPanel from '@/features/downloads/DownloadPanel.vue'
import DownloadView from '@/features/downloads/DownloadView.vue'
import ScriptManagerPanel from '@/features/scripts/ScriptManagerPanel.vue'
import ScriptManagerView from '@/features/scripts/ScriptManagerView.vue'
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
    id: 'roster',
    label: '角色拼图',
    description: '角色库、英文生成、可调布局拼图与结果编辑',
    icon: 'users',
    group: '创作',
    main: RoleStudioView,
    panel: RoleStudioPanel,
    panelTitle: '角色拼图设置',
    actions: ComposeActions,
  },
  {
    id: 'capture',
    label: '屏幕截图',
    description: '截取当前屏幕，保存为 PNG 并记录在最近截图',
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
    id: 'scripts',
    label: '脚本管理',
    description: '上传、替换、编辑与删除应用内的下载脚本',
    icon: 'code',
    group: '创作',
    main: ScriptManagerView,
    panel: ScriptManagerPanel,
    panelTitle: '脚本设置',
  },
  {
    id: 'downloads',
    label: '图片下载',
    description: '选择脚本执行，接收标准 JSON 并下载图片',
    icon: 'download',
    group: '创作',
    main: DownloadView,
    panel: DownloadPanel,
    panelTitle: '下载设置',
  },
  {
    id: 'preferences',
    label: '偏好设置',
    description: '主题外观、角色图片来源、快捷键与默认策略',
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
