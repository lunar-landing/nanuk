import { http } from './http'
import type { BrowseResult, SwitchResult, WorkspaceInfo } from '@/types'

export function getWorkspaceInfo(): Promise<WorkspaceInfo> {
  return http.get('/api/workspace')
}

/** path 为空返回盘符列表；400 时抛 ApiError（message 为后端原因） */
export function browse(path?: string): Promise<BrowseResult> {
  const q = path ? `?path=${encodeURIComponent(path)}` : ''
  return http.get(`/api/workspace/browse${q}`)
}

/**
 * 切换工作区。成功时 changed 表示路径是否真的变化；
 * 目录不存在返回 { success:false, code:'NOT_FOUND' }（前端给「创建并打开」选项）；
 * 有对话流进行中返回 409（ApiError.code='BUSY'）。
 */
export function switchWorkspace(path: string, create = false): Promise<SwitchResult> {
  return http.post('/api/workspace/switch', { path, create })
}

/** 归档项目：从最近列表/侧栏分组隐藏，项目目录与绑定会话数据保留（设置 → 归档可恢复） */
export function archiveWorkspace(path: string): Promise<{ success: boolean }> {
  return http.post('/api/workspace/archive', { path })
}

/** 恢复已归档项目（其绑定会话随之回到侧栏） */
export function unarchiveWorkspace(path: string): Promise<{ success: boolean }> {
  return http.post('/api/workspace/unarchive', { path })
}

/** 置/清项目置顶（会话列表编码模式下该项目组浮顶） */
export function pinWorkspace(path: string, pinned: boolean): Promise<{ success: boolean }> {
  return http.post('/api/workspace/pin', { path, pinned })
}

/** 已置顶项目清单（路径 + 置顶时刻 ISO-8601，组间按 pinnedAt 降序） */
export function getPinnedWorkspaces(): Promise<{ path: string; pinnedAt: string | null }[]> {
  return http.get('/api/workspace/pins')
}
