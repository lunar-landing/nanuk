import { http } from './http'

/** 单回合用量记录(监控页数据源;本地 usage jsonl) */
export interface UsageEntry {
  ts: number
  session: string
  model: string
  turns: number
  promptTokens: number
  completionTokens: number
  cachedTokens: number
  ms: number
  trunc: number
  compact: number
  overflow: number
}

/** 全部用量条目(本地聚合,前端按时间/模型筛选) */
export function getUsageEntries(): Promise<{ entries: UsageEntry[] }> {
  return http.get('/api/usage')
}
