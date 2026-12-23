import { http } from './http'

/** /api/modules 自省条目（plugin-spec-v0） */
export interface ModuleInfo {
  id: string
  requires: string[]
  requiresOk: boolean
  enabled: boolean
  nav: boolean
  routes: string[]
  tools: string[]
}

/** 已装模块清单（含启停状态） */
export function getModules(): Promise<{ success: boolean; modules: ModuleInfo[] }> {
  return http.get('/api/modules')
}

/** 运行时装载（即时生效，持久化到 ~/.nanuk/plugins.json） */
export function enableModule(id: string): Promise<{ success: boolean; id: string; enabled: boolean }> {
  return http.post(`/api/modules/${id}/enable`)
}

/** 运行时卸载（即时生效，持久化到 ~/.nanuk/plugins.json） */
export function disableModule(id: string): Promise<{ success: boolean; id: string; enabled: boolean }> {
  return http.post(`/api/modules/${id}/disable`)
}

// ───────────────────────── 外部插件（plugin-spec-v1） ─────────────────────────

export interface ExternalPluginInfo {
  id: string
  name: string
  version: string
  description: string
  author: string
  type: string
  enabled: boolean
  dir: string
  mcp?: { transport: string; url?: string; command?: string; args?: string[] }
  /** 界面声明（v1.1）：导航项 + 整栏 iframe 视图 */
  ui?: { entry: string; icon?: string; label?: string; order?: number }
}

/** 外部插件清单 */
export function listExternal(): Promise<{ success: boolean; plugins: ExternalPluginInfo[] }> {
  return http.get('/api/plugins/external')
}

/** 从 zip 包安装（multipart 字段 file） */
export function installZip(file: File): Promise<{ success: boolean; plugin: ExternalPluginInfo }> {
  const form = new FormData()
  form.append('file', file)
  return http.postForm('/api/plugins/install/zip', form)
}

/** 从 git 仓库安装 */
export function installGit(url: string): Promise<{ success: boolean; plugin: ExternalPluginInfo }> {
  return http.post('/api/plugins/install/git', { url })
}

/** 外部插件启停（运行时生效） */
export function setExternalEnabled(id: string, on: boolean): Promise<{ success: boolean; id: string; enabled: boolean }> {
  return http.post(`/api/plugins/external/${id}/${on ? 'enable' : 'disable'}`)
}

/** 卸载外部插件（删目录 + 清状态） */
export function uninstallExternal(id: string): Promise<{ success: boolean; id: string }> {
  return http.delete(`/api/plugins/external/${id}`)
}

export interface MarketPlugin {
  id: string
  name: string
  version: string
  author: string
  description: string
  previewUrl?: string
  nightPreviewUrl?: string
  caption?: string
  title?: string
  paragraphs?: string[]
  usage?: string
}

export function getPluginMarket(): Promise<MarketPlugin[]> {
  return http.get('/api/plugins/market')
}

export function installMarketPlugin({ id, version }: MarketPlugin): Promise<{ success: boolean }> {
  return http.post('/api/plugins/market/install', { id, version })
}
