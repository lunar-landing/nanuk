import { defineStore } from 'pinia'
import { useMaterialsStore } from '@/stores/materials'
import { useSchedulesStore } from '@/stores/schedules'

export type SettingsTabId = 'models' | 'mcp' | 'tools' | 'skills' | 'memory' | 'plugins' | 'resource-center' | 'app' | 'notify' | 'archive' | 'personalize' | 'appearance' | 'pet' | 'usage' | 'about'

/** 设置页 Tab 定义：侧栏设置菜单与设置页共用（icon = GIcon 名，label = i18n key） */
export const SETTINGS_TABS = [
  { id: 'models', icon: 'cpu', label: 'settings.tabModels' },
  { id: 'mcp', icon: 'server', label: 'settings.tabMcp' },
  { id: 'tools', icon: 'wrench', label: 'settings.tabTools' },
  { id: 'skills', icon: 'bolt', label: 'settings.tabSkills' },
  { id: 'memory', icon: 'database', label: 'settings.tabMemory' },
  { id: 'plugins', icon: 'puzzle', label: 'settings.tabPlugins' },
  { id: 'resource-center', icon: 'store', label: 'settings.tabResourceCenter' },
  { id: 'app', icon: 'settings', label: 'settings.tabApp' },
  { id: 'notify', icon: 'bell', label: 'settings.tabNotify' },
  { id: 'archive', icon: 'archive', label: 'settings.tabArchive' },
  { id: 'personalize', icon: 'palette', label: 'settings.tabPersonalize' },
  { id: 'pet', icon: 'paw-print', label: 'settings.tabPet' },
  { id: 'usage', icon: 'chart-line', label: 'settings.tabUsage' },
  { id: 'about', icon: 'circle-info', label: 'settings.tabAbout' },
] as const

/** 菜单分组：侧栏设置菜单按此分组渲染（group label = i18n key，items 指向 SETTINGS_TABS id） */
export const NAV_GROUPS = [
  { key: 'svc', label: 'settings.groupService', items: ['models', 'mcp'] },
  { key: 'ext', label: 'settings.groupExtend', items: ['tools', 'skills', 'memory', 'plugins', 'resource-center'] },
  { key: 'data', label: 'settings.groupData', items: ['usage', 'archive'] },
  { key: 'desk', label: 'settings.groupDesktop', items: ['personalize', 'pet', 'notify'] },
  { key: 'sys', label: 'settings.groupSystem', items: ['app', 'about'] },
] as const

/**
 * 设置模式：取代旧设置弹窗——点「设置」左侧切菜单列表、会话区域渲染设置页（整栏覆盖视图，
 * 同资料中心/任务中心口径）。open 控制整栏显隐，tab 为当前页，两处共用同一 store。
 */
export const useSettingsStore = defineStore('settings', {
  state: () => ({
    /** 整栏设置页开关（侧栏「设置」入口） */
    open: false,
    /** 当前设置页 */
    tab: 'models' as SettingsTabId,
  }),
  actions: {
    /** 打开设置（可带目标页，如全局搜索技能项 deep-link）；资料/任务中心让位 */
    show(tab?: string) {
      if (tab) this.tab = tab as SettingsTabId
      useMaterialsStore().closeView() // 覆盖视图互斥：设置/资料/任务同时只开一个
      useSchedulesStore().closeView()
      this.open = true
    },
    /** 返回会话（侧栏「返回会话」入口 / Esc） */
    close() {
      this.open = false
    },
    /** 侧栏「设置」按钮：开 ⇄ 关 */
    toggle() {
      if (this.open) this.close()
      else this.show()
    },
  },
})
