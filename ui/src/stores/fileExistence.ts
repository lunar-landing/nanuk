import { defineStore } from 'pinia'
import { filesExist } from '@/api/config'

/**
 * 工作区文件存在性缓存（变更清单「已删除」过时标记的数据源）：
 * 按会话缓存 path → 是否现存；同路径只探一次，批次合并防并发重复请求。
 * 探测失败保持未知（existsOf 返回 null → 不标过时，点击走原预览流程）。
 */
export const useFileExistenceStore = defineStore('fileExistence', {
  state: () => ({
    bySid: {} as Record<string, Record<string, boolean>>,
  }),

  getters: {
    /** null = 未知（未探测/探测失败），true = 现存，false = 已删除 */
    existsOf(state) {
      return (sid: string, path: string): boolean | null => state.bySid[sid]?.[path] ?? null
    },
  },

  actions: {
    async probe(sid: string, paths: string[]) {
      if (!sid || !paths.length) return
      const cache = (this.bySid[sid] ??= {})
      const pending = [...new Set(paths.filter((p) => p && cache[p] === undefined && !inflight.has(inflightKey(sid, p))))]
      if (!pending.length) return
      pending.forEach((p) => inflight.add(inflightKey(sid, p)))
      try {
        const result = await filesExist(sid, pending)
        const map = this.bySid[sid] ??= {}
        for (const p of pending) map[p] = !!result[p]
      } catch {
        /* 探测失败：保持未知态，下次挂载重试 */
      } finally {
        pending.forEach((p) => inflight.delete(inflightKey(sid, p)))
      }
    },
  },
})

const inflight = new Set<string>()
const inflightKey = (sid: string, path: string) => `${sid}\n${path}`
