import { http } from './http'
import type {
  AppConfig,
  AppConfigPatch,
  CurrentModel,
  MarketSkillInfo,
  McpServerConfig,
  SaveConfigResult,
  SkillDetail,
  SkillInfo,
  ToolInfo,
  WorkspaceFileContent,
  WorkspaceFileInfo,
} from '@/types'

export function getConfig(): Promise<AppConfig> {
  return http.get('/api/config')
}

/** 保存部分配置字段（改什么存什么）；保存派生工作区存储位置时后端全量迁移并返回统计 */
export function updateConfig(patch: AppConfigPatch): Promise<SaveConfigResult> {
  return http.put('/api/config', patch)
}

/** 首启向导测连结果：ok=false 时 error 为可行动的失败原因（后端已译为人类可读文案） */
export interface TestProviderResult {
  success: boolean
  ok: boolean
  latencyMs?: number
  error?: string
}

/** 预配置测连（POST /api/providers/test）：GET {baseUrl}/models 验证密钥与接入点，不读不写全局配置 */
export function testProvider(body: {
  provider: string
  baseUrl: string
  apiKey: string
  model: string
}): Promise<TestProviderResult> {
  return http.post('/api/providers/test', body)
}

export function getCurrentModel(): Promise<CurrentModel> {
  return http.get('/api/config/model')
}

export type McpTestResult =
  | { ok: true; latencyMs: number; count: number; tools: string[] }
  | { ok: false; code: string; status?: number }

export function testMcp(body: McpServerConfig & { originalName?: string }): Promise<McpTestResult> {
  return http.post('/api/config/mcp/test', body)
}

export function listMcpServers(): Promise<McpServerConfig[]> {
  return http.get('/api/config/mcp')
}

export function listTools(): Promise<ToolInfo[]> {
  return http.get('/api/config/tools')
}

export function listSkills(): Promise<SkillInfo[]> {
  return http.get('/api/config/skills')
}

export function deleteSkill(name: string): Promise<{ success: boolean; message: string }> {
  return http.delete(`/api/config/skills/${encodeURIComponent(name)}`)
}

/** 搜索技能市场（代理 skills.sh，条目含本地已安装标记） */
export function searchMarketSkills(query: string): Promise<MarketSkillInfo[]> {
  return http.get(`/api/config/skills/market/search?q=${encodeURIComponent(query)}`)
}

/** 从技能市场安装技能（GitHub 技能包 → ~/.nanuk/skills/） */
export function installMarketSkill(id: string): Promise<{ success: boolean; name: string; message: string }> {
  return http.post('/api/config/skills/market/install', { id })
}

/** 在系统文件管理器中打开技能目录 */
export function revealSkillFolder(name: string): Promise<{ success: boolean }> {
  return http.post(`/api/config/skills/${encodeURIComponent(name)}/reveal`)
}

/** 技能详情：SKILL.md 正文（frontmatter 剥离）+ 脚本/附属文档清单 */
export function getSkillDetail(dir: string): Promise<SkillDetail> {
  return http.get(`/api/config/skills/${encodeURIComponent(dir)}/detail`)
}

/** 读取全局系统提示词（~/.nanuk/AGENT.md）；exists=false 时 content 为空 */
export function getAgentMd(): Promise<{ exists: boolean; content: string; defaultPrompt: string }> {
  return http.get('/api/config/agent-md')
}

/** 保存全局系统提示词并对当前 Agent 热生效；空内容 = 删除文件回退默认 */
export function saveAgentMd(content: string): Promise<{ success: boolean; message?: string }> {
  return http.put('/api/config/agent-md', { content })
}

/** 工作区文件列表；path 为空列根目录 */
/** sid 查询串：带会话 id 时后端按会话权威解析工作区（绑定 → 项目根；未绑定 → 派生沙箱） */
function sidQuery(sessionId?: string | null): string {
  return sessionId ? `&sessionId=${encodeURIComponent(sessionId)}` : ''
}

export function listWorkspaceFiles(path = '', sessionId?: string | null): Promise<WorkspaceFileInfo[]> {
  return http.get(`/api/config/files?path=${encodeURIComponent(path)}${sidQuery(sessionId)}`)
}

/** 文件内容预览（text 含 content；image 需另走 rawFileUrl；binary 不可预览） */
export function readFileContent(path: string, sessionId?: string | null): Promise<WorkspaceFileContent> {
  return http.get(`/api/config/file?path=${encodeURIComponent(path)}${sidQuery(sessionId)}`)
}

/** 图片预览原始字节 URL（直接作为 <img src>） */
export function rawFileUrl(path: string, sessionId?: string | null): string {
  return `/api/config/file/raw?path=${encodeURIComponent(path)}${sidQuery(sessionId)}`
}

/** 在系统文件管理器中定位工作区文件（Windows 资源管理器 /select 选中，mac Finder reveal） */
export function revealWorkspaceFile(path: string, sessionId?: string | null): Promise<{ success: boolean }> {
  return http.post(`/api/config/file/reveal?path=${encodeURIComponent(path)}${sidQuery(sessionId)}`)
}

/** 用系统默认程序打开工作区文件（从本地打开） */
export function openWorkspaceFile(path: string, sessionId?: string | null): Promise<{ success: boolean }> {
  return http.post(`/api/config/file/open?path=${encodeURIComponent(path)}${sidQuery(sessionId)}`)
}

/** 批量存在性探测（变更清单「已删除」过时标记）：逐路径返回是否为工作区内现存文件 */
export function filesExist(sessionId: string, paths: string[]): Promise<Record<string, boolean>> {
  return http.post('/api/config/files/exists', { sessionId, paths })
}

/** 撤回指定会话消息中由 write/edit/delete 记录的文件变更。 */
export interface UndoMessageChangesResult {
  success: boolean
  restored: number
  conflicts: string[]
  skipped?: string[]
  alreadyUndone?: boolean
}

export function undoMessageChanges(sessionId: string, messageId: string): Promise<UndoMessageChangesResult> {
  return http.post(`/api/chat/sessions/${encodeURIComponent(sessionId)}/undo/${encodeURIComponent(messageId)}`)
}

export interface UndoMessageChangesStatus {
  available: boolean
  restored: boolean
  conflicts: string[]
}

export function getUndoMessageChangesStatus(sessionId: string, messageId: string): Promise<UndoMessageChangesStatus> {
  return http.get(`/api/chat/sessions/${encodeURIComponent(sessionId)}/undo/${encodeURIComponent(messageId)}`)
}
