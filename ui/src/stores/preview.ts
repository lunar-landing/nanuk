import { defineStore } from 'pinia'

/**
 * 聊天位文件签状态（多标签页）：工作区文件点击后占住聊天区位置（FileTabsView → BrowserPane 渲染），
 * 签全关回到聊天。html/md 文件渲染页与代码/图片文件都是文件语义签（path 非空）；
 * 内联页/外部网页不进这里，走 browser store 的面板浏览器签。
 *
 * 消费方以 preview.mode/html/url/title/path 读「当前标签」——由 getters 代理；
 * 打开动作内部做去重（同文件复用已开标签并激活）。
 */
export interface PreviewTab {
  id: string
  /** html=srcdoc 渲染页（html/md 文件）；file=工作区文件（FilePreview 渲染）；url 仅 browser 面板签使用（类型共用） */
  mode: 'html' | 'url' | 'file'
  html: string
  url: string
  /** 文件语义路径（即预览目标，地址栏面包屑 + 文件动作） */
  path: string
  /** 渲染页标题（文件名） */
  title: string
  /** 刷新戳：同路径签被再次打开时打点，FilePreview watch 之重读磁盘（同路径重点击不陈旧） */
  refreshAt?: number
}

export const usePreviewStore = defineStore('preview', {
  state: () => ({
    tabs: [] as PreviewTab[],
    activeId: '',
    /** 打开次数计数：兼做 tab id 种子；mode 不变时重复 open 也触发去重复用签的激活 */
    seq: 0,
    /** 聊天位预览收起（回到会话不关签）：任何打开动作都会重新展开 */
    hidden: false,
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
    path(): string {
      return this.current?.path ?? ''
    },
    /** 聊天区是否占位：无签或预览已收起（回到会话）= 聊天显示；与聊天位预览互斥，App/FileTabsView 共用 */
    chatVisible(): boolean {
      return this.tabs.length === 0 || this.hidden
    },
  },
  actions: {
    /** 通用入栈：去重键 = 文件 path（同文件复用已开签并激活）；打开即重新展开收起态。
     *  同路径重开 = 载荷刷新 + 打 refreshAt 戳（FilePreview 重读磁盘），同名文件重复点击不陈旧 */
    pushTab(tab: Omit<PreviewTab, 'id'>) {
      const dup = this.tabs.find((t) => !!tab.path && t.path === tab.path)
      if (dup) {
        Object.assign(dup, tab, { refreshAt: ++this.seq })
        this.activeId = dup.id
        this.hidden = false
        return
      }
      const id = `t${++this.seq}`
      this.tabs.push({ id, ...tab })
      this.activeId = id
      this.hidden = false
      this.seq++
    },
    /** html/md 文件渲染页签（srcdoc，md 先转阅读页） */
    openHtml(html: string, title = '', path = '') {
      this.pushTab({ mode: 'html', html, url: '', title, path })
    },
    /** 工作区文件签（非 html/md 的代码/图片等）：BrowserPane 内交 FilePreview 渲染 */
    openFile(path: string, title = '') {
      this.pushTab({ mode: 'file', html: '', url: '', title, path })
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
      this.hidden = false
      this.seq++
    },
  },
})
