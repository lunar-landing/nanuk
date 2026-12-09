import { defineStore } from 'pinia'
import {
  listMemories,
  createMemory,
  updateMemory,
  setMemoryEnabled,
  deleteMemory,
} from '@/api/memory'
import { useWorkspaceStore } from '@/stores/workspace'
import { pathBaseName } from '@/utils/format'
import type { Memory, MemoryType, MemoryLink } from '@/types'

/** 新建/编辑浮层：create 携带预选作用域；edit 绑定记忆 id */
export type MemoryDialog = { mode: 'create'; scope?: string } | { mode: 'edit'; id: string } | null

/**
 * 长期记忆：全量记忆数据（含停用与其他项目，分组由视图现算）。
 * 视图为设置弹窗「扩展 → 记忆」的列表单视图（图谱视图已按拍板移除），本 store 只承载
 * 数据 + 浮层开合。变更生效模型：这里只写 memories.json，提示词由后端每对话 recompose，无需任何刷新动作。
 */
export const useMemoryStore = defineStore('memory', {
  state: () => ({
    list: [] as Memory[],
    projectScopes: [] as string[],
    loading: false,
    dialog: null as MemoryDialog,
  }),

  getters: {
    /** 当前工作区路径（null = 未绑定，项目枢纽只剩其他项目分组语义） */
    currentPath: (): string => useWorkspaceStore().current?.path ?? '',
    /** 当前项目名（枢纽胶囊文案） */
    currentName: (): string => useWorkspaceStore().current?.name ?? '',

    /** 全局组（含停用条目，停用节点图谱以虚线呈现） */
    globalMemories: (s): Memory[] => s.list.filter((m) => m.scope === 'global'),

    /**
     * 项目记忆分组：一个作用域一组、各自带项目名——记忆的数据模型只有
     * 「全局 / 属于某个具体项目」两态，「当前项目」不是类别，只是恰好被
     * 当前工作区命中的那一组（置顶 + current 标记），供列表分组与图谱枢纽共用。
     */
    projectGroups(): { scope: string; name: string; memories: Memory[]; current: boolean }[] {
      const ws = this.currentPath.toLowerCase()
      const byScope = new Map<string, Memory[]>()
      for (const m of this.list) {
        if (m.scope === 'global') continue
        const arr = byScope.get(m.scope)
        if (arr) arr.push(m)
        else byScope.set(m.scope, [m])
      }
      return [...byScope.entries()]
        .map(([scope, memories]) => ({
          scope,
          name: pathBaseName(scope) || scope,
          memories,
          current: scope.toLowerCase() === ws,
        }))
        .sort((a, b) => Number(b.current) - Number(a.current) || a.name.localeCompare(b.name))
    },

    byId: (s): Record<string, Memory> => {
      const out: Record<string, Memory> = {}
      for (const m of s.list) out[m.id] = m
      return out
    },
  },

  actions: {
    async load() {
      this.loading = true
      try {
        const res = await listMemories()
        this.list = res.memories
        this.projectScopes = res.projectScopes
      } finally {
        this.loading = false
      }
    },

    // ===== 写操作（REST 成功后就地同步；校验 400 抛 ApiError 给调用方提示） =====
    async create(content: string, type: MemoryType, scope: string): Promise<Memory> {
      const m = await createMemory({ content, type, scope, source: '手动录入' })
      this.list = [...this.list, m]
      return m
    },

    async edit(id: string, patch: { content?: string; type?: MemoryType; scope?: string }) {
      const m = await updateMemory(id, patch)
      this.applyUpdated(m)
      return m
    },

    async toggleEnabled(m: Memory) {
      this.applyUpdated(await setMemoryEnabled(m.id, !m.enabled))
    },

    /** 整组启停（枢纽概览「停用整组」）：逐条落盘后统一重拉 */
    async setGroupEnabled(scope: string, enabled: boolean) {
      const targets = this.list.filter((m) => m.scope === scope && m.enabled !== enabled)
      for (const m of targets) await setMemoryEnabled(m.id, enabled)
      await this.load()
    },

    async remove(id: string) {
      await deleteMemory(id)
      this.list = this.list.filter((m) => m.id !== id)
    },

    applyUpdated(m: Memory) {
      const idx = this.list.findIndex((x) => x.id === m.id)
      if (idx >= 0) this.list[idx] = m
    },

    // ===== 新建/编辑浮层 =====
    openCreate(scope?: string) {
      this.dialog = { mode: 'create', scope }
    },
    openEdit(id: string) {
      this.dialog = { mode: 'edit', id }
    },
    closeDialog() {
      this.dialog = null
    },
  },
})

export type { Memory, MemoryType, MemoryLink }
