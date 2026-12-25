<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { emptyStreamState, useChatStore } from '@/stores/chat'
import type { StreamState } from '@/stores/chat'
import { useSessionStore } from '@/stores/session'
import { useWorkspaceStore } from '@/stores/workspace'
import { useSettingsStore } from '@/stores/settings'
import { usePluginsStore } from '@/stores/plugins'
import { uiModules } from '@/modules'
import { useConfigStore } from '@/stores/config'
import { useChatStream, tryConsumeQueue } from '@/composables/useChatStream'
import { truncateMessages } from '@/api/chat'
import { useThrottledRef } from '@/composables/useThrottledRef'
import { useLightbox } from '@/composables/useLightbox'
import { openChangedFilePreview } from '@/utils/autoPreview'
import { extractThought, stepFilePath, baseName } from '@/utils/steps'
import { mergeChangedFiles } from '@/utils/autoPreview'
import { argStr, domainOf, shortScriptName, type ToolArgs } from '@/utils/chip'
import { splitSkillMessage } from '@/utils/skillSlash'
import { renderMarkdown } from '@/utils/markdown'
import hljs from 'highlight.js/lib/common'
import { fmtTokens, nowTimeStr } from '@/utils/format'
import { historyImageUrl, uploadAttachment } from '@/api/attachment'
import { getContextInfo, interact } from '@/api/chat'
import { useUiStore } from '@/stores/ui'
import WelcomeHero from '@/components/WelcomeHero.vue'
import ChipDetail from '@/components/ChipDetail.vue'
import QueuedPanel from '@/components/QueuedPanel.vue'
import type { AgentStep, ChatMessage, ContextInfo, HistoryAttachment, InteractionRequest, PendingAttachment } from '@/types'

/**
 * 终端形态聊天区（ChatArea 的 REPL/CLI 隐喻变体，对齐 terminal-chat-theme-mockup）：
 * 消息 → ❯ 日志行、思考 → :: 暗色行、工具 → $ 命令行 + [ok]/[err]、回答 → 终端排版、输入区 → REPL prompt。
 * 与气泡版共用 chat/session/workspace store 与 useChatStream，仅渲染层不同（用户要求双组件不共存样式）。
 * 样式使用非 scoped 块 + .term-chat 前缀隔离（对齐 ToolChip 先例；v-html 内容与明暗变量覆盖需要全局作用域）。
 */

const EMPTY_STREAM: StreamState = emptyStreamState()
const MAX_ATTACHMENTS = 4
const MAX_IMAGE_BYTES = 5 * 1024 * 1024
const MAX_DOC_BYTES = 20 * 1024 * 1024

const { t } = useI18n()
const chat = useChatStore()
const sessionStore = useSessionStore()
const ws = useWorkspaceStore()
// 整栏覆盖视图打开时隐藏工作区展开悬浮舱（与 ChatArea 同口径，plugin-spec 坑位互斥）
const settingsStore = useSettingsStore()
const pluginsStore = usePluginsStore()
const floatDockVisible = computed(
  () =>
    ws.panelCollapsed &&
    !settingsStore.open &&
    pluginsStore.externalOpenId === '' &&
    !uiModules.some((m) => m.isOpen() && pluginsStore.isEnabled(m.id)),
)
const config = useConfigStore()
const { send, stop } = useChatStream()
const { open: openLightbox } = useLightbox()

const sid = computed(() => sessionStore.currentSessionId)
const messages = computed(() => (sid.value ? chat.messagesOf(sid.value) : []))
const stream = computed<StreamState>(() => (sid.value ? chat.streamOf(sid.value) : EMPTY_STREAM))
const sessionTitle = computed(() => sessionStore.currentSession?.title ?? '')
const welcome = computed(() => messages.value.length === 0)
const typingVisible = computed(() => stream.value.status === 'connecting')

/** 用户行拆分：技能指定改写头标签化（支持多技能，保留“请使用技能”前缀与指令文案），普通消息原样 */
function userParts(content: string): { prefix: string; chips: string[]; text: string } {
  const s = splitSkillMessage(content)
  return s ? { prefix: s.prefix, chips: s.names, text: s.rest } : { prefix: '', chips: [], text: content }
}

// ===== 终端行模型：steps 线性展开为思考行 / 命令行（OBSERVATION/ERROR 归属前一 ACTION） =====
interface ThoughtRow {
  kind: 'thought'
  key: string
  text: string
}
interface CmdRow {
  kind: 'cmd'
  key: string
  step: AgentStep
  /** null = 执行中（尚无 OBSERVATION/ERROR） */
  result: { ok: boolean; content: string } | null
}
type TermRow = ThoughtRow | CmdRow

const rowsOf = (msg: ChatMessage): TermRow[] => {
  const out: TermRow[] = []
  let pending: CmdRow | null = null
  const steps = msg.steps ?? []
  const hasUserThought = steps.some((step) => step.stepType === 'THOUGHT' || step.stepType === 'APPROVAL')
  steps.forEach((step, i) => {
    if (step.stepType === 'REASONING' && hasUserThought) return
    if (step.stepType === 'THOUGHT' || step.stepType === 'REASONING' || step.stepType === 'APPROVAL') {
      const text = extractThought(step)
      if (text) {
        pending = null
        out.push({ kind: 'thought', key: `t${i}`, text })
      }
    } else if (step.stepType === 'ACTION') {
      pending = { kind: 'cmd', key: `s${i}`, step, result: null }
      out.push(pending)
    } else if (pending && (step.stepType === 'OBSERVATION' || step.stepType === 'ERROR')) {
      pending.result = { ok: step.stepType === 'OBSERVATION', content: step.content || '' }
      pending = null
    }
  })
  return out
}

/** ACTION → $ 命令行文本（bash 展示完整命令，其余「工具名 核心参数」） */
const cmdOf = (step: AgentStep): string => {
  const args = (step.toolArgs ?? {}) as ToolArgs
  const name = step.toolName ?? 'tool'
  if (name === 'bash') return String(args.command ?? '')
  if (name === 'read' || name === 'write' || name === 'edit' || name === 'delete') {
    return `${name} ${stepFilePath(step)}`
  }
  if (name === 'grep') return `grep "${argStr(args, 'pattern', 'regex')}"`
  if (name === 'glob') return `glob "${argStr(args, 'pattern')}"`
  if (name === 'web_fetch') return `fetch ${domainOf(args.url)}`
  if (name === 'skill-loader') return `skill load ${argStr(args, 'skill_name')}`
  if (name === 'skill-script-runner') return `script ${shortScriptName(args.script_name, args.skill_name)}`
  if (name === 'skill-reference-reader') return `doc ${argStr(args, 'file_name')}`
  const arg = argStr(args, 'path', 'file_path', 'query', 'pattern', 'command', 'url')
  return arg ? `${name} ${arg}` : name
}

const isLive = (msg: ChatMessage): boolean =>
  !!sid.value && chat.isProcessing(sid.value) && stream.value.msgId === msg.id

// ===== markdown 渲染缓存（v-memo 不可用于 v-for 内，改为按 msg.id 缓存：流式时仅变化的末条重渲） =====
const mdCache = new Map<string, { content: string; html: string }>()

const mdOf = (m: ChatMessage): string => {
  const hit = mdCache.get(m.id)
  if (hit && hit.content === m.content) return hit.html
  const html = renderMarkdown(m.content)
  if (mdCache.size > 500) mdCache.clear() // 跨会话累积防护
  mdCache.set(m.id, { content: m.content, html })
  return html
}

async function answerPermAllowFull(it: InteractionRequest) {
  if (!sid.value) return
  useConfigStore().setPerm('full')
  try { await interact(sid.value, it.id, 'allow_full') } catch (e) { useUiStore().error(e instanceof Error ? e.message : String(e)); return }
  chat.streamOf(sid.value ?? '').interaction = null
}

