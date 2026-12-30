import { defineStore } from 'pinia'
import type { PreviewTab } from './preview'

/** 工作区「文件」选项卡的独立预览标签，不占用聊天区。 */
export const useWorkspaceFilePreviewStore = defineStore('workspaceFilePreview', {
  state: () => ({
    tabs: [] as PreviewTab[],
    activeId: '',
    seq: 0,
  }),
  getters: {
    current(state): PreviewTab | undefined {
      return state.tabs.find((tab) => tab.id === state.activeId)
    },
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
  },
  actions: {
    // 文件 Tab 始终保持源码查看，渲染预览走 BrowserPane 的 browser store。
    openHtml(_html: string, title = '', path = '') {
      if (path) this.openFile(path, title)
    },
    openFile(path: string, title = '') {
      // 文件工作区采用单文件工作流。文件树负责切换目标，避免编辑状态散落在多个标签中。
      const id = this.tabs[0]?.id ?? `wf${++this.seq}`
      const current = this.tabs[0]
      if (current) {
        Object.assign(current, { mode: 'file', html: '', url: '', title, path, refreshAt: ++this.seq })
      } else {
        this.tabs.push({ id, mode: 'file', html: '', url: '', title, path })
      }
      this.activeId = id
    },
    activate(id: string) {
      if (this.tabs.some((tab) => tab.id === id)) {
        this.activeId = id
        this.seq++
      }
    },
    closeTab(id: string) {
      const index = this.tabs.findIndex((tab) => tab.id === id)
      if (index < 0) return
      this.tabs.splice(index, 1)
      this.activeId = ''
      this.seq++
    },
    close() {
      this.tabs = []
      this.activeId = ''
      this.seq++
    },
  },
})
