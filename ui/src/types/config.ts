export type ModelType = 'pay-as-you-go' | 'token-plan' | 'free'

export interface ModelConfig {
  name: string
  provider: string
  type: ModelType
  model: string
  baseUrl?: string
  /** GET 下发为掩码值（含 ****）；PUT 时空值或掩码值后端自动保留原配置 */
  apiKey?: string
}

export type McpTransport = 'streamable-http' | 'http-sse' | 'stdio'

export interface McpServerConfig {
  name: string
  transport?: McpTransport
  url?: string
  headers?: Record<string, string>
  enabled?: boolean
}

/** GET /api/config 响应 */
/** 桌面宠物配置（config.pet；缺省语义 = 开启·中号·全透明度·气泡开） */
export interface PetConfig {
  enabled: boolean
  /** 尺寸档：small | medium | large */
  size: string
  /** 窗口不透明度 0.4~1.0 */
  opacity: number
  /** 顶部任务气泡 */
  bubble: boolean
  character?: string | null
}

export interface AppConfig {
  /** 当前工作区绝对路径，启动未绑定时为 null */
  workspace: string | null
  defaultModel: string | null
  models: ModelConfig[]
  mcpServers: McpServerConfig[]
  disabledSkills: string[]
  disabledTools: string[]
  /** 派生工作区自定义存储位置；null = 默认 ~/.nanuk/workspaces */
  derivedWorkspaceDir: string | null
  /** 派生工作区默认根路径（供输入框 placeholder 展示） */
  defaultDerivedDir: string
  configFile: string
  /** ReAct 循环最大迭代数（后端缺省 1024） */
  maxIterations: number
  /** 摘要压缩开关（路径①滞回压缩；后端缺省 true） */
  summaryCompressionEnabled?: boolean
  /** 历史压缩触发线（预算百分比 50~95；后端缺省 80） */
  compactTriggerPct?: number
  /** 历史压缩预算钳制上限 tokens（后端缺省 500k） */
  compactBudgetClamp?: number
  /** 压缩预算 tokens（实填值；config 缺字段时后端按钳制默认 500k 生效） */
  maxContextTokens?: number | null
  /** 桌面宠物（后端缺省 None = 壳层默认值） */
  pet?: PetConfig
}

/** PUT /api/config 请求体：仅传需要更新的字段；maxContextTokens 用 0 作「清空=自动」哨兵（JSON 无法表达 null 清除） */
export type AppConfigPatch = Partial<
  Pick<AppConfig, 'defaultModel' | 'models' | 'mcpServers' | 'disabledSkills' | 'disabledTools' | 'derivedWorkspaceDir' | 'maxIterations' | 'summaryCompressionEnabled' | 'pet'>
> & { maxContextTokens?: number; compactTriggerPct?: number }

/** PUT /api/config 响应：保存派生工作区存储位置时附带全量迁移统计 */
export interface SaveConfigResult {
  success: boolean
  message: string
  /** 全量迁移：已搬迁的派生工作区数（仅存储位置变更时返回） */
  migrated?: number
  /** 迁移失败数（文件占用中，下次会话解析自动重试） */
  failed?: number
}

/** GET /api/config/model 响应 */
export interface CurrentModel {
  configured: boolean
  name?: string
  provider?: string
  model?: string
  baseUrl?: string
  apiKey?: string
  message?: string
}

/** 内置工具定义（GET /api/config/tools） */
export interface ToolInfo {
  name: string
  description: string
  category: string
}

/** 全局技能（GET /api/config/skills） */
export interface SkillInfo {
  name: string
  /** 磁盘目录名（reveal/delete 按此定位；与 name 即 SKILL.md frontmatter 显示名可能不同） */
  dir?: string
  description: string
  source: string
  enabled: boolean
  scripts: string[]
  references: string[]
}

/** 技能脚本条目（GET /api/config/skills/{dir}/detail） */
export interface SkillScriptInfo {
  /** 运行期标识 script_{skill}_{base} */
  name: string
  description: string
  /** 脚本文件名（script/ 目录下） */
  file: string
  /** 源码文本（读取失败为空串） */
  content: string
}

/** 技能附属文档条目（名 + markdown 正文） */
export interface SkillReferenceInfo {
  name: string
  content: string
}

/** 技能详情（GET /api/config/skills/{dir}/detail） */
export interface SkillDetail {
  name: string
  dir: string
  description: string
  /** SKILL.md frontmatter 键值（name/description/version/license 等） */
  meta: Record<string, string>
  /** SKILL.md 正文（frontmatter 已剥离），前端渲染 markdown */
  content: string
  scripts: SkillScriptInfo[]
  references: SkillReferenceInfo[]
  /** 技能目录全量清单：文件相对路径 + 目录（'dir/' 形式，含空目录），文件结构视图数据源 */
  files?: string[]
  dirs?: string[]
}

/** 技能市场条目（GET /api/config/skills/market/search） */
export interface MarketSkillInfo {
  /** owner/repo/skillId 三段式标识 */
  id: string
  name: string
  skillId: string
  /** 来源 GitHub 仓库或外部站点 */
  source: string
  installs: number
  /** source 是否为可直接安装的 GitHub 仓库 */
  installable: boolean
  installed: boolean
}
