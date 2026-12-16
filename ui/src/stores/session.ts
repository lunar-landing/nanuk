import { defineStore } from 'pinia'
import {
  archiveSession as apiArchive,
  bindSession as apiBind,
  createSession as apiCreate,
  deleteSession as apiDelete,
  listSessions,
  renameSession as apiRename,
  unarchiveSession as apiUnarchive,
} from '@/api/chat'
import { useChatStore } from '@/stores/chat'
import { useMaterialsStore } from '@/stores/materials'
import { useSchedulesStore } from '@/stores/schedules'
import { useSkillsStore } from '@/stores/skills'
import { useMemoryStore } from '@/stores/memory'
import { useWorkspaceStore } from '@/stores/workspace'
import { useSessionGroupMode } from '@/composables/sessionGroupMode'
import type { ChatSession } from '@/types'

/** 新会话默认标题（创建时占位，首轮发送后就地替换为消息截断文本） */
export const DEFAULT_SESSION_TITLE = '新会话'

/** 刷新新增行高亮的清除定时器（文件级，不进响应式 state） */
let freshTimer: number | undefined

/** 切入聊天区时收起全部主区覆盖视图（资料库/任务中心/技能管理/记忆图谱） */
function closeOverlayViews() {
  useMaterialsStore().closeView()
  useSchedulesStore().closeView()
}

