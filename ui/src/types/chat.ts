/** 后端 AgentStep.StepType 枚举序列化名 */
export type StepType = 'THOUGHT' | 'ACTION' | 'OBSERVATION' | 'ANSWER' | 'ERROR' | 'COMPRESS' | 'STOPPED' | 'REASONING' | 'APPROVAL'

/** Agent 执行步骤（SSE step 事件与历史消息 steps 共用同一结构） */
export interface AgentStep {
  content: string
  stepType: StepType
  /** 仅 ACTION 类型有值 */
  toolName?: string
  /** ACTION/OBSERVATION 的工具调用标识，用于多工具结果配对 */
  toolCallId?: string
  /** 仅 ACTION 类型有值 */
  toolArgs?: Record<string, unknown>
  timestamp: number
}

/** SSE JSON 负载（后端 AgentResponse 的 fastjson 序列化） */
/** 交互挂起请求（审批卡数据源：工具越界/bash/ask_user 反问时循环暂停等待应答） */
export interface InteractionRequest {
  id: string
  /** file=文件写入 | bash=命令执行 | ask=模型反问 */
  kind: 'file' | 'bash' | 'ask' | string
  tool: string
  /** 文件绝对路径或 bash 命令文本 */
  path: string
  op: 'write' | 'read' | string
  command: string
  /** kind=ask 反问卡：问题与候选选项 */
  question?: string
  options?: string[]
}

export interface StreamEvent {
  /** answer=全量快照（收尾/撤回）；answer_delta=增量追加（主通道）；step=步骤；stopped=用户停止收尾；reasoning_delta=深度思考增量；interaction_request=交互挂起（审批卡/反问卡） */
  responseType: 'step' | 'answer' | 'answer_delta' | 'stopped' | 'reasoning_delta' | 'interaction_request'
  /** responseType=answer 时的最终答案 */
  answer?: string
  /** responseType=step 时为单元素数组 */
  steps?: AgentStep[]
  reasoningContent?: string
  totalSteps?: number
  errorMessage?: string
  usage?: Record<string, number>
  /** responseType=answer 收尾快照时的回合级工作区 diff */
  fsChanges?: FsChange[]
  /** responseType=interaction_request 时的交互请求（审批卡/反问卡） */
  interaction?: InteractionRequest
  /** assistant 消息持久化 id，用于把流式占位消息关联到撤回快照 */
  messageId?: string
}

/** 会话上下文视图数据（输入框信号条，GET /api/chat/context） */
export interface ContextInfo {
  /** 历史消息估算占用（字符数×2，对齐后端 ContextManager 口径），供信号条点亮比例 */
  usedTokens: number
  /** 对话轮数（assistant 消息数） */
  turnCount: number
  /** 全会话真实 token 消耗（assistant 消息 totalTokens 累加） */
  sessionTotalTokens: number
  /** 当前模型上下文窗口上限（模型配置可选字段，未配置不返回 → 前端按默认值估算） */
  contextWindow?: number
  /** 历史压缩触发线（预算百分比 50~95；后端缺省 80）。占用条刻度位置与琥珀阈值的数据源 */
  triggerPct?: number
  /** 全会话累计压缩批次数（0/缺省 = 从未压缩） */
  compressedBatches?: number
  /** 历史压缩合计：被摘要历史的原始 token 量 */
  compressedFrom?: number
  /** 历史压缩合计：摘要产物 token 量 */
  compressedTo?: number
  /** 上下文构成占比（压缩详情弹层）：系统提示词/工具/skills/消息 四类估算 */
  breakdown?: { key: 'system' | 'tools' | 'skills' | 'messages' | string; tokens: number; pct: number }[]
}

/** 压缩摘要记录（GET /api/chat/sessions/{id}/summaries，时间倒序返回） */
export interface SummaryInfo {
  createdAt: number
  /** 该摘要覆盖的消息条数 */
  coverage: number
  /** 被压缩历史的原始 token 量 */
  originalTokens: number
  /** 摘要产物 token 量 */
  summaryTokens: number
  summary: string
}

/** 需要我事件（GET /api/chat/needs-me，全会话聚合，时间倒序） */
export interface NeedItem {
  id: string
  sessionId: string
  /** ask = 反问；file/bash = 审批 */
  kind: string
  tool: string
  /** 反问正文 / 操作摘要 */
  detail: string
  answer: string
  /** pending = 待处理；completed = 已完成 */
  status: string
  createdAt: number
  resolvedAt: number
}

