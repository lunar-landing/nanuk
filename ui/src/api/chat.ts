import { http } from './http'
import type {
  ArchivedOverview,
  ChatSession,
  ContextInfo,
  HistoryMessage,
  NeedItem,
  SummaryInfo,
  TokenStat,
} from '@/types'

export function listSessions(): Promise<ChatSession[]> {
  return http.get('/api/chat/sessions')
}

export function createSession(title?: string): Promise<ChatSession> {
  return http.post('/api/chat/sessions', title ? { title } : {})
}

export function deleteSession(sessionId: string): Promise<{ success: boolean }> {
  return http.delete(`/api/chat/sessions/${encodeURIComponent(sessionId)}`)
}

/** 归档会话：数据保留，列表隐藏，设置 → 归档可恢复 */
export function archiveSession(sessionId: string): Promise<{ success: boolean }> {
  return http.post(`/api/chat/sessions/${encodeURIComponent(sessionId)}/archive`, {})
}

/** 恢复已归档会话 */
export function unarchiveSession(sessionId: string): Promise<{ success: boolean }> {
  return http.post(`/api/chat/sessions/${encodeURIComponent(sessionId)}/unarchive`, {})
}

/** 批量归档未绑定会话：workspace 为空的未归档会话一次收纳，设置 → 归档可恢复 */
export function archiveUnboundSessions(): Promise<{ success: boolean; archived: number }> {
  return http.post('/api/chat/sessions/archive-unbound', {})
}

/** 归档总览（设置 → 归档页）：已归档项目 + 已归档会话 */
export function getArchivedOverview(): Promise<ArchivedOverview> {
  return http.get('/api/chat/archived')
}

/** 重命名会话；title 传 null/空串恢复自动标题 */
export function renameSession(sessionId: string, title: string | null): Promise<{ success: boolean }> {
  return http.put(`/api/chat/sessions/${encodeURIComponent(sessionId)}/title`, { title })
}

export function getMessages(sessionId: string): Promise<HistoryMessage[]> {
  return http.get(`/api/chat/sessions/${encodeURIComponent(sessionId)}/messages`)
}

/** 编辑重发前置截断：删除第 userIndex（0 基）条用户消息及其后全部消息（含该条，后端重写 session 存储） */
export function truncateMessages(sessionId: string, userIndex: number): Promise<{ removed: number }> {
  return http.post(`/api/chat/sessions/${encodeURIComponent(sessionId)}/truncate`, { userIndex })
}

/**
 * 绑定/解绑工作区：唯一写入口（binding.json 后端权威）。
 * workspace 为 null/undefined = 解绑回派生沙箱；create=true 时目录不存在会先创建；
 * 流式期间后端 409（ApiError.message 为原因）。
 */
export function bindSession(
  sessionId: string,
  workspace: string | null,
  create = false,
): Promise<{ success: boolean; session: ChatSession }> {
  return http.post(`/api/chat/sessions/${encodeURIComponent(sessionId)}/bind`, { workspace, create })
}

export function getTokenStats(days = 30): Promise<TokenStat[]> {
  return http.get(`/api/chat/stats/tokens?days=${days}`)
}

/** 会话上下文视图数据（输入框底部只读状态条） */
export function getContextInfo(sessionId: string): Promise<ContextInfo> {
  return http.get(`/api/chat/context?sessionId=${encodeURIComponent(sessionId)}`)
}

/** 手动压缩：无视触发线立即一次性压缩会话历史 */
export function compactSession(
  sessionId: string,
): Promise<{ success: boolean; compressed?: boolean; from?: number; to?: number }> {
  return http.post(`/api/chat/sessions/${encodeURIComponent(sessionId)}/compact`)
}

/** 当前会话全部压缩摘要（时间倒序） */
export function getSummaries(sessionId: string): Promise<{ success: boolean; summaries: SummaryInfo[] }> {
  return http.get(`/api/chat/sessions/${encodeURIComponent(sessionId)}/summaries`)
}

/** 需要我聚合：全会话 ask_user/审批事件（待处理 + 已完成，时间倒序） */
export function getNeedsMe(): Promise<{ success: boolean; items: NeedItem[] }> {
  return http.get('/api/chat/needs-me')
}

/** 审批卡/反问卡应答：恢复挂起的 ReAct 循环 */
export function interact(sessionId: string, requestId: string, action: string): Promise<{ resolved: boolean }> {
  return http.post('/api/chat/interact', { sessionId, requestId, action })
}