const stateOf = (row: CmdRow, live: boolean): 'ok' | 'err' | 'run' => {
  if (row.result) return row.result.ok ? 'ok' : 'err'
  return live ? 'run' : 'ok'
}

/** 审批卡应答：POST 后清空挂起状态（后端恢复循环，APPROVAL 步骤随之落位） */
async function answerPerm(it: InteractionRequest, action: string) {
  if (!sid.value) return
  try {
    await interact(sid.value, it.id, action)
  } catch (e) {
    useUiStore().error(e instanceof Error ? e.message : String(e))
  }
  chat.streamOf(sid.value ?? '').interaction = null
}

/** 反问卡自由输入 */
const askFree = ref('')
function submitAskFree(it: InteractionRequest) {
  const v = askFree.value.trim()
  if (!v) return
  askFree.value = ''
  answerPerm(it, v)
}

// ===== 思考折叠：完成态默认折叠，live 强制展开；手动开合记录于 openSet =====
const openSet = ref(new Set<string>())
const thinkOpen = (msg: ChatMessage): boolean => openSet.value.has(msg.id) || isLive(msg)
function toggleThink(id: string) {
  const next = new Set(openSet.value)
  if (next.has(id)) next.delete(id)
  else next.add(id)
  openSet.value = next
}

// ===== 命令行详情展开（复用 ChipDetail，对齐气泡版每行独立 toggle） =====
const openCmds = ref(new Set<string>())
function toggleCmd(key: string) {
  const next = new Set(openCmds.value)
  if (next.has(key)) next.delete(key)
  else next.add(key)
  openCmds.value = next
}

// ===== 滚动跟随（同 ChatArea：距底 >80px 暂停，内容签名 16ms 节流） =====
const messagesEl = ref<HTMLElement | null>(null)
const stick = ref(true)

const onScroll = () => {
  const el = messagesEl.value
  if (!el) return
  stick.value = el.scrollHeight - el.scrollTop - el.clientHeight < 80
}

const scrollToBottom = () => {
  const el = messagesEl.value
  if (el) el.scrollTop = el.scrollHeight
}

const contentSig = useThrottledRef(
  computed(() => {
    const last = messages.value[messages.value.length - 1]
    return `${messages.value.length}|${stream.value.steps.length}|${last?.content.length ?? 0}`
  }),
)