/** 会话信息（后端 SessionInfo） */
export interface ChatSession {
  id: string
  title: string
  createdAt: number
  /** 绑定工作区绝对路径；null/缺省 = 派生沙箱（~/.nanuk/workspaces/{sid}，可配置位置） */
  workspace?: string | null
  /** 工作区锁定：已绑定且已有对话，后端拒绝换绑/解绑（后端计算回传） */
  locked?: boolean
  /** 已归档：数据保留，列表默认隐藏，设置 → 归档可恢复 */
  archived?: boolean
  /** 归档时刻（毫秒时间戳；未归档缺省） */
  archivedAt?: number
}

/** 归档总览里的项目条目（GET /api/chat/archived） */
export interface ArchivedWorkspace {
  path: string
  name: string
  exists: boolean
  lastOpened?: string
  archivedAt?: string
  /** 绑定到该项目的会话数（随项目整体隐藏，恢复项目即回） */
  sessionCount: number
}

/** GET /api/chat/archived 响应（设置 → 归档页） */
export interface ArchivedOverview {
  workspaces: ArchivedWorkspace[]
  sessions: ChatSession[]
}

/** 历史消息内附件引用（core 层 Attachment record 序列化；历史 API 返回小写，实时态为大写，渲染处一律 toLowerCase 兼容） */
export interface HistoryAttachment {
  name: string
  type: 'IMAGE' | 'DOCUMENT' | 'image' | 'document'
  /** 图片直传视觉模型时的 dataUrl，历史回显优先用它，缺省走 /api/attachments/{sid}/file/{name} */
  dataUrl?: string | null
  /** 文档解析正文（前端不展示） */
  parsedContent?: string | null
}

/** 历史消息（GET /api/chat/sessions/{id}/messages） */
export interface HistoryMessage {
  /** 服务端消息 id（定时任务执行记录按此匹配渲染标注；缺省时前端生成稳定占位 id） */
  id?: string
  createdAt?: number
  role: string
  content: string
  attachments?: HistoryAttachment[]
  steps?: AgentStep[]
  fsChanges?: FsChange[]
}

/** 前端统一消息模型：历史消息与流式期间的活跃消息合并为单轨（消除旧 DOM/Map 双轨） */
export interface FsChange {
  path: string
  op: 'write' | 'edit' | 'delete'
}

export interface ChatMessage {
  id: string
  role: 'user' | 'assistant'
  content: string
  attachments?: HistoryAttachment[]
  /** assistant 消息的执行步骤（ToolChip 列表数据源） */
  steps?: AgentStep[]
  /** 回合级工作区快照 diff（bash 等脚本产出的文件没有工具步骤，服务端补齐） */
  fsChanges?: FsChange[]
  /** 流失败产生的错误气泡（显示重试入口） */
  error?: boolean
  /** 流式占位消息对应的后端 assistant id，历史消息直接使用 id */
  undoMessageId?: string
}

/** 每日 token 用量（GET /api/chat/stats/tokens） */
export interface TokenStat {
  date: string
  tokens: number
}

/** 待发送队列附件（上传回执元数据；刷新恢复后预览走会话回显接口，不存 objectUrl） */
export interface QueuedAttachment {
  id: string
  name: string
  type: string
  size: number
}

/** 待发送队列条目（per-session FIFO，持久化于 localStorage qualia:queue:{sid}） */
export interface QueuedMessage {
  id: string
  text: string
  attachments?: QueuedAttachment[]
}

/** 定时任务执行记录（GET /api/schedules 任务内嵌，最近 20 条） */
export interface ScheduleRun {
  runAt: number
  status: 'ok' | 'error' | 'running'
  durationMs: number
  /** AI 回复首行摘要（后端截断，仅展示） */
  summary?: string | null
  /** 本轮新建的运行会话 id（查看轮次跳转目标） */
  sessionId?: string | null
  /** 本轮触发的 user 消息 id（会话流虚线气泡标注按此精确匹配） */
  userMsgId?: string | null
  /** 本轮 AI 回复消息 id（尾部执行摘要行按此精确匹配） */
  assistantMsgId?: string | null
  error?: string | null
}

/** 定时任务定义（标题 + 一条固定提示词 + cron 周期；运行会话由调度器每轮新建） */
export interface ScheduleDef {
  id: string
  /** 任务标题（卡面主信息；旧数据由后端按提示词首行补齐） */
  title: string
  prompt: string
  /** 标准 6 段 cron（秒 分 时 日 月 周，Spring CronExpression 方言） */
  cron: string
  /** 周期展示文本（如「每天 09:30」） */
  cronText: string
  enabled: boolean
  createdAt: number
  lastRunAt?: number | null
  lastStatus?: ScheduleRun['status'] | null
  nextRunAt?: number | null
  runs: ScheduleRun[]
}
