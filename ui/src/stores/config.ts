import { defineStore } from 'pinia'
import { getConfig, getCurrentModel, listSkills, listTools, updateConfig, deleteSkill as apiDeleteSkill } from '@/api/config'
import type { AppConfigPatch, AppConfig, CurrentModel, SaveConfigResult, SkillInfo, ToolInfo } from '@/types'

/** 设置与模型信息。主题切换独立在 composables/theme.ts（全局单例，非业务配置） */
export const useConfigStore = defineStore('config', {
  state: () => ({
    config: null as AppConfig | null,
    skills: [] as SkillInfo[],
    tools: [] as ToolInfo[],
    currentModel: null as CurrentModel | null,
    /** 前端选中的模型名（发消息随请求携带，不落后端配置；空=后端默认） */
    selectedModel: '',
    /** 深度思考三态（按模型名记忆，localStorage 持久化）：auto=不发参数走模型默认；on/off=显式开/关 */
    thinkingMap: {} as Record<string, string>,
    /** 权限模式两档：operation=操作模式（读写权限另由 perm 管）| readonly=只读问答；localStorage 持久化 */
    mode: ((): string => {
      const v = localStorage.getItem('qualia.chatMode')
      // 旧值迁移：agent/ask（旧二档命名）→ operation / readonly；四档中间值归一到 operation
      if (v === 'readonly' || v === 'ask') return 'readonly'
      return 'operation'
    })(),
    /** 读写权限两档（仅操作模式生效）：ask_every 每次询问（默认）| full 完全访问 */
    perm: ((): string => {
      const mode = localStorage.getItem('qualia.chatMode')
      const perm = localStorage.getItem('qualia.filePerm')
      // 旧值迁移：sandbox（三档时代）→ ask_every
      if (perm === 'ask_every' || perm === 'full') return perm
      if (perm === 'sandbox') return 'ask_every'
      // 旧四档 chatMode 迁移：每次询问/完全访问曾是 chatMode 的取值
      if (mode === 'ask_every') return 'ask_every'
      if (mode === 'full') return 'full'
      return 'ask_every'
    })(),
    loading: false,
    saving: false,
  }),

  getters: {
    models: (state) => state.config?.models ?? [],
    defaultModel: (state) => state.config?.defaultModel ?? '',
    workspacePath: (state) => state.config?.workspace ?? null,
    modelReady: (state) => !!state.currentModel?.configured,
    /** 当前选中模型的思考三态（无记录时归 auto） */
    thinking: (state) => state.thinkingMap[state.selectedModel] ?? 'auto',
  },

  actions: {
    /** 启动时全量加载（配置+技能+工具+当前模型） */
    async loadAll() {
      this.loading = true
      try {
        const [cfg, skills, tools, model] = await Promise.all([
          getConfig(),
          listSkills(),
          listTools(),
          getCurrentModel(),
        ])
        this.config = cfg
        this.skills = skills
        this.tools = tools
        this.currentModel = model
        if (!this.selectedModel && cfg.defaultModel) this.selectedModel = cfg.defaultModel
        this.loadThinking()
      } finally {
        this.loading = false
      }
    },

    /** 保存部分字段（apiKey 掩码规则由后端合并处理）；成功后回读并重置模型选择（对齐旧版 refreshModelSelector） */
    async save(patch: AppConfigPatch): Promise<SaveConfigResult> {
      this.saving = true
      try {
        const res = await updateConfig(patch)
        this.config = await getConfig()
        this.currentModel = await getCurrentModel()
        this.selectedModel = this.config?.defaultModel ?? ''
        return res
      } finally {
        this.saving = false
      }
    },

    async refreshSkills() {
      this.skills = await listSkills()
    },

    async deleteSkill(name: string) {
      await apiDeleteSkill(name)
      await this.refreshSkills()
    },

    selectModel(name: string) {
      this.selectedModel = name
    },

    /** 切换当前模型的思考三态并持久化（localStorage，重启后保留） */
    setThinking(model: string, mode: 'auto' | 'on' | 'off') {
      const map = { ...this.thinkingMap, [model]: mode }
      this.thinkingMap = map
      try { localStorage.setItem('qualia.thinking', JSON.stringify(map)) } catch { /* 存储不可用时仅本次会话生效 */ }
    },

    /** 启动时恢复思考三态记忆（loadAll 调用） */
    loadThinking() {
      try { this.thinkingMap = JSON.parse(localStorage.getItem('qualia.thinking') ?? '{}') } catch { this.thinkingMap = {} }
    },

    /** 切换模式并持久化（操作/只读两档；读写权限由 setPerm 单独管） */
    setMode(mode: 'operation' | 'readonly') {
      this.mode = mode
      localStorage.setItem('qualia.chatMode', mode)
    },

    /** 切换读写权限并持久化（每次询问/完全访问两档，仅操作模式生效） */
    setPerm(perm: 'ask_every' | 'full') {
      this.perm = perm
      localStorage.setItem('qualia.filePerm', perm)
    },
  },
})