// ===== 代码高亮：渲染后对未标记的 pre code 执行 hljs，并包装为命令前缀式代码块
// （CL3「$ lang」对齐 term-code-lang-mockup：头部语言标识 + 复制按钮，pre 内部滚动、头部常驻；
// 不带气泡版 code-wrap 包装保持终端盒式；类名用 t-code 前缀避免与全局 .code-head 冲突） =====
const highlightCode = () => {
  const root = messagesEl.value
  if (!root) return
  root.querySelectorAll<HTMLElement>('pre code:not([data-hl])').forEach((code) => {
    code.dataset.hl = '1'
    try {
      hljs.highlightElement(code)
    } catch {
      /* 高亮失败保持原样 */
    }
    /* 包装外壳 + 头部：语言名经 textContent 注入（fenced code info 串任意字符都安全） */
    const pre = code.parentElement
    if (pre?.tagName === 'PRE' && !pre.parentElement?.classList.contains('t-code')) {
      const lang = (code.className.match(/language-([\w#+-]+)/) || [])[1] || 'code'
      const box = document.createElement('div')
      box.className = 't-code'
      const head = document.createElement('div')
      head.className = 't-code-head'
      const cmd = document.createElement('span')
      cmd.className = 'cmd'
      const p = document.createElement('span')
      p.className = 'p'
      p.textContent = '$'
      cmd.append(p, lang)
      const btn = document.createElement('button')
      btn.type = 'button'
      btn.className = 't-code-copy'
      btn.title = t('md.copyCode')
      // innerHTML 宿主是原生 DOM，挂不了 Vue 组件——这里保持 FA 字形（GIcon 仅限模板内使用）
      btn.innerHTML = '<i class="far fa-copy" aria-hidden="true"></i>'
      btn.addEventListener('click', () => {
        void navigator.clipboard.writeText(code.textContent ?? '').then(() => {
          btn.classList.add('copied')
          btn.innerHTML = '<i class="fas fa-check" aria-hidden="true"></i>'
          window.setTimeout(() => {
            btn.classList.remove('copied')
            btn.innerHTML = '<i class="far fa-copy" aria-hidden="true"></i>'
          }, 1500)
        })
      })
      head.append(cmd, btn)
      pre.before(box)
      box.append(head, pre)
    }
  })
}

watch([messages, contentSig], () => {
  void nextTick(() => {
    // 流式期间跳过高亮包装：裸 pre 骨架与 .t-code 对齐（见样式），防每帧重建抖动；流结束后由 processing watch 补一次
    if (!processing.value) highlightCode()
    if (stick.value) scrollToBottom()
  })
})

// 上下文占用（对齐气泡版 InputArea.refreshCtx）：ctx 需先于下方 immediate watch 声明，否则 TDZ
const ctx = ref<ContextInfo | null>(null)
watch(
  sid,
  (s) => {
    stick.value = true
    ctx.value = null // 切会话先清空占用读数，防上一会话残留
    if (s) void chat.ensureHistory(s)
    refreshCtx()
    void nextTick(() => {
      highlightCode()
      scrollToBottom()
    })
  },
  { immediate: true },
)
// 压缩预算/触发线改动（设置页保存）→ 占用指示窗口与刻度位置即时刷新
watch(
  () => [config.config?.compactTriggerPct, config.config?.maxContextTokens],
  () => refreshCtx(),
)

// ===== braille spinner（connecting / 运行中命令行共用） =====
const SPIN_FRAMES = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏']
const spin = ref(SPIN_FRAMES[0] ?? '⠋')
let spinIdx = 0
let spinTimer = 0

// ===== REPL 输入区（能力对齐 InputArea：发送/附件/粘贴截图/停止；模型为只读 --model 展示） =====
const input = ref('')
const textareaEl = ref<HTMLTextAreaElement | null>(null)
const fileEl = ref<HTMLInputElement | null>(null)
const pending = ref<PendingAttachment[]>([])
const processing = computed(() => (sid.value ? chat.isProcessing(sid.value) : false))

// 流结束补一次高亮包装（流式期间跳过，见上方 messages watch）；流收尾同步刷新上下文占用（对齐气泡版边沿刷新）
watch(processing, (now, prev) => {
  if (!now) {
    if (prev) refreshCtx()
    void nextTick(() => {
      highlightCode()
      if (stick.value) scrollToBottom()
    })
  }
})
const modelLabel = computed(() => config.selectedModel || config.defaultModel || '')

// ===== 编辑重发预填：watch ui.inputDraft（响应式投放，按 sid 认领取走即清） =====
watch(() => useUiStore().inputDraft, () => {
  const ui = useUiStore()
  const draft = ui.takeDraft(sid.value ?? '')
  if (draft != null) {
    input.value = draft
    void nextTick(() => {
      autoResize()
      textareaEl.value?.focus()
    })
  }
}, { immediate: true })

// 切会话/清空输入 = 放弃编辑（历史不动）
watch(sid, () => useUiStore().clearEdit())
watch(input, (v) => {
  if (!v.trim()) useUiStore().clearEdit(sid.value ?? '')
})

// ===== 上下文占用（对齐气泡版 InputArea.refreshCtx：切会话拉取，流收尾边沿刷新；终端风以文本指示呈现） =====
async function refreshCtx() {
  const cur = sid.value
  if (!cur) {
    ctx.value = null
    return
  }
  try {
    const info = await getContextInfo(cur)
    // 竞态守卫：慢响应返回时会话已切走则丢弃，防上一会话读数覆盖当前会话
    if (sid.value === cur) ctx.value = info
  } catch {
    /* 静默：指示取数失败不提示 */
  }
}
/** 未配置窗口时的估算基准（与 ContextMeter.DEFAULT_WINDOW 同口径） */
const DEFAULT_CTX_WINDOW = 128000
const ctxWin = computed(() => ctx.value?.contextWindow ?? DEFAULT_CTX_WINDOW)
const ctxPct = computed(() => {
  if (!ctx.value) return 0
  return Math.min(100, Math.round((ctx.value.usedTokens / ctxWin.value) * 100))
})
/** 触发线（预算百分比，后端生效值）：刻度位置 + 琥珀阈值共用 */
const ctxTriggerPct = computed(() => ctx.value?.triggerPct ?? 80)
const ctxTitle = computed(() => {
  if (!ctx.value) return ''
  let title = `${t('input.ctxTurns', { n: ctx.value.turnCount })} · ${t('input.ctxTotal', { n: fmtTokens(ctx.value.sessionTotalTokens) })}`
  // 构成占比与气泡版面积格同口径（title 纯文本形态：每类 名称 百分比）
  const bd = [...(ctx.value.breakdown ?? [])].sort((a, b) => b.tokens - a.tokens)
  if (bd.length) title += `\n${bd.map((r) => `${t('input.bd_' + r.key)} ${r.pct}%`).join(' · ')}`
  // 压缩统计与气泡版提示窗同口径（同ctxTitle浮层信息）
  const from = ctx.value.compressedFrom ?? 0
  const to = ctx.value.compressedTo ?? 0
  if ((ctx.value.compressedBatches ?? 0) > 0 && from > 0) {
    const saved = Math.round((1 - to / from) * 100)
    if (saved > 0) title += `\n${t('input.ctxCompressed', { n: ctx.value.compressedBatches, from: fmtTokens(from), to: fmtTokens(to), pct: saved })}`
  }
  // 条上刻度的语义说明（触发线 = 后端生效触发线，缺省 80）
  title += `\n${t('input.ctxTrigger', { n: ctxTriggerPct.value })}`
  return title
})

// ===== 压缩进度：COMPRESS 帧驱动（不进消息流）；底栏「生成中」换压缩批次文案，占用随批次下降即时刷新 =====
const compressBatch = computed(() =>
  sid.value && processing.value ? chat.streamOf(sid.value).compressBatch : null,
)
watch(compressBatch, () => refreshCtx())
const footStatus = computed(() =>
  compressBatch.value
    ? compressBatch.value > 1
      ? t('input.compressBatch', { n: compressBatch.value })
      : t('input.compressing')
    : t('terminal.generating'),
)

// ===== 消息尾部变更清单（终端风 git-status：A/M/D 色标；派生口径对齐气泡版 ChangedFiles） =====
interface ChangedFile {
  path: string
  op: 'write' | 'edit' | 'delete'
}
const OP_MARK: Record<ChangedFile['op'], string> = { write: 'A', edit: 'M', delete: 'D' }

/** 文件终态 op：末步 delete > 含 edit > write */
function changedOpOf(steps: AgentStep[]): ChangedFile['op'] {
  if (steps[steps.length - 1]?.toolName === 'delete') return 'delete'
  return steps.some((s) => s.toolName === 'edit') ? 'edit' : 'write'
}

const changedFilesOf = (msg: ChatMessage): ChangedFile[] =>
  mergeChangedFiles(msg.steps, msg.fsChanges)

/** 预览路由同 ChangedFiles（diff 产出差异文件）：一律右侧面板浏览器，不占聊天区 */
async function openChanged(f: ChangedFile, msg: ChatMessage) {
  await openChangedFilePreview(f.path, msg.steps ?? [], sessionStore.currentSessionId)
}

// ===== 工作区绑定菜单（对齐气泡版 InputArea：最近列表快速换绑，浏览更多开全局选择弹窗；终端风复用 --model 菜单体系） =====
const wsMenuOpen = ref(false)
const wsHoldEl = ref<HTMLElement | null>(null)
const bound = computed(() => (sid.value ? ws.current : null))
/** 锁定：已产生对话（后端 locked 标记）——菜单不可弹，仅 title 提示 */
const wsLocked = computed(() => !!sessionStore.currentSession?.locked)
const wsBinding = ref(false)

function toggleWsMenu() {
  if (processing.value || wsLocked.value) return
  wsMenuOpen.value = !wsMenuOpen.value
  if (wsMenuOpen.value) void ws.refresh().catch(() => {})
}

/** 最近打开列表：当前项置顶（勾选），不在历史中时补合成条目，上限 5（对齐气泡版） */
const recentQuick = computed(() => {
  const curPath = ws.current?.path ?? ''
  const cur = curPath.toLowerCase()
  const items = ws.recent.filter((it) => it.exists !== false)
  const head =
    curPath && !items.some((it) => it.path.toLowerCase() === cur)
      ? [{ path: curPath, name: ws.current!.name, lastOpened: new Date().toISOString() }]
      : []
  const ordered = [
    ...items.filter((it) => it.path.toLowerCase() === cur),
    ...items.filter((it) => it.path.toLowerCase() !== cur),
  ]
  return [...head, ...ordered].slice(0, 5)
})

const isCurrent = (path: string): boolean =>
  path.toLowerCase() === (ws.current?.path ?? '').toLowerCase()

/** 快速换绑最近项目：无会话先静默创建；错误 alert 透传 */
async function pickRecent(path: string) {
  if (wsBinding.value) return
  wsBinding.value = true
  try {
    if (!sid.value) await sessionStore.createSession()
    await sessionStore.bindSession(sessionStore.currentSessionId!, path)
    wsMenuOpen.value = false
  } catch (e) {
    useUiStore().error(e instanceof Error ? e.message : String(e))
  } finally {
    wsBinding.value = false
  }
}

function openWsPicker() {
  wsMenuOpen.value = false
  ws.openPicker()
}

/** 解除绑定：删 binding.json 回未设置态；错误 toast 透传 */
async function unbind() {
  if (!sid.value || wsBinding.value) return
  wsBinding.value = true
  try {
    await sessionStore.bindSession(sid.value, null)
    wsMenuOpen.value = false
  } catch (e) {
    useUiStore().error(e instanceof Error ? e.message : String(e))
  } finally {
    wsBinding.value = false
  }
}

// ===== V3 模型 pill：点击弹出菜单切换（config.selectModel 仅前端选中，随请求携带，不落后端配置） =====
const modelOpen = ref(false)
const modelWrapEl = ref<HTMLElement | null>(null)
function pickModel(name: string) {
  config.selectModel(name)
  modelOpen.value = false
}

const placeholder = computed(() =>
  processing.value ? t('terminal.queuePlaceholder') : t('terminal.placeholder'),
)
const timeStr = nowTimeStr()

const autoResize = () => {
  const el = textareaEl.value
  if (!el) return
  el.style.height = '22px'
  if (el.value) el.style.height = `${Math.max(22, Math.min(el.scrollHeight, 160))}px`
}

const onKeydown = (e: KeyboardEvent) => {
  if (e.key === 'Enter' && !e.shiftKey && !e.isComposing && e.keyCode !== 229) {
    e.preventDefault()
    void doSend()
  }
}

async function doSend() {
  const text = input.value.trim()
  const attachments = pending.value.slice()
  if (!text && attachments.length === 0) return
  // 编辑重发结算：真正发送才截断旧历史（点「编辑」时只预填不动历史）；清空输入/切会话即放弃
  const ui = useUiStore()
  const pe = ui.pendingEdit
  if (pe && pe.sid === sid.value && text) {
    try {
      await truncateMessages(pe.sid, pe.userIndex)
      chat.truncateFrom(pe.sid, pe.msgId)
      ui.clearEdit()
    } catch (e) {
      ui.error(e instanceof Error ? e.message : String(e))
      return
    }
  } else if (pe && pe.sid === sid.value) {
    ui.clearEdit()
  }
  const queued = !!sid.value && (processing.value || chat.queueOf(sid.value).length > 0)
  if (queued && sid.value) {
    // 流进行中入队（回复完自动接发）；空闲但队列非空（恢复/编辑挂起）→ 入队后立即消费保 FIFO
    if (!chat.enqueue(sid.value, text, attachments)) {
      useUiStore().error(t('input.queueFull'))
      return
    }
    // 队列条目只留上传回执元数据，释放不再被引用的 blob 预览
    for (const a of attachments) if (a.objectUrl) URL.revokeObjectURL(a.objectUrl)
    tryConsumeQueue(sid.value)
  } else {
    void send(text, attachments).then(() => textareaEl.value?.focus())
  }
  input.value = ''
  pending.value = []
  autoResize()
}

/** esc 停止（终端语义键位；窗口级监听，仅处理中生效） */
const onWindowKey = (e: KeyboardEvent) => {
  if (e.key === 'Escape' && processing.value) stop()
}

// document 级关闭：模型/工作区菜单外部点击 / esc 关闭（对齐 flyout 委托模式）
function onDocClick(e: MouseEvent) {
  if (modelWrapEl.value?.contains(e.target as Node)) return
  if (wsHoldEl.value?.contains(e.target as Node)) return
  modelOpen.value = false
  wsMenuOpen.value = false
}
function onDocKeyMenu(e: KeyboardEvent) {
  if (e.key === 'Escape') {
    modelOpen.value = false
    wsMenuOpen.value = false
  }
}

onMounted(() => {
  window.addEventListener('keydown', onWindowKey)
  document.addEventListener('click', onDocClick)
  document.addEventListener('keydown', onDocKeyMenu)
  spinTimer = window.setInterval(() => {
    spinIdx = (spinIdx + 1) % SPIN_FRAMES.length
    spin.value = SPIN_FRAMES[spinIdx] ?? '⠋'
  }, 90)
})

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onWindowKey)
  document.removeEventListener('click', onDocClick)
  document.removeEventListener('keydown', onDocKeyMenu)
  window.clearInterval(spinTimer)
})

// ===== 附件（上传换回执逻辑对齐 InputArea，错误文案复用 input.* 段） =====
async function addFiles(files: FileList | File[]) {
  for (const file of Array.from(files)) {
    if (pending.value.length >= MAX_ATTACHMENTS) {
      useUiStore().error(t('input.maxAttachments'))
      break
    }
    const isImage = !!file.type && file.type.startsWith('image/')
    if (isImage && file.size > MAX_IMAGE_BYTES) {
      useUiStore().error(t('input.imageTooLarge', { name: file.name }))
      continue
    }
    if (!isImage && file.size > MAX_DOC_BYTES) {
      useUiStore().error(t('input.docTooLarge', { name: file.name }))
      continue
    }
    try {
      let target = sid.value
      if (!target) target = (await sessionStore.createSession()).id
      const receipt = await uploadAttachment(target, file)
      if (receipt.status !== 'ready' || !receipt.id) {
        useUiStore().error(
          t('input.parseFailed', {
            name: file.name,
            reason: receipt.error || t('input.unknownReason'),
          }),
        )
        continue
      }
      const att: PendingAttachment = {
        id: receipt.id,
        name: receipt.name,
        type: receipt.type ?? 'document',
        size: file.size,
      }
      if (att.type === 'image') att.objectUrl = URL.createObjectURL(file)
      pending.value.push(att)
    } catch (err) {
      useUiStore().error(t('input.uploadFailed', { name: file.name, reason: err instanceof Error ? err.message : String(err) }))
    }
  }
}

function removeAttachment(idx: number) {
  const att = pending.value[idx]
  if (att?.objectUrl) URL.revokeObjectURL(att.objectUrl)
  pending.value.splice(idx, 1)
}

const onPaste = (e: ClipboardEvent) => {
  const items = e.clipboardData?.items
  if (!items) return
  const files: File[] = []
  for (const item of Array.from(items)) {
    if (item.type && item.type.startsWith('image/')) {
      const file = item.getAsFile()
      if (file) files.push(file)
    }
  }
  if (files.length) {
    e.preventDefault()
    void addFiles(files)
  }
}

const onFileChange = () => {
  if (fileEl.value?.files?.length) void addFiles(fileEl.value.files)
  if (fileEl.value) fileEl.value.value = ''
}

// ===== 附件图片 src（实时 blob 优先，历史走会话回显接口） =====
const imageSrc = (att: HistoryAttachment): string => att.dataUrl || historyImageUrl(sid.value ?? '', att.name)
</script>

<template>
  <section class="term-chat">
    <!-- 右上角悬浮操作舱：工作区面板开关（仅面板收起且无整栏覆盖视图时展示；视图切换已移至设置悬浮菜单） -->
    <div v-if="floatDockVisible" class="chat-float-actions">
      <button class="chat-float-btn" :title="t('chat.workspacePanel')" @click="ws.togglePanel()">
        <i class="fas fa-layer-group"></i>
      </button>
    </div>

    <!-- ===== 会话流 ===== -->
    <div ref="messagesEl" class="term-scroll" @scroll="onScroll">
      <!-- 欢迎态：banner + 可点建议（输入区常驻底部，对齐 mockup） -->
      <WelcomeHero v-if="welcome" />

      <template v-else>
        <div class="t-meta"># {{ sessionTitle }}</div>

        <template v-for="m in messages" :key="m.id">
          <!-- 用户消息 → ❯ 日志行（技能指定渲染为高亮标签 + 正文） -->
          <div v-if="m.role === 'user'" class="t-user">
            <div class="row">
              <span class="pfx">❯</span>
              <span v-if="userParts(m.content).chips.length" class="txt">{{ userParts(m.content).prefix }}<span v-for="n in userParts(m.content).chips" :key="n" class="t-skill"><GIcon name="bolt" />{{ n }}</span>{{ userParts(m.content).text }}</span>
              <span v-else class="txt">{{ userParts(m.content).text }}</span>
              <span class="tm">{{ timeStr }}</span>
            </div>
            <div v-if="m.attachments?.length" class="t-attach">
              +{{ m.attachments.length }} {{ t('terminal.attachments') }}:
              <template v-for="(att, ai) in m.attachments" :key="att.name">
                <span v-if="ai > 0"> · </span>
                <a
                  v-if="att.type?.toLowerCase() === 'image'"
                  class="lk"
                  :title="att.name"
                  @click="openLightbox(imageSrc(att))"
                >{{ att.name }}</a>
                <span v-else>{{ att.name }}</span>
              </template>
            </div>
          </div>

          <!-- 助手消息（无步骤）→ 终端排版正文 -->
          <div v-else-if="!(m.steps?.length)" class="t-answer">
            <div class="md" v-html="mdOf(m)"></div>
          </div>

          <!-- 助手消息（有步骤）→ 过程折叠区（思考与命令按时序交错，收起一行头）+ 回答（Qoder 式） -->
          <div v-else class="t-block">
            <div v-if="rowsOf(m).length" class="t-think-toggle" :class="{ open: thinkOpen(m) }" @click="!isLive(m) && toggleThink(m.id)">
              <span v-if="isLive(m)" class="tri spin-live">{{ spin }}</span>
              <span v-else class="tri"></span>
              <span class="lbl">{{ isLive(m) ? t('chat.thinking') : t('chat.thoughtProcess') }}</span> ·
              {{ rowsOf(m).length }}
            </div>
            <div v-show="thinkOpen(m)" class="t-flow">
              <template v-for="row in rowsOf(m)" :key="row.key">
                <div v-if="row.kind === 'thought'" class="t-think">{{ row.text }}</div>
                <template v-else>
                  <div class="t-cmd" @click="toggleCmd(row.key)">
                    <span class="dollar">$</span>
                    <span class="args">{{ cmdOf(row.step) }}</span>
                    <span class="st" :class="stateOf(row, isLive(m))">
                      <template v-if="stateOf(row, isLive(m)) === 'run'">{{ spin }}</template>
                      <template v-else-if="stateOf(row, isLive(m)) === 'err'">[err]</template>
                      <template v-else>[ok]</template>
                    </span>
                  </div>
                  <div v-show="openCmds.has(row.key)" class="term-detail">
                    <ChipDetail :step="row.step" :result="row.result" />
                  </div>
                </template>
              </template>
              <!-- 深度思考流式增量（reasoning_delta）：REASONING 步骤落位后由步骤接管 -->
              <div v-if="isLive(m) && stream.reasoningLive" class="t-think">{{ stream.reasoningLive }}</div>
            </div>

            <!-- 反问卡（kind=ask）：问题 + 选项 + 自由输入 -->
            <div v-if="isLive(m) && stream.interaction && stream.interaction.kind === 'ask'" class="perm-card ask-card" style="margin-left: 22px">
              <div class="pc-head"><GIcon name="help-circle" />{{ t('input.askTitle') }}</div>
              <div class="pc-path">{{ stream.interaction.question }}</div>
              <div class="pc-btns">
                <button v-for="opt in stream.interaction.options" :key="opt" class="pc-btn once" @click="answerPerm(stream.interaction!, opt)">{{ opt }}</button>
              </div>
              <div class="ask-free">
                <input v-model="askFree" :placeholder="t('input.askFree')" @keydown.enter.prevent="submitAskFree(stream.interaction!)" />
                <button class="pc-btn once" :disabled="!askFree.trim()" @click="submitAskFree(stream.interaction!)">{{ t('input.askSend') }}</button>
              </div>
            </div>

            <!-- 审批卡：交互挂起（文件写入/bash），点选后 POST 应答恢复循环 -->
            <div v-else-if="isLive(m) && stream.interaction" class="perm-card" style="margin-left: 22px">
              <div class="pc-head"><i class="fas fa-triangle-exclamation"></i>{{ stream.interaction.kind === 'bash' ? t('input.permTitleBash') : t('input.permTitle') }}</div>
              <div class="pc-path">{{ stream.interaction.kind === 'bash' ? stream.interaction.command : stream.interaction.path }}</div>
              <div class="pc-meta">{{ stream.interaction.tool }} · {{ stream.interaction.op === 'write' ? t('changes.write') : stream.interaction.op === 'execute' ? t('tool.bash') : t('changes.read') }}</div>
              <div class="pc-btns">
                <button class="pc-btn once" @click="answerPerm(stream.interaction!, 'allow')">{{ t('input.permAllowOnce') }}</button>
                <button class="pc-btn session" @click="answerPermAllowFull(stream.interaction!)">{{ t('input.permAllowFull') }}</button>
                <button class="pc-btn deny" @click="answerPerm(stream.interaction!, 'deny')">{{ t('input.permDeny') }}</button>
              </div>
            </div>

            <div v-if="m.content" class="t-answer">
              <div class="md" v-html="mdOf(m)"></div>
              <span v-if="isLive(m)" class="cursor"></span>
            </div>

            <!-- 消息尾部变更清单（git-status 风：A/M/D 色标，非删除行点击预览） -->
            <div v-if="changedFilesOf(m).length" class="t-changed">
              <div class="t-changed-head">:: {{ t('terminal.filesChanged', { n: changedFilesOf(m).length }) }}</div>
              <div
                v-for="f in changedFilesOf(m)"
                :key="f.path"
                class="t-changed-row"
                :class="{ link: f.op !== 'delete' }"
                :title="f.op !== 'delete' ? f.path : ''"
                @click="f.op !== 'delete' && openChanged(f, m)"
              >
                <span class="op" :class="f.op">{{ OP_MARK[f.op] }}</span>
                <span class="pth">{{ f.path }}</span>
              </div>
            </div>
          </div>
        </template>

        <!-- connecting → spinner 行 -->
        <div v-show="typingVisible" class="t-typing">
          <span class="pfx">{{ spin }}</span>
          <span class="dim">{{ t('terminal.connecting') }}</span>
        </div>
      </template>
    </div>

    <!-- ===== V3 控制台面板输入区：待发队列 / 输入行 / 底栏 ===== -->
    <div class="term-console">
      <!-- 待发送队列：置于控制台顶部（v3 极简稿终端变体） -->
      <QueuedPanel variant="terminal" />
      <div class="tc-body">
        <div v-show="pending.length" class="tc-atts">
          <span v-for="(att, idx) in pending" :key="att.id" class="tc-att-chip">
            {{ att.name }}
            <button class="x" :title="t('input.remove')" @click="removeAttachment(idx)">×</button>
          </span>
        </div>
        <div class="tc-row">
          <span class="pfx">❯</span>
          <textarea
            ref="textareaEl"
            v-model="input"
            rows="1"
            :placeholder="placeholder"
            spellcheck="false"
            @input="autoResize"
            @keydown="onKeydown"
            @paste="onPaste"
          ></textarea>
        </div>
      </div>
      <div class="tc-foot">
        <template v-if="processing">
          <span class="tc-live">{{ spin }}</span>
          <span>{{ footStatus }}</span>
          <span class="tc-spring"></span>
          <button class="tc-btn stop" @click="stop()">
            <span class="key">esc</span>{{ t('terminal.stop') }}
          </button>
        </template>
        <template v-else>
          <button class="tc-att" :title="t('input.attachTitle')" @click="fileEl?.click()">
            + {{ t('terminal.attach') }}<template v-if="pending.length"> {{ pending.length }}</template>
          </button>
          <span class="tc-hint"><span class="key">⏎</span>{{ t('terminal.send') }}</span>
          <span class="tc-spring"></span>
          <!-- 上下文占用（原型 ctx 形态）：百分比 + 占用条 + 已用/窗口 token 数。
               条上刻度 = 压缩触发线（后端下发生效值）；超线整体转琥珀提醒；hover 详单见 ctxTitle -->
          <span
            v-if="ctx && ctx.turnCount > 0"
            class="tc-ctx"
            :class="{ hot: ctxPct >= ctxTriggerPct }"
            :title="ctxTitle"
          >
            <span class="pct">{{ ctxPct }}%</span>
            <span class="bar"><i :style="{ width: ctxPct + '%' }"></i><span class="tick" :style="{ left: ctxTriggerPct + '%' }"></span></span>
            <span class="tok">{{ fmtTokens(ctx.usedTokens) }} / {{ fmtTokens(ctxWin) }}</span>
          </span>
          <div ref="wsHoldEl" class="tc-model-wrap">
            <button
              class="tc-model"
              :class="{ locked: wsLocked }"
              :title="wsLocked ? t('input.lockedTip') : bound ? bound.path : t('input.bindTitle')"
              @click="toggleWsMenu"
            >
              --workspace {{ bound ? bound.name : 'none' }} <span v-if="!wsLocked" class="tc-tri">▾</span>
            </button>
            <div v-show="wsMenuOpen" class="tc-model-menu tc-ws-menu">
              <template v-if="recentQuick.length">
                <div class="tc-ws-label">{{ t('input.recentWorkspaces') }}</div>
                <button
                  v-for="it in recentQuick"
                  :key="it.path"
                  class="tc-model-item"
                  :class="{ on: isCurrent(it.path) }"
                  :title="it.path"
                  @click="!isCurrent(it.path) && pickRecent(it.path)"
                >{{ it.name }}</button>
              </template>
              <button class="tc-model-item" @click="openWsPicker">{{ t('input.browseMore') }}</button>
              <button v-if="bound" class="tc-model-item" :disabled="wsBinding" @click="unbind">
                {{ t('input.unbind') }}
              </button>
            </div>
          </div>
          <div ref="modelWrapEl" class="tc-model-wrap">
            <button class="tc-model" :title="t('terminal.modelSwitch')" @click="modelOpen = !modelOpen">
              --model {{ modelLabel || t('terminal.modelDefault') }} <span class="tc-tri">▾</span>
            </button>
            <div v-show="modelOpen" class="tc-model-menu">
              <button
                class="tc-model-item"
                :class="{ on: !config.selectedModel }"
                @click="pickModel('')"
              >{{ t('terminal.modelDefault') }}</button>
              <button
                v-for="m in config.models"
                :key="m.name"
                class="tc-model-item"
                :class="{ on: m.name === config.selectedModel }"
                @click="pickModel(m.name)"
              >{{ m.name }}</button>
            </div>
          </div>
          <button class="tc-btn" @click="doSend()">{{ t('terminal.send') }} ⏎</button>
        </template>
      </div>
      <input
        ref="fileEl"
        type="file"
        accept="image/png,image/jpeg,image/gif,image/webp,.pdf,.docx,.txt,.md,.markdown,.csv,.json,.xml,.yml,.yaml,.log,.properties,.sql,.html,.js,.ts,.java,.py,.go,.c,.cpp,.h,.sh,.bat"
        multiple
        hidden
        @change="onFileChange"
      />
    </div>
  </section>
</template>

<style>
/* ===== 终端聊天区（非 scoped：v-html 内容与明暗变量覆盖需全局作用域；.term-chat 前缀隔离） ===== */
/* 基础变量派生自现有 --terminal-*（暗色默认），亮色由 body.light-theme 覆盖（对齐 index.css 两套主题） */
.term-chat {
  /* 色板对齐主体夜家族（#080a10 画布）：线=art-fill 同源 #12151d，软底=侧栏同源 #0d0f15，代码底=codeblock 同源 #0b0e14 */
  --t-line: #12151d;
  --t-faint: #4f566b;
  --t-bg-soft: #0d0f15;
  --t-code-bg: #0b0e14;
  --t-red: #ff7b72;
  --t-amber: #e3b341;
  --t-blue: #79c0ff;
  --t-sel: rgba(126, 231, 135, 0.1);
  background: var(--terminal-bg);
  color: var(--terminal-text);
  font-family: 'JetBrains Mono', 'Cascadia Code', 'SF Mono', Consolas, 'Noto Sans SC Variable',
    'Noto Sans SC', 'Sarasa Mono SC', 'Noto Sans Mono CJK SC', 'Microsoft YaHei', monospace;
  font-size: 13px;
  line-height: 1.7;
  flex: 1;
  display: flex;
  flex-direction: column;
  min-width: 0;
  position: relative;
  transition: background 0.25s, color 0.25s;
}

body.light-theme .term-chat {
  --t-line: #d0d7de;
  --t-faint: #8c959f;
  --t-bg-soft: #eef1f4;
  --t-code-bg: #eef1f4;
  --t-red: #cf222e;
  --t-amber: #9a6700;
  --t-blue: #0969da;
  --t-sel: rgba(15, 123, 79, 0.08);
}

.term-chat .term-scroll {
  flex: 1;
  overflow-y: auto;
  padding: 18px 24px 22px;
  min-width: 0;
}

.term-chat .term-scroll::-webkit-scrollbar {
  width: 8px;
}

.term-chat .term-scroll::-webkit-scrollbar-thumb {
  background: var(--t-line);
  border-radius: 4px;
}

/* 会话 meta 行 */
.term-chat .t-meta {
  color: var(--t-faint);
  font-size: 11.5px;
  margin-bottom: 16px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

/* 提示符 */
.term-chat .pfx {
  color: var(--terminal-success);
  flex-shrink: 0;
}

/* 用户消息 → 日志行 */
.term-chat .t-user {
  margin: 16px 0 4px;
}

.term-chat .t-user .row {
  display: flex;
  gap: 10px;
  align-items: baseline;
}

.term-chat .t-user .txt {
  color: var(--terminal-text);
  font-weight: 600;
  word-break: break-word;
  white-space: pre-wrap;
}

.term-chat .t-user .tm {
  margin-left: auto;
  color: var(--t-faint);
  font-size: 11px;
  flex-shrink: 0;
}

/* 技能指定标签（❯ 行内内联混排，随文本流换行） */
.term-chat .t-skill {
  color: var(--terminal-success);
  font-weight: 600;
  margin: 0 5px;
}

.term-chat .t-skill i {
  margin-right: 5px;
  font-size: 10px;
}

.term-chat .t-attach {
  margin: 4px 0 0 22px;
  color: var(--terminal-idle);
  font-size: 11.5px;
}

.term-chat .t-attach .lk {
  color: var(--t-blue);
  cursor: pointer;
  border-bottom: 1px dashed color-mix(in srgb, var(--t-blue) 50%, transparent);
}

/* 思考过程折叠行 + :: 暗色斜体行 */
.term-chat .t-think-toggle {
  margin: 12px 0 6px 22px;
  color: var(--t-faint);
  font-size: 12.5px;
  cursor: pointer;
  user-select: none;
}

.term-chat .t-think-toggle:hover {
  color: var(--terminal-idle);
}

.term-chat .t-think-toggle .tri {
  display: inline-block;
  width: 12px;
  color: var(--terminal-success);
}

/* live 态：braille 转轮占位（思考中），固定宽防抖 */
.term-chat .t-think-toggle .tri.spin-live {
  color: var(--terminal-success);
}

.term-chat .t-think-toggle.open .tri::before {
  content: '▾';
}

.term-chat .t-think-toggle:not(.open) .tri::before {
  content: '▸';
}

.term-chat .t-flow {
  min-width: 0;
}

.term-chat .t-think {
  margin: 12px 0 4px 22px;
  color: var(--terminal-idle);
  font-style: italic;
  font-size: 13px;
  word-break: break-word;
}

.term-chat .t-think::before {
  content: ':: ';
  font-style: normal;
  color: var(--t-faint);
}

/* 工具调用 → $ 命令行 + 状态 */
.term-chat .t-cmd {
  margin: 10px 0 2px 22px;
  font-size: 13px;
  cursor: pointer;
  min-width: 0;
}

.term-chat .t-cmd:hover .args {
  color: var(--terminal-success);
}

.term-chat .t-cmd .dollar {
  color: var(--terminal-success);
  margin-right: 8px;
}

.term-chat .t-cmd .args {
  color: var(--terminal-text);
  word-break: break-all;
  transition: color 0.15s;
}

.term-chat .t-cmd .st {
  margin-left: 8px;
  font-size: 11.5px;
  flex-shrink: 0;
}

.term-chat .t-cmd .st.ok {
  color: var(--terminal-success);
}

.term-chat .t-cmd .st.err {
  color: var(--t-red);
}

.term-chat .t-cmd .st.run {
  color: var(--t-amber);
  display: inline-block;
  min-width: 1.2em;
}

/* 命令行详情（复用 ChipDetail，终端风容器） */
.term-chat .term-detail {
  margin: 6px 0 8px 44px;
  border: 1px solid var(--t-line);
  border-radius: 6px;
  background: var(--t-bg-soft);
  padding: 8px;
  overflow: hidden;
}

/* 回答 → 终端排版正文（md 为 v-html 注入，样式走 .term-chat 前缀全局作用域） */
.term-chat .t-answer {
  margin: 14px 0 6px 22px;
  min-width: 0;
}

.term-chat .t-answer .md p {
  margin: 8px 0;
}

.term-chat .t-answer .md ul,
.term-chat .t-answer .md ol {
  margin: 6px 0;
  padding-left: 16px;
}

.term-chat .t-answer .md li {
  padding-left: 4px;
}

.term-chat .t-answer .md h1,
.term-chat .t-answer .md h2,
.term-chat .t-answer .md h3,
.term-chat .t-answer .md h4 {
  margin: 14px 0 4px;
  font-weight: 700;
}

.term-chat .t-answer .md code {
  background: color-mix(in srgb, var(--terminal-text) 9%, transparent);
  color: var(--t-blue);
  border-radius: 4px;
  padding: 0 5px;
  font-size: 12px;
}

/* 代码块外壳：CL3 命令前缀式（对齐 term-code-lang-mockup）——边框/圆角/底色移至外壳，
   头部 $ 绿提示符 + 语言名 + 复制按钮，pre 内部滚动使头部常驻；
   底色比终端背景深一档（--t-code-bg：夜间 #0b0e14 / 日间 #eef1f4），仅靠微差与描边区分轮廓 */
.term-chat .t-answer .md .t-code {
  background: var(--t-code-bg);
  border: 1px solid var(--border-color);
  border-radius: 6px;
  margin: 12px 0;
}

.term-chat .t-answer .md .t-code-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 5px 12px;
  border-bottom: 1px solid var(--border-color);
}

.term-chat .t-answer .md .t-code-head .cmd {
  font-size: 11px;
  color: var(--terminal-idle);
}

.term-chat .t-answer .md .t-code-head .cmd .p {
  color: var(--terminal-success);
  font-weight: 600;
  margin-right: 7px;
}

.term-chat .t-answer .md .t-code-copy {
  background: none;
  border: none;
  cursor: pointer;
  padding: 2px 4px;
  font-size: 12px;
  color: var(--terminal-idle);
  opacity: 0.7;
  transition: color 0.15s, opacity 0.15s;
}

.term-chat .t-answer .md .t-code-copy:hover {
  color: var(--terminal-success);
  opacity: 1;
}

.term-chat .t-answer .md .t-code-copy.copied {
  color: var(--terminal-success);
  opacity: 1;
}

.term-chat .t-answer .md pre {
  background: var(--t-code-bg);
  border: 1px solid var(--border-color);
  border-radius: 6px;
  padding: 0;
  margin: 12px 0;
  max-height: 560px;
  overflow: auto;
}
/* 包装后外壳接管边框与外边距，pre 退化为纯滚动容器（裸 pre 骨架与 .t-code 对齐，防流式重建抖动） */
.term-chat .t-answer .md .t-code > pre {
  background: transparent;
  border: none;
  border-radius: 0;
  margin: 0;
}

/* 代码对齐气泡版墨线加重定稿（index.css .msg .bubble pre code）：字重 500、基础色 #e6edf3、同字体栈 */
.term-chat .t-answer .md pre code {
  display: block;
  padding: 13px 16px;
  background: transparent;
  border: none;
  overflow-x: visible;
  width: max-content;
  min-width: 100%;
  color: #e6edf3;
  font-family: 'JetBrains Mono', 'Fira Code', 'Noto Sans SC Variable', 'Noto Sans SC', 'Microsoft YaHei', monospace;
  font-size: 12.5px;
  font-weight: 500;
}

/* 日间基础色对齐气泡版（body.light-theme .msg .bubble pre code → --text-code） */
body.light-theme .term-chat .t-answer .md pre code {
  color: var(--text-code);
}

/* 文本型语言块（markdown/text）默认换行，与气泡版对齐；width 还原 auto 才能真正折行（max-content 按最长行撑宽） */
.term-chat .t-answer .md pre code.language-markdown,
.term-chat .t-answer .md pre code.language-text,
.term-chat .t-answer .md pre code.language-txt,
.term-chat .t-answer .md pre code.language-plaintext,
.term-chat .t-answer .md pre code.language-plain {
  white-space: pre-wrap;
  word-break: break-word;
  width: auto;
}

.term-chat .t-answer .md a {
  color: var(--t-blue);
  text-decoration: none;
  border-bottom: 1px dashed color-mix(in srgb, var(--t-blue) 50%, transparent);
}

.term-chat .t-answer .md blockquote {
  border-left: 2px solid var(--t-line);
  margin: 8px 0;
  padding: 2px 12px;
  color: var(--terminal-idle);
}

/* 表格：TE3 绿表头强调（对齐 term-table-mockup）——无竖线，表头绿字 + 半透明绿重底线，hover 行高亮 */
.term-chat .t-answer .md table {
  display: block;
  overflow-x: auto;
  border-collapse: collapse;
  width: 100%;
  margin: 10px 0;
  font-size: 12px;
}

.term-chat .t-answer .md th,
.term-chat .t-answer .md td {
  padding: 5px 12px;
  text-align: left;
  border-bottom: 1px solid var(--t-line);
}

.term-chat .t-answer .md th {
  font-weight: 600;
  color: var(--terminal-success);
  font-size: 11.5px;
  border-bottom: 2px solid color-mix(in srgb, var(--terminal-success) 45%, transparent);
}

.term-chat .t-answer .md tr:last-child td {
  border-bottom: none;
}

.term-chat .t-answer .md tbody tr:hover td {
  background: var(--t-sel);
}

.term-chat .t-answer .md img {
  max-width: 100%;
  border-radius: 6px;
}

.term-chat .t-answer .md hr {
  border: none;
  border-top: 1px dashed var(--t-line);
  margin: 12px 0;
}

/* 流式光标 */
.term-chat .cursor {
  display: inline-block;
  width: 0.62em;
  color: var(--terminal-success);
  animation: term-blink 1.1s steps(1) infinite;
}

.term-chat .cursor::before {
  content: '▊';
}

@keyframes term-blink {
  0%,
  49% {
    opacity: 1;
  }
  50%,
  100% {
    opacity: 0;
  }
}

/* connecting spinner 行 */
.term-chat .t-typing {
  margin: 14px 0 4px 22px;
  display: flex;
  gap: 10px;
  align-items: baseline;
}

.term-chat .t-typing .dim {
  color: var(--t-faint);
  font-size: 12px;
}

/* ===== 欢迎态 hero：复用气泡模式 WelcomeHero 组件（同一 DOM/样式），终端容器为普通块需补水平居中与满高拉伸 ===== */
.term-chat .term-scroll > .welcome-hero {
  margin-inline: auto;
  min-height: 100%;
}

/* ===== V3 控制台面板输入区：输入行 / 底栏 两段式 ===== */
.term-chat .term-console {
  border-top: 1px solid var(--t-line);
  flex-shrink: 0;
  min-width: 0;
}

.term-chat .tc-foot {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 6px 16px;
  background: var(--t-bg-soft);
  font-size: 11px;
  color: var(--t-faint);
}

.term-chat .tc-foot { border-top: 1px solid var(--t-line); }
.term-chat .tc-spring { flex: 1; }
.term-chat .tc-hint { white-space: nowrap; }

.term-chat .tc-foot .key {
  display: inline-block;
  border: 1px solid var(--t-line);
  border-bottom-width: 2px;
  border-radius: 5px;
  padding: 0 6px;
  color: var(--t-faint);
  font-size: 10.5px;
  margin-right: 4px;
}

/* 模型文字 + 向上生长的下拉菜单 */
.term-chat .tc-model-wrap { position: relative; flex-shrink: 0; }
.term-chat .tc-model {
  background: none;
  border: none;
  padding: 0;
  font: inherit;
  font-size: 11px;
  color: var(--terminal-success);
  cursor: pointer;
  transition: color 0.15s;
}
.term-chat .tc-model:hover { text-decoration: underline; }
/* 工作区锁定（已有对话）：禁用态——灰显+去下拉箭头，点击不弹菜单，hover 保留原因说明 */
.term-chat .tc-model.locked,
.term-chat .tc-model.locked:hover {
  color: var(--text-muted);
  text-decoration: none;
  cursor: not-allowed;
}
.term-chat .tc-tri { font-size: 9px; opacity: 0.7; margin-left: 2px; }
.term-chat .tc-model-menu {
  position: absolute;
  right: 0;
  bottom: calc(100% + 6px);
  min-width: 200px;
  max-height: 260px;
  overflow-y: auto;
  background: var(--t-bg-soft);
  border: 1px solid var(--t-line);
  border-radius: 8px;
  padding: 4px;
  z-index: 40;
  box-shadow: 0 10px 28px rgba(0, 0, 0, 0.4);
}
body.light-theme .term-chat .tc-model-menu { box-shadow: 0 10px 28px rgba(31, 35, 40, 0.14); }
.term-chat .tc-model-item {
  display: block;
  width: 100%;
  text-align: left;
  background: none;
  border: none;
  border-radius: 5px;
  padding: 4px 9px;
  font: inherit;
  font-size: 11.5px;
  color: var(--t-dim);
  cursor: pointer;
}
.term-chat .tc-model-item:hover { background: rgba(255, 255, 255, 0.05); color: var(--terminal-text); }
body.light-theme .term-chat .tc-model-item:hover { background: rgba(31, 35, 40, 0.06); }
.term-chat .tc-model-item.on { color: var(--terminal-success); }
.term-chat .tc-model-item.on::after { content: ' ✓'; }

/* 输入行 + 待发附件 chips */
.term-chat .tc-body { padding: 11px 16px; }
.term-chat .tc-atts {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin-bottom: 8px;
}
.term-chat .tc-att-chip {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  border: 1px solid var(--t-line);
  border-radius: 6px;
  padding: 1px 8px;
  font-size: 11.5px;
  color: var(--t-dim);
  background: var(--terminal-bg);
}
.term-chat .tc-att-chip .x {
  background: none;
  border: none;
  padding: 0 2px;
  font-size: 13px;
  line-height: 1;
  color: var(--t-faint);
  cursor: pointer;
}
.term-chat .tc-att-chip .x:hover { color: var(--t-red); }

.term-chat .tc-row {
  display: flex;
  gap: 10px;
  align-items: baseline;
}

.term-chat .tc-row textarea {
  flex: 1;
  background: none;
  border: none;
  outline: none;
  resize: none;
  color: var(--terminal-text);
  font: inherit;
  line-height: inherit;
  padding: 0;
  min-width: 0;
  height: 22px;
  caret-color: var(--terminal-success);
}

.term-chat .tc-row textarea::placeholder {
  color: var(--t-faint);
}

/* 底栏：附件链接 / 键帽提示 / 行动按钮 */
.term-chat .tc-att {
  background: none;
  border: none;
  font: inherit;
  font-size: 11.5px;
  cursor: pointer;
  padding: 0;
  color: var(--t-dim);
  white-space: nowrap;
}
.term-chat .tc-att:hover { color: var(--terminal-success); }

.term-chat .tc-live { color: var(--terminal-success); }

.term-chat .tc-btn {
  background: rgba(126, 231, 135, 0.14);
  border: none;
  border-radius: 6px;
  padding: 2px 13px;
  font: inherit;
  font-size: 11.5px;
  color: var(--terminal-success);
  cursor: pointer;
  transition: background 0.15s;
  white-space: nowrap;
  flex-shrink: 0;
}
.term-chat .tc-btn:hover { background: rgba(126, 231, 135, 0.24); }
.term-chat .tc-btn.stop { background: rgba(255, 123, 114, 0.14); color: var(--t-red); }
.term-chat .tc-btn.stop:hover { background: rgba(255, 123, 114, 0.24); }

/* 消息尾部变更清单（git-status 风：A/M/D 色标，非删除行点击预览） */
.term-chat .t-changed {
  margin: 10px 0 6px 22px;
}
.term-chat .t-changed-head {
  color: var(--t-faint);
  font-size: 11.5px;
  margin-bottom: 2px;
}
.term-chat .t-changed-row {
  display: flex;
  gap: 9px;
  align-items: baseline;
  font-size: 12px;
  min-width: 0;
}
.term-chat .t-changed-row .op {
  flex-shrink: 0;
  font-weight: 700;
  width: 1.2em;
}
.term-chat .t-changed-row .op.write { color: var(--terminal-success); }
.term-chat .t-changed-row .op.edit { color: var(--t-amber); }
.term-chat .t-changed-row .op.delete { color: var(--t-red); }
.term-chat .t-changed-row .pth {
  color: var(--terminal-idle);
  word-break: break-all;
}
.term-chat .t-changed-row.link { cursor: pointer; }
.term-chat .t-changed-row.link .pth { color: var(--t-blue); }
.term-chat .t-changed-row.link:hover .pth {
  color: var(--terminal-success);
  text-decoration: underline;
}

/* 底栏上下文占用（原型 ctx 形态）：百分比 + 占用条 + 已用/窗口 token 数；
   条上 80% 刻度 = 压缩触发线（context.rs 高水位 0.8），≥80% 整体转琥珀提醒 */
.term-chat .tc-ctx {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  color: var(--t-faint);
  font-size: 11px;
  white-space: nowrap;
  cursor: default;
}
.term-chat .tc-ctx .bar {
  width: 74px;
  height: 5px;
  border-radius: 2px;
  background: var(--t-line);
  position: relative;
}
.term-chat .tc-ctx .bar i {
  display: block;
  height: 100%;
  background: var(--terminal-success);
  border-radius: 2px;
  transition: width 0.3s ease;
}
.term-chat .tc-ctx .tick {
  position: absolute;
  left: 80%;
  top: -2px;
  width: 2px;
  height: 9px;
  background: var(--t-faint);
}
.term-chat .tc-ctx .tok {
  font-variant-numeric: tabular-nums;
}
.term-chat .tc-ctx.hot { color: var(--t-amber); }
.term-chat .tc-ctx.hot .bar i { background: var(--t-amber); }

/* 工作区菜单：复用模型菜单体系，改为左对齐贴按钮 + 分组标签行 */
.term-chat .tc-ws-menu {
  right: auto;
  left: 0;
  min-width: 240px;
}
.term-chat .tc-ws-label {
  padding: 4px 9px 2px;
  font-size: 10px;
  color: var(--t-faint);
  letter-spacing: 0.4px;
}

/* 日间按钮底色（低饱和同色系） */
body.light-theme .term-chat .tc-btn { background: rgba(15, 123, 79, 0.1); }
body.light-theme .term-chat .tc-btn:hover { background: rgba(15, 123, 79, 0.18); }
body.light-theme .term-chat .tc-btn.stop { background: rgba(207, 34, 46, 0.1); }
body.light-theme .term-chat .tc-btn.stop:hover { background: rgba(207, 34, 46, 0.18); }
</style>