/** 会话列表与切换（对齐旧版：删除当前会话后回到欢迎态，重命名空标题恢复自动标题） */
export const useSessionStore = defineStore('session', {
  state: () => ({
    sessions: [] as ChatSession[],
    currentSessionId: null as string | null,
    loading: false,
    /** 手动刷新进行中：驱动刷新钮旋转动效（与 loading 分离——rename 恢复标题等内部重拉不触发动效） */
    refreshing: false,
    /** 最近一次刷新新增的会话 id：列表行短暂落位高亮，2.2s 后自动清空 */
    freshIds: [] as string[],
    /**
     * 最近所在会话绑定的工作空间（编码模式新建会话的继承源）。
     * 与 workspaceStore 镜像刻意分离：镜像会被草稿态（prepareDraft）清空，
     * 继承源要穿过草稿活到首条消息真正 createSession 的时刻。
     */
    lastWorkspace: null as string | null,
  }),

  getters: {
    currentSession: (state): ChatSession | null =>
      state.sessions.find((s) => s.id === state.currentSessionId) ?? null,
  },

  actions: {
    async loadSessions() {
      this.loading = true
      try {
        this.sessions = await listSessions()
      } finally {
        this.loading = false
      }
    },

    /**
     * 手动刷新会话列表（侧栏刷新钮）：与 loadSessions 的差异全在反馈——
     * 旋钮动效走 refreshing；刷新带回的新会话记入 freshIds（行软色落位 2.2s），
     * 让「这次刷新带来了什么」可见，而不是列表无声置换。
     */
    async refreshSessions() {
      if (this.refreshing) return
      this.refreshing = true
      const before = new Set(this.sessions.map((s) => s.id))
      try {
        this.sessions = await listSessions()
        const added = this.sessions.filter((s) => !before.has(s.id)).map((s) => s.id)
        if (added.length) {
          this.freshIds = added
          window.clearTimeout(freshTimer)
          freshTimer = window.setTimeout(() => {
            this.freshIds = []
          }, 2200)
        }
      } finally {
        this.refreshing = false
      }
    },

    /** 调后端创建（占位标题，首轮发送后就地更新），置为当前会话 */
    async createSession(title = DEFAULT_SESSION_TITLE): Promise<ChatSession> {
      const session = await apiCreate(title)
      this.sessions.unshift(session)
      this.currentSessionId = session.id
      // 主区覆盖视图（资料库/任务中心/技能）随切入聊天区关闭
      closeOverlayViews()
      // 编码模式下继承最近所在会话的项目为默认工作空间（通用模式维持未绑定=全局默认）；
      // 继承失败（目录被删等）静默回落未绑定，不阻断建会话
      const inherit = useSessionGroupMode().mode.value === 'workspace' ? this.lastWorkspace : null
      if (inherit) {
        try {
          await this.bindSession(session.id, inherit)
          return this.sessions.find((s) => s.id === session.id) ?? session
        } catch {
          /* fall through：按未绑定收尾 */
        }
      }
      // 新会话未绑定：工作区镜像必须清空——否则残留上一会话的绑定，chip 会误显示已选中
      useWorkspaceStore().applySessionWorkspace(session.workspace ?? null)
      return session
    },

    /**
     * 进入空白草稿态（+ 按钮入口）：不调后端、不进列表——首条消息发出时才由
     * 发送链路按需 createSession（InputArea/useChatStream 已有该路径），空会话零残留。
     */
    prepareDraft() {
      this.currentSessionId = null
      closeOverlayViews()
      // 草稿态预显继承源：编码模式下 chip 即刻亮出最近项目（真正绑定发生在发送时的
      // createSession），否则点 + 后 chip 空着会被当成「没生效」。通用模式维持未绑定。
      // 弃草稿切走时由 switchTo 重镜像，不会残留
      const inherit = useSessionGroupMode().mode.value === 'workspace' ? this.lastWorkspace : null
      useWorkspaceStore().applySessionWorkspace(inherit)
    },

    switchTo(sessionId: string) {
      this.currentSessionId = sessionId
      // 切入即视为已读：清除后台会话完成提示
      useChatStore().clearUnread(sessionId)
      // 主区覆盖视图（资料库/任务中心/技能）随切入聊天区关闭——否则浮层盖住聊天区，看似切换失败
      closeOverlayViews()
      // 绑定镜像同步 + 会话域数据失效（文件树随新会话的工作区重载）
      const target = this.sessions.find((s) => s.id === sessionId)
      useWorkspaceStore().applySessionWorkspace(target?.workspace)
      // 继承源随切换更新（未绑定会话置空：从通用会话新建不应继承更早的项目）
      this.lastWorkspace = target?.workspace ?? null
      // 历史懒加载由 ChatArea 渲染时触发（ensureHistory），store 不耦合加载时序
    },

    /**
     * 换绑/解绑工作区（绑定唯一写入口 = 后端 bind API；流式 409 由后端裁决抛 ApiError）。
     * 用返回的 session 就地替换本地条目；当前会话同步镜像并失效会话域数据。
     */
    async bindSession(sessionId: string, workspace: string | null, create = false) {
      const { session } = await apiBind(sessionId, workspace, create)
      const idx = this.sessions.findIndex((s) => s.id === sessionId)
      if (idx >= 0) {
        // 新会话（尚无消息）后端仅返回轻量条目（title/workspace）：就地合并，缺失字段保留本地
        this.sessions[idx] = { ...this.sessions[idx], ...session, id: sessionId }
      }
      if (this.currentSessionId === sessionId) {
        // 回显以响应为准，请求参数兜底（响应缺 workspace 时本地仍能立即可见）
        const ws = session?.workspace ?? (workspace || null)
        useWorkspaceStore().applySessionWorkspace(ws)
        // 手动换绑也是继承源（当前会话换项目后，新建应跟新项目）
        this.lastWorkspace = ws
      }
    },

    async removeSession(sessionId: string) {
      await apiDelete(sessionId)
      const idx = this.sessions.findIndex((s) => s.id === sessionId)
      if (idx >= 0) this.sessions.splice(idx, 1)
      if (this.currentSessionId === sessionId) this.currentSessionId = null
      useChatStore().clearSession(sessionId)
    },

    /** 归档会话（非破坏式删除）：后端只写标记，本地从列表摘除；当前会话被归档则回欢迎态 */
    async archiveSession(sessionId: string) {
      await apiArchive(sessionId)
      const idx = this.sessions.findIndex((s) => s.id === sessionId)
      if (idx >= 0) this.sessions.splice(idx, 1)
      if (this.currentSessionId === sessionId) {
        this.currentSessionId = null
        useWorkspaceStore().applySessionWorkspace(null)
      }
      useChatStore().clearSession(sessionId)
    },

    /** 恢复已归档会话（设置 → 归档页）：清标记后重拉列表 */
    async restoreSession(sessionId: string) {
      await apiUnarchive(sessionId)
      await this.loadSessions()
    },

    /**
     * 可见性变更后的列表同步（项目归档/恢复后调用）：重拉列表；
     * 当前会话若已不在列表（随项目被归档隐藏），回欢迎态并清会话域缓存。
     */
    async reloadAndPrune() {
      await this.loadSessions()
      if (this.currentSessionId && !this.sessions.some((s) => s.id === this.currentSessionId)) {
        const old = this.currentSessionId
        this.currentSessionId = null
        useChatStore().clearSession(old)
        useWorkspaceStore().applySessionWorkspace(null)
      }
    },

    /** 空标题/null 恢复自动标题：重拉列表取后端生成的标题 */
    async renameSession(sessionId: string, title: string | null) {
      await apiRename(sessionId, title || null)
      const target = this.sessions.find((s) => s.id === sessionId)
      if (!target) return
      if (title) {
        target.title = title
      } else {
        await this.loadSessions()
      }
    },
  },
})
