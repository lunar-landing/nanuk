import { defineStore } from 'pinia'
import {
  getModules,
  disableModule,
  enableModule,
  listExternal,
  setExternalEnabled,
  uninstallExternal as uninstallExternalApi,
  type ExternalPluginInfo,
  type ModuleInfo,
} from '@/api/plugins'
import { uiModules } from '@/modules'

const PIN_KEY = 'nanuk-pinned-plugins'
/** 插件中心导航项 id（外部界面型插件收敛入口的二级页） */
export const PLUGINS_HUB_ID = 'nanuk-plugins-hub'

/**
 * 插件管理状态（plugin-spec-v0/v1）：内置模块清单 + 外部插件清单 + 运行时装卸。
 * 停用动作会先收起该模块的整栏视图再更新清单，导航项与视图挂载按 isEnabled 过滤——
 * 卸载语义 = 入口/界面/接口三层同时消失。外部插件（含界面型）同口径，不区别对待。
 * 界面型外部插件默认收敛到「插件」中心页（二级菜单）；用户图钉固定后升格为导航栏独立入口。
 */
export const usePluginsStore = defineStore('plugins', {
  state: () => ({
    modules: [] as ModuleInfo[],
    loaded: false,
    /** 外部插件清单（含 ui 声明，导航与整栏视图由此渲染） */
    external: [] as ExternalPluginInfo[],
    externalLoaded: false,
    /** 当前打开的外部界面型插件 id（整栏 iframe 视图；坑位互斥：同时只开一个） */
    externalOpenId: '',
    /** 「插件」中心页开合 */
    hubOpen: false,
    /** 插件中心当前选中的条目 id（内置模块或外部插件，右内容区展示其页面） */
    hubSelectedId: '',
    openMarketOnEntry: false,
    /** 图钉固定的外部界面型插件 id（升格为导航栏独立入口；localStorage 持久化） */
    pinned: [] as string[],
  }),
  getters: {
    isEnabled: (state) => (id: string) => {
      const m = state.modules.find((x) => x.id === id)
      // 清单未拉到前默认全启用（避免首屏闪失）
      return m ? m.enabled : true
    },
    isExternalEnabled: (state) => (id: string) => {
      const p = state.external.find((x) => x.id === id)
      return p ? p.enabled : true
    },
    /** 有界面声明的外部插件（导航坑位候选） */
    externalUiPlugins: (state) => state.external.filter((p) => p.enabled && p.ui),
    /** 已图钉固定的界面型插件（导航栏独立入口） */
    pinnedUiPlugins(): ExternalPluginInfo[] {
      return this.externalUiPlugins.filter((p) => this.pinned.includes(p.id))
    },
  },
  actions: {
    async load() {
      try {
        const r = await getModules()
        this.modules = r.modules ?? []
        this.loaded = true
      } catch {
        /* 自省失败保持默认全启用（模块路由不受影响） */
      }
      await this.loadExternal()
      this.loadPinned()
    },
    async loadExternal() {
      try {
        const r = await listExternal()
        this.external = r.plugins ?? []
        this.externalLoaded = true
      } catch {
        /* 清单拉取失败静默 */
      }
    },
    /** 图钉：固定/取消固定界面型插件的导航栏独立入口（localStorage 持久化） */
    togglePinned(id: string) {
      this.pinned = this.pinned.includes(id) ? this.pinned.filter((x) => x !== id) : [...this.pinned, id]
      try {
        localStorage.setItem(PIN_KEY, JSON.stringify(this.pinned))
      } catch {
        /* localStorage 不可用静默（图钉为会话级偏好） */
      }
    },
    loadPinned() {
      try {
        const arr = JSON.parse(localStorage.getItem(PIN_KEY) ?? '[]')
        this.pinned = Array.isArray(arr) ? arr.filter((x) => typeof x === 'string') : []
      } catch {
        this.pinned = []
      }
    },
    openHub() {
      this.hubOpen = true
      // 默认选中：已选有效则保持，否则选第一个可用条目（内置优先）
      const builtinOk = uiModules.some((m) => m.id === this.hubSelectedId && this.isEnabled(m.id))
      const externalOk = this.external.some((p) => p.id === this.hubSelectedId && p.enabled && p.ui)
      if (!builtinOk && !externalOk) {
        const firstBuiltin = uiModules.find((m) => this.isEnabled(m.id))
        this.hubSelectedId = firstBuiltin?.id ?? this.external.find((p) => p.enabled && p.ui)?.id ?? ''
      }
      // 内置模块选中即打开其视图（整栏渲染由 hubOpen 抑制，视图落在插件中心内容区）
      const builtin = uiModules.find((m) => m.id === this.hubSelectedId)
      if (builtin && !builtin.isOpen()) builtin.open()
    },
    closeHub() {
      this.hubOpen = false
    },
    /** 插件中心菜单点选条目：内置模块开其视图（互斥关闭其他内置），外部插件切 iframe */
    selectHub(id: string) {
      this.hubSelectedId = id
      // 内置互斥：先收起其他内置模块，再打开目标
      uiModules.forEach((m) => {
        if (m.id !== id) m.close()
      })
      const builtin = uiModules.find((m) => m.id === id)
      if (builtin && !builtin.isOpen()) builtin.open()
    },
    /** 运行时装载：接口生效 + 清单更新 */
    async enable(id: string) {
      await enableModule(id)
      const m = this.modules.find((x) => x.id === id)
      if (m) m.enabled = true
    },
    /** 运行时卸载：先收起打开中的整栏视图，再停接口、更新清单 */
    async disable(id: string) {
      uiModules.find((m) => m.id === id)?.close()
      await disableModule(id)
      const m = this.modules.find((x) => x.id === id)
      if (m) m.enabled = false
    },
    /** 外部插件开合（整栏 iframe 视图；与内置视图互斥由调用方收口） */
    openExternal(id: string) {
      this.externalOpenId = id
    },
    closeExternal() {
      this.externalOpenId = ''
    },
    /** 外部插件停用：关闭其视图 + 更新清单 */
    async disableExternal(id: string) {
      if (this.externalOpenId === id) this.closeExternal()
      await setExternalEnabled(id, false)
      const p = this.external.find((x) => x.id === id)
      if (p) p.enabled = false
    },
    /** 外部插件启用：更新清单（视图由用户点导航打开） */
    async enableExternal(id: string) {
      await setExternalEnabled(id, true)
      const p = this.external.find((x) => x.id === id)
      if (p) p.enabled = true
    },
    /** 外部插件卸载：关视图 + 清图钉 + 删清单项（若为中心当前选中项则清选中） */
    async uninstallExternal(id: string) {
      if (this.externalOpenId === id) this.closeExternal()
      if (this.hubSelectedId === id) this.hubSelectedId = ''
      this.pinned = this.pinned.filter((x) => x !== id)
      try {
        localStorage.setItem(PIN_KEY, JSON.stringify(this.pinned))
      } catch {
        /* 静默 */
      }
      await uninstallExternalApi(id)
      this.external = this.external.filter((x) => x.id !== id)
    },
  },
})
