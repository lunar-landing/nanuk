import { defineStore } from 'pinia'
import type { PreviewTab } from './preview'

/**
 * 面板浏览器签状态（工作区面板「浏览器」Tab，多标签页）：内联页（代码块预览/技能详情/搜索阅读页）
 * 与外部网页各占一签，BrowserPane(pane=browser) 标签条切换——快看不打断聊天。
 * 工作区文件（带 path 的文件语义预览）不进这里，走 preview store 的聊天位签。
 * 签类型与 preview store 共用 PreviewTab（本面板签 path 恒空串，形状对齐让 BrowserPane 双面复用）。
 *
 * 消费方以 browser.mode/html/url/title/path 读「当前标签」——由 getters 代理；
 * 打开动作内部做去重（同 URL/同内联页复用已开标签并激活）。
 */
export const useBrowserStore = defineStore('browser', {
  state: () => ({
    tabs: [] as PreviewTab[],
    activeId: '',
    /** 打开次数计数：兼做 tab id 种子；mode 不变时重复 open 也触发面板展开/切 Tab 联动 */
    seq: 0,
  }),
  getters: {
    /** 当前激活标签（无标签 = undefined） */
    current(state): PreviewTab | undefined {
      return state.tabs.find((t) => t.id === state.activeId)
    },
    /* —— 单槽字段的只读代理 —— */
    mode(): 'none' | 'html' | 'url' | 'file' {
      return this.current?.mode ?? 'none'
    },
    html(): string {
      return this.current?.html ?? ''
    },
    url(): string {
      return this.current?.url ?? ''
    },
    title(): string {
      return this.current?.title ?? ''
    },
    /** 形状对齐位：浏览器签无文件语义，恒空串 */
    path(): string {
      return ''
    },
  },
  actions: {
    /** 通用入栈：去重键 = url / 内联页 html+title */
    pushTab(tab: Omit<PreviewTab, 'id'>) {
      const dup = this.tabs.find(
        (t) =>
          (tab.url && t.url === tab.url && tab.mode === 'url') ||
          (!tab.url && t.mode === 'html' && t.title === tab.title && t.html === tab.html),
      )
      if (dup) {
        this.activeId = dup.id
        this.seq++
        return
      }
      const id = `t${++this.seq}`
      this.tabs.push({ id, ...tab })
      this.activeId = id
      this.seq++
    },
    /** 内联页（代码块预览/技能详情/阅读页等，无文件语义） */
    openHtml(html: string, title = '') {
      this.pushTab({ mode: 'html', html, url: '', title, path: '' })
    },
    openUrl(url: string) {
      this.pushTab({ mode: 'url', html: '', url, title: '', path: '' })
    },
    /** 切换标签 */
    activate(id: string) {
      if (this.tabs.some((t) => t.id === id)) {
        this.activeId = id
        this.seq++
      }
    },
    /** 关闭标签：关的是激活签则激活右邻（无则左邻）；清空即回空态 */
    closeTab(id: string) {
      const idx = this.tabs.findIndex((t) => t.id === id)
      if (idx < 0) return
      this.tabs.splice(idx, 1)
      if (this.activeId === id) {
        const next = this.tabs[idx] ?? this.tabs[idx - 1]
        this.activeId = next?.id ?? ''
        this.seq++
      }
    },
    /** 清空全部 */
    close() {
      this.tabs = []
      this.activeId = ''
      this.seq++
    },
  },
})
