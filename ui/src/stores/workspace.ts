import { defineStore } from 'pinia'
import { archiveWorkspace as apiArchiveWs, getPinnedWorkspaces, getWorkspaceInfo, pinWorkspace as apiPinWs, unarchiveWorkspace as apiUnarchiveWs } from '@/api/workspace'
import { listWorkspaceFiles } from '@/api/config'
import { pathBaseName } from '@/utils/format'
import { usePreviewStore } from '@/stores/preview'
import { useBrowserStore } from '@/stores/browser'
import { useWorkspaceFilePreviewStore } from '@/stores/workspaceFilePreview'
import type { WorkspaceFileInfo, WorkspaceRef } from '@/types'

/** 文件树活动徽标（步骤事件驱动：R=读 W=写 M=改） */
export type FileBadgeKind = 'R' | 'W' | 'M'

export const useWorkspaceStore = defineStore('workspace', {
  state: () => ({
    /** 活跃会话绑定工作区的镜像（session store 切会话/换绑时写入；null = 派生沙箱态） */
    current: null as { path: string; name: string } | null,
    recent: [] as WorkspaceRef[],
    /** 已置顶项目（路径 + 置顶时刻；会话列表编码模式浮顶排序消费） */
    pins: [] as { path: string; pinnedAt: string | null }[],
    /** 后端互斥标志：对话流进行中禁止换绑 */
    streaming: false,
    /** 根级文件列表（子目录由 TreeNode 懒加载；绑定/会话变化后清空待重载） */
    fileTree: [] as WorkspaceFileInfo[],
    /** 路径 → 徽标（本轮对话的瞬时活动标记，新一轮发送时清空） */
    fileBadges: {} as Record<string, FileBadgeKind>,

    /** 工作区面板 UI 状态（对齐旧版 steps-panel 的 collapsed/maximized/tabs）；默认收起，右侧悬浮钮可展开 */
    panelCollapsed: true,
    panelMaximized: false,
    activeTab: 'wsFiles' as 'wsChanges' | 'wsFiles' | 'wsPreview',
    /** 审查/文件 Tab 有新内容但未激活时的提示圆点 */
    tabDots: { wsChanges: false, wsFiles: false } as Record<string, boolean>,
    /** 文件树按路径定位最近一次变更，消息卡片按消息 ID 定位整轮变更。 */
    pendingChangeFocus: null as { path: string } | { messageId: string } | null,
    /** 绑定选择弹窗开合（chip 菜单 / 引导条等多入口共享，App 层读取渲染） */
    pickerOpen: false,
  }),

  actions: {
    /** 最近列表与流式互斥标志（供绑定弹窗使用；current 镜像不经此更新） */
    async refresh() {
      const info = await getWorkspaceInfo()
      this.recent = info.recent
      this.streaming = info.streaming
      return info
    },

    /** 归档项目：最近列表即时摘除；绑定会话的侧栏隐藏由 session store reloadAndPrune 同步 */
    async archiveWorkspace(path: string) {
      await apiArchiveWs(path)
      await this.refresh()
    },

    /** 恢复已归档项目（设置 → 归档页）：回到最近列表 */
    async restoreWorkspace(path: string) {
      await apiUnarchiveWs(path)
      await this.refresh()
    },

    /** 已置顶项目清单（会话列表挂载/置顶操作后刷新） */
    async loadPins() {
      try {
        this.pins = await getPinnedWorkspaces()
      } catch {
        this.pins = []
      }
    },

    /** 置/清项目置顶：后端落 workspaces.json 后刷新本地镜像 */
    async setPinned(path: string, pinned: boolean) {
      await apiPinWs(path, pinned)
      await this.loadPins()
    },

    /**
     * 会话域镜像同步：活跃会话切换 / 换绑完成时由 session store 调用。
     * current 随绑定重写，会话域数据（文件树、徽标、预览）整体失效；返回绑定是否变化。
     */
    applySessionWorkspace(workspace: string | null | undefined): boolean {
      const path = workspace || null
      const changed = (this.current?.path ?? null) !== path
      this.current = path ? { path, name: pathBaseName(path) } : null
      this.fileTree = []
      this.fileBadges = {}
      // 会话域预览整体失效：聊天位文件签与面板浏览器签都不跨会话残留
      usePreviewStore().close()
      useBrowserStore().close()
      useWorkspaceFilePreviewStore().close()
      return changed
    },

    async loadFileTree(sessionId?: string | null) {
      this.fileTree = await listWorkspaceFiles('', sessionId)
    },

    setBadge(path: string, kind: FileBadgeKind) {
      this.fileBadges[path] = kind
    },

    /** 读操作结束清除 R 瞬时徽标 */
    removeBadge(path: string) {
      delete this.fileBadges[path]
    },

    /** 新一轮发送时清空瞬时徽标（R 移除，W 转为 M 落定；对齐旧版 clearTransientBadges） */
    clearTransientBadges() {
      const next: Record<string, FileBadgeKind> = {}
      for (const [path, kind] of Object.entries(this.fileBadges)) {
        if (kind === 'R') continue
        next[path] = 'M'
      }
      this.fileBadges = next
    },

    togglePanel() {
      this.panelCollapsed = !this.panelCollapsed
      // 关闭时立即退出放大态（对齐旧版：不播还原动画，避免与折叠动画打架）
      if (this.panelCollapsed) this.panelMaximized = false
    },

    toggleMaximize() {
      this.panelMaximized = !this.panelMaximized
    },

    switchTab(tab: 'wsChanges' | 'wsFiles' | 'wsPreview') {
      this.activeTab = tab
      delete this.tabDots[tab]
    },

    /** 文件区（文件树）点击工作区文件：在工作区「文件」Tab 的左侧查看区打开。 */
    openFilePreview(path: string) {
      useWorkspaceFilePreviewStore().openFile(path)
      this.panelCollapsed = false
      this.switchTab('wsFiles')
    },

    /** 打开/关闭绑定选择弹窗 */
    openPicker() {
      this.pickerOpen = true
    },

    closePicker() {
      this.pickerOpen = false
    },

    /** 徽标点击跳转审查面板并定位文件（对齐旧版 fileTree click → ChangesPanel.openFile） */
    requestFileFocus(path: string) {
      this.pendingChangeFocus = { path }
    },

    reviewMessageChanges(messageId: string) {
      this.panelCollapsed = false
      this.switchTab('wsChanges')
      this.pendingChangeFocus = { messageId }
    },

  },
})
