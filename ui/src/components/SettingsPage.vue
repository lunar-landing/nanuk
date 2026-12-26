<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { testMcp, testProvider, getAgentMd, getConfig, listTools, saveAgentMd } from '@/api/config'
import { renderMarkdown } from '@/utils/markdown'
import { useConfigStore } from '@/stores/config'
import { useTheme } from '@/composables/theme'
import { useSessionGroupMode } from '@/composables/sessionGroupMode'
import { setLocale } from '@/i18n'
import { checkUpdate, installUpdate, isDesktopShell, type UpdateMeta } from '@/utils/desktopUpdate'
import PetLibrary from './PetLibrary.vue'
import SkillsView from '@/components/skills/SkillsView.vue'
import MemoryView from '@/components/memory/MemoryView.vue'
import ArchiveView from '@/components/archive/ArchiveView.vue'
import PluginManager from '@/components/plugins/PluginManager.vue'
import UsageView from '@/components/UsageView.vue'
import ThemeMarketPanel from '@/components/ThemeMarketPanel.vue'
import type { AppConfigPatch, ModelConfig, ModelType, McpTransport, ToolInfo } from '@/types'
import { NAV_GROUPS, SETTINGS_TABS, useSettingsStore, type SettingsTabId } from '@/stores/settings'
import { loadNotifyPrefs, saveNotifyPrefs, type NotifyStay } from '@/utils/notifyPrefs'
import { useUiStore } from '@/stores/ui'
import { usePluginsStore } from '@/stores/plugins'

/**
 * 全局设置页（~/.nanuk/config.json，与工作区无关）：旧弹窗壳退役，现为整栏覆盖视图——
 * 左侧侧栏切设置菜单，本层只渲染当前页内容。
 * 即时保存：改什么保存什么，各配置块变更后直接持久化，无草稿与整体保存按钮。
 * 组件由 store.open（v-if）控制挂载，每次打开重新拉取（apiKey 因此总以掩码回显）。
 */
const settings = useSettingsStore()
const { t, locale } = useI18n()
const config = useConfigStore()

// ===== 预设（对齐旧 MODEL_TYPES / MODEL_PRESETS；label 存字典 key，渲染时翻译保证切语言同步）=====
// 型号清单 2026-12 联网校准（kimi-k3.1 / gpt-6.1 / gemini-4 / doubao-seed-2-1 现役型号；型号 ID 随厂商演进，清单外一律可手输）
const MODEL_TYPES: { id: ModelType; label: string }[] = [
  { id: 'pay-as-you-go', label: 'settings.typePayAsYouGo' },
  { id: 'token-plan', label: 'settings.typeTokenPlan' },
  { id: 'free', label: 'settings.typeFree' },
]
const MODEL_PRESETS: Record<string, { label: string; models: string[]; types: ModelType[]; baseUrls: Partial<Record<ModelType, string>> }> = {
  dashscope: {
    label: 'settings.presetDashscope',
    models: ['qwen3.7-plus', 'qwen-max-latest', 'qwen-plus-latest', 'qwen3-coder-plus'],
    types: ['pay-as-you-go'],
    baseUrls: { 'pay-as-you-go': 'https://dashscope.aliyuncs.com/compatible-mode/v1' },
  },
  deepseek: { label: 'settings.presetDeepSeek', models: ['deepseek-chat', 'deepseek-reasoner'], types: ['pay-as-you-go'], baseUrls: { 'pay-as-you-go': 'https://api.deepseek.com/v1' } },
  moonshot: { label: 'settings.presetMoonshot', models: ['kimi-k3.1-pro', 'kimi-k3.1-pro-highspeed', 'kimi-k3'], types: ['pay-as-you-go'], baseUrls: { 'pay-as-you-go': 'https://api.moonshot.cn/v1' } },
  zhipu: { label: 'settings.presetZhipu', models: ['glm-5.3', 'glm-4.6', 'glm-4.5', 'glm-4.5-air'], types: ['pay-as-you-go', 'token-plan'], baseUrls: { 'pay-as-you-go': 'https://open.bigmodel.cn/api/paas/v4', 'token-plan': 'https://open.bigmodel.cn/api/coding/paas/v4' } },
  xiaomi: { label: 'settings.presetXiaomi', models: ['MiMo'], types: ['pay-as-you-go', 'token-plan'], baseUrls: { 'pay-as-you-go': 'https://api.xiaomimimo.com/v1', 'token-plan': 'https://token-plan-cn.xiaomimimo.com/v1' } },
  volcengine: { label: 'settings.presetVolcengine', models: ['doubao-seed-2-1-pro-260915', 'doubao-seed-2-1-pro-260628', 'doubao-seed-1-6', 'doubao-seed-1-6-thinking'], types: ['pay-as-you-go'], baseUrls: { 'pay-as-you-go': 'https://ark.cn-beijing.volces.com/api/v3' } },
  siliconflow: { label: 'settings.presetSiliconFlow', models: ['deepseek-ai/DeepSeek-V3.2', 'Qwen/Qwen3-235B-A22B', 'Qwen/Qwen3-32B', 'zai-org/GLM-4.6'], types: ['pay-as-you-go'], baseUrls: { 'pay-as-you-go': 'https://api.siliconflow.cn/v1' } },
  openai: { label: 'settings.presetOpenAI', models: ['gpt-6.1-terra', 'gpt-6.1-sol', 'gpt-6-luna', 'gpt-5.1'], types: ['pay-as-you-go'], baseUrls: { 'pay-as-you-go': 'https://api.openai.com/v1' } },
  gemini: { label: 'settings.presetGemini', models: ['gemini-4-argon', 'gemini-4-carbon', 'gemini-4-hydrogen', 'gemini-3.8-flash'], types: ['pay-as-you-go', 'free'], baseUrls: { 'pay-as-you-go': 'https://generativelanguage.googleapis.com/v1beta/openai', 'free': 'https://generativelanguage.googleapis.com/v1beta/openai' } },
  openrouter: { label: 'settings.presetOpenRouter', models: ['openai/gpt-6-luna', 'anthropic/claude-opus-5.5', 'google/gemini-3.8-flash', 'moonshotai/kimi-k3'], types: ['pay-as-you-go'], baseUrls: { 'pay-as-you-go': 'https://openrouter.ai/api/v1' } },
  ollama: { label: 'settings.presetOllama', models: ['qwen3', 'deepseek-r1', 'glm4', 'llama3.1'], types: ['free'], baseUrls: { 'free': 'http://localhost:11434/v1' } },
}
const TRANSPORTS: McpTransport[] = ['streamable-http', 'http-sse', 'stdio']
const PROVIDER_DOT_CLASS: Record<string, string> = {
  dashscope: 'mc-dot-dashscope',
  deepseek: 'mc-dot-deepseek',
  moonshot: 'mc-dot-moonshot',
  zhipu: 'mc-dot-zhipu',
  xiaomi: 'mc-dot-xiaomi',
  volcengine: 'mc-dot-volcengine',
  siliconflow: 'mc-dot-siliconflow',
  openai: 'mc-dot-openai',
  gemini: 'mc-dot-gemini',
  openrouter: 'mc-dot-openrouter',
  ollama: 'mc-dot-ollama',
}
/** 工具图标：双字母 mono 块（跨平台渲染一致），未知工具回退 TL */
const TOOL_ICONS: Record<string, string> = {
  read: 'RD', grep: 'GP', glob: 'GL', replace: 'RW', write: 'WR',
  delete_file: 'DF', bash: 'SH', web_fetch: 'WF', baidu_search: 'BS', http: 'HT',
  material_list: 'ML', material_tree: 'MT', material_read: 'MR',
  material_create_kb: 'MC', material_write: 'MW',
}
const CATEGORY_LABELS: Record<string, string> = {
  file: 'settings.categoryFile',
  network: 'settings.categoryNetwork',
  other: 'settings.categoryOther',
}

/** 产品版本（与根 pom.xml <revision> 保持同步；纯静态展示，后端暂无版本接口） */
const APP_VERSION = '0.6.0'

// ===== 在线更新（仅桌面壳）：检查 → 展示新版本 → 下载安装（NSIS 静默升级 + 自动重启） =====
const updSupported = isDesktopShell()
const upd = ref({
  phase: 'idle' as 'idle' | 'checking' | 'uptodate' | 'available' | 'downloading' | 'error',
  meta: null as UpdateMeta | null,
  pct: null as number | null,
  busy: false,
  err: '',
})
const uiStore = useUiStore()
// 角标→卡片贯通：设置按钮绿点（ui.updateAvailable）命中时关于页卡片直接呈「发现新版本」，
// 不必再点一次检查；install 启动即清角标（页随进程消亡，清除只为异常回退路径）
watch(
  () => uiStore.updateAvailable,
  (m) => {
    if (m && !upd.value.busy && (upd.value.phase === 'idle' || upd.value.phase === 'uptodate')) {
      upd.value.meta = m
      upd.value.phase = 'available'
    }
  },
  { immediate: true },
)
async function onCheckUpdate() {
  if (upd.value.busy) return
  upd.value.busy = true
  upd.value.phase = 'checking'
  upd.value.err = ''
  try {
    const meta = await checkUpdate()
    upd.value.meta = meta
    upd.value.phase = meta ? 'available' : 'uptodate'
    // 手动检查结果同步进角标状态源（命中=挂绿点；已最新=清点）
    uiStore.setUpdateAvailable(meta)
  } catch (e) {
    upd.value.phase = 'error'
    upd.value.err = String((e as Error)?.message ?? e).replace(/^.*：/, '')
  } finally {
    upd.value.busy = false
  }
}
async function onInstallUpdate() {
  if (upd.value.busy) return
  upd.value.busy = true
  upd.value.phase = 'downloading'
  upd.value.pct = null
  uiStore.setUpdateAvailable(null)
  try {
    // 成功 = 新版本已拉起、旧进程被替换（正常情况下页面随进程消亡，走不到 catch）
    await installUpdate((pct) => { upd.value.pct = pct })
  } catch (e) {
    upd.value.phase = 'error'
    upd.value.err = String((e as Error)?.message ?? e).replace(/^.*：/, '')
  } finally {
    upd.value.busy = false
  }
}

// Tab 定义与侧栏设置菜单共享（stores/settings.ts 的 SETTINGS_TABS）
const TABS = SETTINGS_TABS
type TabId = SettingsTabId

/** MCP 草稿：headers 平铺为 {k,v}[] 便于行内编辑 */
interface McpDraft {
  originalName?: string
  name: string
  transport: McpTransport
  url: string
  enabled: boolean
  headers: { k: string; v: string }[]
}

// ===== 配置状态（各块变更后即时持久化，无草稿）=====
const loading = ref(true)
const loadError = ref(false)
/** 当前页来自 store：侧栏设置菜单与设置页同源（菜单点击/搜索跳转/页内切换共用） */
const activeTab = computed<TabId>({
  get: () => settings.tab,
  set: (v) => { settings.tab = v },
})
const defaultIndex = ref(-1) // 指向默认模型，避免改名后丢失默认标记
const models = ref<ModelConfig[]>([])
const modelQuery = ref('')
const modelProviderFilter = ref('all')
const providerTesting = ref(false)
const providerTestState = ref<'idle' | 'ok' | 'err'>('idle')
const providerTestMsg = ref('')
const mcpServers = ref<McpDraft[]>([])
const disabledTools = ref<string[]>([])
const tools = ref<ToolInfo[]>([])
/** 插件启停联动：装卸模块后重拉工具目录，工具页即时反映（停用模块的工具条目由后端门禁过滤） */
const pluginsStore = usePluginsStore()
watch(
  () => pluginsStore.modules.map((m) => `${m.id}:${m.enabled}`).join(','),
  () => {
    if (!pluginsStore.loaded) return
    void listTools()
      .then((t) => (tools.value = t))
      .catch(() => {})
  },
)

// ===== 应用 Tab：AGENT.md 系统提示词在线编辑（保存即热生效） =====
const agentMd = ref('')
const agentMdExists = ref(false)
const agentMdDefault = ref('')
const agentMdSaving = ref(false)
const agentMdTip = ref('')
const agentMdEditing = ref(false)
const agentMdSaved = ref('')
// ===== 系统 Tab：派生工作区存储位置（独立保存；保存后后端全量迁移已有派生工作区） =====
const derivedDir = ref('')
const defaultDerivedDir = ref('')
/** 载入时的已保存值（派生目录脏判断基准） */
const derivedDirSaved = ref('')
const derivedSaving = ref(false)
const derivedTip = ref('')
const derivedTipOk = ref(false)
const derivedDirty = computed(() => derivedDir.value.trim() !== derivedDirSaved.value)
// ===== 系统 Tab：最大迭代数（ReAct 循环上限；独立保存，后端钳制 1~1000，热重载生效） =====
const maxIter = ref(100)
const maxIterSaved = ref(100)
const maxIterSaving = ref(false)
const maxIterTip = ref('')
const maxIterTipOk = ref(false)
const maxIterDirty = computed(() => Number(maxIter.value) !== maxIterSaved.value)
// ===== 历史压缩（路径①滞回摘要压缩）：开关/预算即改即存；预算空 = 自动（模型窗口 ÷2，0 哨兵清空）=====
const compactOn = ref(true)
const compactBudget = ref<string | number>('500') // 输入框原始值；单位 k（1k=1000 tokens）；v-model on type=number 会赋数字
const compactBudgetSaved = ref(500)
const compactTrigger = ref<string | number>(80)
const compactTriggerSaved = ref(80)
const compactSaving = ref(false)
const compactTip = ref('')
const compactTipOk = ref(false)
/** 归一化预算输入（k）：4~2000 整数；空/非法 = undefined。
    入参兼容 string|number——v-model on type=number 赋的是数字，调 trim 会崩（踩过实录） */
const normBudget = (s: string | number): number | undefined => {
  const n = Math.floor(Number(s))
  return Number.isFinite(n) && n >= 4 && n <= 2000 ? n : undefined
}
/** 归一化触发线输入：50~95 整数；空/非法 = undefined */
const normPct = (s: string | number): number | undefined => {
  const n = Math.floor(Number(s))
  return Number.isFinite(n) && n >= 50 && n <= 95 ? n : undefined
}
/** 即时保存开关（失败回滚 UI 态） */
async function toggleCompact() {
  if (compactSaving.value) return
  compactSaving.value = true
  compactTip.value = ''
  const next = compactOn.value
  try {
    const res = await config.save({ summaryCompressionEnabled: next })
    if (!res.success) {
      compactOn.value = !next
      compactTip.value = res.message || t('settings.saveFailed')
      compactTipOk.value = false
    }
  } catch (e) {
    compactOn.value = !next
    compactTip.value = e instanceof Error ? e.message : String(e)
    compactTipOk.value = false
  } finally {
    compactSaving.value = false
  }
}
/** 即时保存预算（change 触发；必须实填，空/非法回滚输入框） */
async function saveBudget() {
  const b = normBudget(compactBudget.value)
  if (b === undefined) {
    compactTip.value = t('settings.sysCompactInvalid')
    compactTipOk.value = false
    compactBudget.value = String(compactBudgetSaved.value)
    return
  }
  if (b === compactBudgetSaved.value) return
  compactSaving.value = true
  compactTip.value = ''
  try {
    const res = await config.save({ maxContextTokens: b * 1000 })
    if (res.success) {
      compactBudgetSaved.value = b
      compactTipOk.value = true
    } else {
      compactTip.value = res.message || t('settings.saveFailed')
      compactTipOk.value = false
      compactBudget.value = String(compactBudgetSaved.value)
    }
  } catch (e) {
    compactTip.value = e instanceof Error ? e.message : String(e)
    compactTipOk.value = false
    compactBudget.value = String(compactBudgetSaved.value)
  } finally {
    compactSaving.value = false
  }
}
/** 即时保存触发线（change 触发；非法/失败回滚输入框） */
async function saveTrigger() {
  const p = normPct(compactTrigger.value)
  if (p === undefined) {
    compactTip.value = t('settings.sysCompactTriggerInvalid')
    compactTipOk.value = false
    compactTrigger.value = String(compactTriggerSaved.value)
    return
  }
  if (p === compactTriggerSaved.value) return
  compactSaving.value = true
  compactTip.value = ''
  try {
    const res = await config.save({ compactTriggerPct: p })
    if (res.success) {
      compactTriggerSaved.value = p
      compactTipOk.value = true
    } else {
      compactTip.value = res.message || t('settings.saveFailed')
      compactTipOk.value = false
      compactTrigger.value = String(compactTriggerSaved.value)
    }
  } catch (e) {
    compactTip.value = e instanceof Error ? e.message : String(e)
    compactTipOk.value = false
    compactTrigger.value = String(compactTriggerSaved.value)
  } finally {
    compactSaving.value = false
  }
}
/** 预览模式：markdown 渲染结果 */
const agentMdPreviewHtml = computed(() => renderMarkdown(agentMd.value || ''))
/** 进入编辑：快照当前内容，取消时可回滚 */
function startEditAgentMd() {
  agentMdSaved.value = agentMd.value
  agentMdEditing.value = true
}
/** 取消编辑：回滚快照并返回预览 */
function cancelAgentMdEdit() {
  agentMd.value = agentMdSaved.value
  agentMdTip.value = ''
  agentMdEditing.value = false
}

/** 拉取配置到本地状态（onMounted 首次 + 每次打开设置页时重读——
 *  首启向导在挂载之后才写入模型配置，只靠 onMounted 会读到空列表） */
async function loadConfig() {
  try {
    const cfg = await getConfig()
    models.value = (cfg.models ?? []).map((m) => ({
      name: m.name ?? '',
      provider: m.provider || 'dashscope',
      // 仅开放按量付费，历史配置中的其他类型归一化
      type: MODEL_TYPES.some((x) => x.id === m.type) ? m.type : 'pay-as-you-go',
      model: m.model ?? '',
      baseUrl: m.baseUrl ?? '',
      apiKey: m.apiKey ?? '',
    }))
    let di = models.value.findIndex((m) => m.name === cfg.defaultModel)
    if (di < 0) di = models.value.length > 0 ? 0 : -1
    defaultIndex.value = di
    checks.value = {}
    mcpServers.value = (cfg.mcpServers ?? []).map((s) => ({
      originalName: s.name,
      name: s.name ?? '',
      transport: s.transport || 'streamable-http',
      url: s.url ?? '',
      enabled: s.enabled !== false,
      headers: Object.entries(s.headers ?? {}).map(([k, v]) => ({ k, v })),
    }))
    disabledTools.value = [...(cfg.disabledTools ?? [])]
    derivedDir.value = cfg.derivedWorkspaceDir ?? ''
    derivedDirSaved.value = derivedDir.value
    defaultDerivedDir.value = cfg.defaultDerivedDir ?? ''
    maxIter.value = cfg.maxIterations ?? 100
    maxIterSaved.value = maxIter.value
    compactOn.value = cfg.summaryCompressionEnabled !== false
    compactBudget.value = String(
      typeof cfg.maxContextTokens === 'number' && cfg.maxContextTokens > 0
        ? Math.max(4, Math.floor(cfg.maxContextTokens / 1000))
        : 500,
    )
    compactBudgetSaved.value = Math.floor(Number(compactBudget.value))
    compactTrigger.value = String(typeof cfg.compactTriggerPct === 'number' ? Math.floor(cfg.compactTriggerPct) : 80)
    compactTriggerSaved.value = Math.floor(Number(compactTrigger.value))
    petCfg.value = { ...PET_DEFAULT, ...(cfg.pet ?? {}), character: cfg.pet?.character && cfg.pet.character !== 'bear' ? cfg.pet.character : 'niumou' } as PetCfg
  } catch {
    loadError.value = true
  } finally {
    loading.value = false
  }
  // 工具为独立接口，拉取失败不阻断配置展示
  try {
    tools.value = await listTools()
  } catch { /* 忽略 */ }
}

/** 按全局作用域拉取 AGENT.md（挂载共用） */
async function loadAgentMd() {
  try {
    const md = await getAgentMd()
    agentMdExists.value = md.exists
    agentMdDefault.value = md.defaultPrompt
    agentMd.value = md.exists ? md.content : md.defaultPrompt
    agentMdSaved.value = agentMd.value
  } catch { /* 忽略 */ }
}

onMounted(() => {
  void loadConfig()
  // 系统提示词为独立接口，随首次挂载拉一次
  void loadAgentMd()
})

// 设置页整栏常驻挂载：每次打开都重读配置（否则首启向导写入的模型在列表里不可见）
watch(
  () => settings.open,
  (v) => {
    if (v) void loadConfig()
  },
)

/** 保存系统提示词（空内容 = 删除文件回退默认） */
async function saveAgentMdNow(content = agentMd.value) {
  agentMdSaving.value = true
  try {
    await saveAgentMd(content)
    agentMd.value = content.trim() ? content : agentMdDefault.value
    agentMdExists.value = content.trim().length > 0
    agentMdTip.value = agentMdExists.value ? t('settings.appSaved') : t('settings.appResetDone')
    agentMdSaved.value = agentMd.value
    agentMdEditing.value = false
  } catch (err) {
    agentMdTip.value = err instanceof Error ? err.message : String(err)
  } finally {
    agentMdSaving.value = false
  }
}

// ===== 展示辅助 =====
function providerLabel(provider: string): string {
  if (provider === 'custom') return t('settings.providerCustom')
  const lbl = MODEL_PRESETS[provider]?.label
  return (lbl && t(lbl)) || provider || t('settings.unknownProvider')
}
function dotClass(provider: string): string {
  return PROVIDER_DOT_CLASS[provider] ?? 'mc-dot-custom'
}
function dotLetter(m: ModelConfig): string {
  const c = providerLabel(m.provider).trim()[0]
  return (c || '?').toUpperCase()
}
function typeLabel(ty: ModelType): string {
  const found = MODEL_TYPES.find((x) => x.id === ty)
  return found ? t(found.label) : ty
}
const modelProviderOptions = computed(() => {
  const ids = Array.from(new Set(models.value.map((m) => m.provider).filter(Boolean)))
  return ids.sort((a, b) => providerLabel(a).localeCompare(providerLabel(b)))
})
const visibleModels = computed(() => {
  const query = modelQuery.value.trim().toLowerCase()
  return models.value
    .map((model, index) => ({ model, index }))
    .filter(({ model }) => {
      if (modelProviderFilter.value !== 'all' && model.provider !== modelProviderFilter.value) return false
      if (!query) return true
      return [model.name, model.model, model.provider, providerLabel(model.provider)]
        .some((value) => String(value || '').toLowerCase().includes(query))
    })
})
function modelEndpoint(m: ModelConfig): string {
  return m.baseUrl || MODEL_PRESETS[m.provider]?.baseUrls?.[m.type] || t('settings.customEndpoint')
}
function modelStatus(m: ModelConfig): 'ready' | 'key' | 'model' {
  if (!m.model) return 'model'
  if (!m.apiKey) return 'key'
  return 'ready'
}
function modelStatusText(m: ModelConfig): string {
  const status = modelStatus(m)
  return status === 'ready' ? t('settings.modelReady') : status === 'key' ? t('settings.modelNeedKey') : t('settings.modelNeedModel')
}
// ===== 模型列表操作 =====
function setDefaultModel(i: number) {
  defaultIndex.value = i
  persistModels()
}
function delModel(i: number) {
  models.value.splice(i, 1)
  if (defaultIndex.value === i) defaultIndex.value = models.value.length > 0 ? 0 : -1
  else if (defaultIndex.value > i) defaultIndex.value--
  persistModels()
}

// ===== 模型编辑子弹窗 =====
const editIndex = ref(-1) // -1 表示新增
const editDraft = ref<ModelConfig | null>(null)
const dlgKeyVisible = ref(false)
const dlgErr = ref(false)
const dlgErrorText = ref('')
const providerOpen = ref(false)
const providerCustom = ref(false) // true = 已选择固定的自定义模型项
const modelOpen = ref(false)
const modelCustom = ref(false) // true = 型号自由输入模式（预设厂商也允许手输清单外型号）
let errTimer: number | undefined

const providerIds = computed(() => Object.keys(MODEL_PRESETS))
const allowedTypes = computed<ModelType[] | null>(() => MODEL_PRESETS[editDraft.value?.provider ?? '']?.types ?? null)
const modelOptions = computed(() => MODEL_PRESETS[editDraft.value?.provider ?? '']?.models ?? [])
// 预设厂商按服务类型对应的系统默认端点（与后端各 ChatModel 实现对齐，仅展示）
const presetBaseUrl = computed(() => MODEL_PRESETS[editDraft.value?.provider ?? '']?.baseUrls?.[editDraft.value?.type ?? 'pay-as-you-go'] ?? '')
const dlgSaveText = computed(() => t('common.save'))

function openEditDialog(i: number) {
  editIndex.value = i
  const firstModel = MODEL_PRESETS.dashscope?.models[0] ?? ''
  const draft: ModelConfig = i >= 0 && models.value[i]
    ? { ...models.value[i]! }
    : { name: '', provider: 'dashscope', type: 'pay-as-you-go' as ModelType, model: firstModel, baseUrl: '', apiKey: '' }
  // 历史自定义厂商统一回显为固定的「自定义模型」选项，不再要求手填厂商名
  if (!providerIds.value.includes(draft.provider)) draft.provider = 'custom'
  editDraft.value = draft
  providerCustom.value = draft.provider === 'custom'
  // 预设厂商但型号是清单外历史值：型号侧同样回显为自由输入模式
  const currentDraft = editDraft.value
  const opts = MODEL_PRESETS[currentDraft?.provider ?? '']?.models ?? []
  modelCustom.value = opts.length > 0 && !!currentDraft?.model && !opts.includes(currentDraft.model)
  dlgKeyVisible.value = false
  providerOpen.value = false
  modelOpen.value = false
  providerTestState.value = 'idle'
  providerTestMsg.value = ''
  dlgErrorText.value = ''
}
function closeEditDialog() {
  editDraft.value = null
  providerOpen.value = false
  modelOpen.value = false
  providerTestState.value = 'idle'
  providerTestMsg.value = ''
  dlgErrorText.value = ''
}
/** 切换厂商：自定义项固定使用 custom；预设厂商回显首个常用模型，类型越界时归一化 */
function selectProvider(pid: string) {
  const d = editDraft.value
  if (!d) return
  providerOpen.value = false
  if (pid === 'custom') {
    const wasCustom = d.provider === 'custom'
    d.provider = 'custom'
    providerCustom.value = true
    if (!wasCustom) {
      d.baseUrl = ''
      d.model = ''
      d.type = 'pay-as-you-go'
    }
    modelCustom.value = true
    modelOpen.value = false
    return
  }
  providerCustom.value = false
  d.provider = pid
  // 预设厂商 baseUrl 由系统托管，丢弃自定义模式下误输入的值
  d.baseUrl = ''
  const p = MODEL_PRESETS[pid]
  d.model = p && p.models.length ? p.models[0]! : ''
  modelCustom.value = false
  modelOpen.value = false
  if (p && p.types && !p.types.includes(d.type)) d.type = p.types[0]!
}
/** 型号下拉选预设项；「自定义模型…」切自由输入（保留手输任意型号的能力） */
function selectModel(v: string) {
  const d = editDraft.value
  if (!d) return
  d.model = v
  modelOpen.value = false
}
function saveEditDialog() {
  const d = editDraft.value
  if (!d) return
  if (!String(d.name ?? '').trim()) {
    dlgErr.value = true
    dlgErrorText.value = t('settings.nameRequired')
    window.clearTimeout(errTimer)
    errTimer = window.setTimeout(() => { dlgErr.value = false }, 1600)
    return
  }
  if (!String(d.model ?? '').trim()) {
    dlgErr.value = true
    dlgErrorText.value = t('settings.modelRequired')
    window.clearTimeout(errTimer)
    errTimer = window.setTimeout(() => { dlgErr.value = false }, 1600)
    return
  }
  if (providerCustom.value) {
    try {
      const u = new URL(String(d.baseUrl ?? '').trim())
      if (!['http:', 'https:'].includes(u.protocol)) throw Error()
    } catch {
      dlgErr.value = true
      dlgErrorText.value = t('settings.baseUrlRequired')
      window.clearTimeout(errTimer)
      errTimer = window.setTimeout(() => { dlgErr.value = false }, 1600)
      return
    }
  }
  // 自定义模型使用固定 provider 标识，避免把厂商文本当成协议类型
  d.provider = providerCustom.value ? 'custom' : String(d.provider ?? '').trim()
  if (editIndex.value >= 0) models.value[editIndex.value] = d
  else {
    models.value.push(d)
    if (defaultIndex.value < 0) defaultIndex.value = models.value.length - 1
  }
  persistModels()
  closeEditDialog()
}
async function testCurrentProvider() {
  const d = editDraft.value
  if (!d || providerTesting.value) return
  const endpoint = String(d.baseUrl || presetBaseUrl.value || '').trim()
  if (!String(d.model || '').trim()) {
    providerTestState.value = 'err'
    providerTestMsg.value = t('settings.modelRequired')
    return
  }
  if (!endpoint) {
    providerTestState.value = 'err'
    providerTestMsg.value = t('settings.baseUrlRequired')
    return
  }
  if (!String(d.apiKey || '').trim() || String(d.apiKey).includes('*')) {
    providerTestState.value = 'err'
    providerTestMsg.value = t('settings.apiKeyTestHint')
    return
  }
  providerTesting.value = true
  providerTestState.value = 'idle'
  providerTestMsg.value = ''
  try {
    const result = await testProvider({ provider: d.provider, baseUrl: endpoint, apiKey: String(d.apiKey || ''), model: d.model })
    providerTestState.value = result.ok ? 'ok' : 'err'
    providerTestMsg.value = result.ok
      ? t('settings.modelTestSuccess', { ms: result.latencyMs ?? 0 })
      : (result.error || t('settings.modelTestFailed'))
  } catch (e) {
    providerTestState.value = 'err'
    providerTestMsg.value = e instanceof Error ? e.message : String(e)
  } finally {
    providerTesting.value = false
  }
}
async function delInDialog() {
  const i = editIndex.value
  if (i < 0) return
  const m = models.value[i]
  if (!m) return
  const ok = await useUiStore().confirm({
    title: t('settings.deleteModelConfirm', { name: m.name || m.model }),
    danger: true,
    confirmText: t('common.delete'),
  })
  if (!ok) return
  delModel(i)
  closeEditDialog()
}

// MCP edits stay local until the server acknowledges the save.
const mcpEditIndex = ref(-1)
const mcpDraft = ref<McpDraft | null>(null)
const mcpErr = ref('')
const mcpTpOpen = ref(false)
type Check = { state: 'busy' | 'ok' | 'error'; text: string; tools?: string[] }
const checks = ref<Record<number, Check>>({})
const draftKey = -1
watch(mcpDraft, () => {
  mcpErr.value = ''
  delete checks.value[draftKey]
}, { deep: true, flush: 'sync' })

const mcpUrlPlaceholder = computed(() =>
  mcpDraft.value?.transport === 'stdio' ? 'npx -y @modelcontextprotocol/server-xxx' : 'https://example.com/mcp',
)

function openMcpDialog(i: number) {
  mcpEditIndex.value = i
  const cur = i >= 0 ? mcpServers.value[i] : undefined
  mcpDraft.value = cur
    ? { ...cur, headers: cur.headers.map((h) => ({ ...h })) }
    : { name: '', transport: 'streamable-http', url: '', enabled: true, headers: [] }
  mcpTpOpen.value = false
}
function closeMcpDialog() {
  if (saving.value) return
  mcpDraft.value = null
  mcpTpOpen.value = false
}
/** 校验对齐模型弹窗：名称为空时保存钮变红字提示，1.6s 后恢复 */
function validateMcp(d: McpDraft, index: number, savingDraft = false) {
  if (savingDraft && !d.name.trim()) return t('settings.nameRequired')
  if (savingDraft && mcpServers.value.some((s, i) => i !== index && s.name.trim() === d.name.trim()))
    return t('settings.mcpDuplicate')
  if (!d.url.trim()) return t('settings.mcpAddress')
  if (d.transport !== 'stdio') {
    try {
      const u = new URL(d.url.trim())
      if (!['http:', 'https:'].includes(u.protocol) || u.username || u.password) throw Error()
    } catch { return t('settings.mcpAddress') }
  }
  const original = mcpServers.value[index]
  const keys = new Set<string>()
  for (const h of d.headers) {
    if (!h.k.trim() && !h.v) continue
    const key = h.k.trim().toLowerCase()
    if (!/^[a-z0-9!#$%&'*+.^_|~-]+$/.test(key) || keys.has(key) || !h.v.trim() || /[\r\n]/.test(h.v))
      return t('settings.mcpHeaders')
    keys.add(key)
    if (original?.headers.some(old => old.v === h.v && old.v.includes('*')) &&
        (original.url !== d.url.trim() || original.transport !== d.transport ||
         !original.headers.some(old => old.k === h.k.trim() && old.v === h.v)))
      return t('settings.mcpReenter')
  }
  return ''
}

function packServer(d: McpDraft) {
  return {
    name: d.name.trim(), originalName: d.originalName, transport: d.transport,
    url: d.url.trim(), enabled: d.enabled,
    headers: Object.fromEntries(d.headers.filter(h => h.k.trim()).map(h => [h.k.trim(), h.v])),
  }
}

function endpoint(d: McpDraft) {
  if (d.transport === 'stdio') return d.url.split(' ')[0]
  try { return new URL(d.url).host } catch { return '—' }
}

async function checkMcp(d: McpDraft, key: number) {
  if (key === draftKey) mcpErr.value = ''
  const error = validateMcp(d, key < 0 ? mcpEditIndex.value : key)
  if (error) { checks.value[key] = {state:'error', text:error}; return }
  checks.value[key] = {state:'busy', text:t('settings.mcpTesting')}
  const pending = checks.value[key]
  try {
    const result = await testMcp(packServer(d))
    if (checks.value[key] !== pending) return
    if (result.ok) {
      checks.value[key] = {state:'ok', text:t('settings.mcpSuccess', {ms:result.latencyMs, n:result.count}), tools:result.tools}
    } else {
      const code = result.status === 401 || result.status === 403 ? 'auth' :
        result.status === 404 || result.status === 405 ? 'address' : result.code
      const prefix = result.status ? 'HTTP ' + result.status + ' · ' : ''
      checks.value[key] = {state:'error', text:prefix + t('settings.mcpFailure.' + code)}
    }
  } catch {
    if (checks.value[key] === pending) checks.value[key] = {state:'error',text:t('settings.mcpFailure.local')}
  }
}

async function commitServers(next: McpDraft[]) {
  if (!await persist({mcpServers:next.map(packServer)})) return false
  mcpServers.value = next.map((d,i) => ({
    ...d, name:d.name.trim(), originalName:d.name.trim(), url:d.url.trim(),
    headers:Object.entries(config.config?.mcpServers?.[i]?.headers ?? {}).map(([k,v]) => ({k,v})),
  }))
  return true
}

async function saveMcpDialog() {
  const d = mcpDraft.value
  if (!d || saving.value) return
  const i = mcpEditIndex.value
  mcpErr.value = validateMcp(d, i, true)
  if (mcpErr.value) return
  const next = [...mcpServers.value]
  const index = i < 0 ? next.length : i
  next[index] = d
  if (!await commitServers(next)) { mcpErr.value = t('settings.saveFailed'); return }
  const verified = checks.value[draftKey]
  if (verified?.state === 'ok') checks.value[index] = verified
  else delete checks.value[index]
  closeMcpDialog()
}

async function toggleMcp(i: number) {
  await commitServers(mcpServers.value.map((d,j) => i === j ? {...d, enabled:!d.enabled} : d))
}
async function delMcp(i: number) {
  const server = mcpServers.value[i]
  if (!server || !await useUiStore().confirm({
    title:t('settings.mcpRemove',{name:server.name}), danger:true, confirmText:t('common.delete'),
  })) return
  if (await commitServers(mcpServers.value.filter((_,j) => j !== i))) checks.value = {}
}

// ===== 工具开关 =====
function toolEnabled(name: string): boolean {
  return !disabledTools.value.includes(name)
}
function toggleTool(name: string, enabled: boolean) {
  if (enabled) disabledTools.value = disabledTools.value.filter((n) => n !== name)
  else if (!disabledTools.value.includes(name)) disabledTools.value.push(name)
  persist({ disabledTools: [...disabledTools.value] })
}
const toolGroups = computed(() => {
  const groups: { cat: string; label: string; tools: ToolInfo[] }[] = []
  const byCat = new Map<string, ToolInfo[]>()
  for (const tl of tools.value) {
    const cat = tl.category || 'other'
    const arr = byCat.get(cat)
    if (arr) arr.push(tl)
    else byCat.set(cat, [tl])
  }
  for (const [cat, arr] of byCat) {
    const key = CATEGORY_LABELS[cat]
    groups.push({ cat, label: key ? t(key) : cat, tools: arr })
  }
  return groups
})

// ===== D2 IDE 设置风：导航分组搜索 + 数量徽章 + 未保存指示 =====
const searchKw = ref('')
// ===== 个性 Tab：外观 / 视图 / 语言（纯本地偏好即时生效，localStorage 持久化，不依赖配置加载态） =====
const { activeTheme, setTheme, themes: themePacks } = useTheme()
const themeInstalled = (id: string) => Boolean(localStorage.getItem(`nanuk-theme-pack:${id}`) || localStorage.getItem('nanuk-theme') === id)
const visibleThemePacks = computed(() => themePacks.value.filter((p) => p.source === '内置' || themeInstalled(p.id)))
const themeScope = ref<'mine' | 'all'>('mine')
const themeMarket = ref<{ refresh: () => Promise<void>; loading: boolean }>()
const themeMarketQuery = ref('')
const themeMarketLoading = computed(() => Boolean(themeMarket.value?.loading))
const themeApplying = ref('')
function refreshThemeMarket() {
  void themeMarket.value?.refresh()
}
async function applyThemePack(pack: (typeof themePacks.value)[number]) {
  if (themeApplying.value) return
  themeApplying.value = pack.id
  try {
    await setTheme(pack.id, pack.source === '资源市场')
  } finally {
    themeApplying.value = ''
  }
}
const themeInstalledVersion = (id: string) => {
  try { return JSON.parse(localStorage.getItem(`nanuk-theme-pack:${id}`) || '{}').version || '' } catch { return '' }
}
const themeNeedsUpdate = (pack: { id: string; version?: string; source: string }) => {
  if (pack.source !== '资源市场' || !themeInstalled(pack.id)) return false
  const local = themeInstalledVersion(pack.id).split('.').map(Number)
  const remote = (pack.version || '0.0.0').split('.').map(Number)
  for (let i = 0; i < 3; i++) { if ((remote[i] || 0) !== (local[i] || 0)) return (remote[i] || 0) > (local[i] || 0) }
  return false
}
const { mode: sessionGroupMode, setMode: setSessionGroupMode } = useSessionGroupMode()
// 菜单分组与侧栏设置菜单共享（stores/settings.ts 的 NAV_GROUPS）
const metaOf = (id: TabId) => TABS.find((x) => x.id === id)!
const navGroups = computed(() => {
  const kw = searchKw.value.trim().toLowerCase()
  return NAV_GROUPS.map((grp) => ({
    ...grp,
    items: grp.items
      .filter((id) => {
        if (!kw) return true
        return t(metaOf(id).label).toLowerCase().includes(kw) || id.includes(kw)
      })
      .map((id) => ({
        id,
        icon: metaOf(id).icon,
        label: metaOf(id).label,
      })),
  })).filter((grp) => grp.items.length > 0)
})
const activeTabTitle = computed(() => {
  const tab = TABS.find((item) => item.id === activeTab.value)
  return tab ? t(tab.label) : ''
})
/** 搜索回车：跳到首个匹配 Tab */
function jumpSearch() {
  const first = navGroups.value[0]?.items[0]?.id
  if (first) activeTab.value = first
}

// ===== 通知 Tab：桌面通知偏好（localStorage 持久化，通知触发时现读现用） =====
const notifyPrefs = ref(loadNotifyPrefs())

// ===== 桌面宠物（config.pet 持久化 + 壳层 pet_cmd 即时应用；纯浏览器保存仍生效、窗口动作静默跳过）=====
interface PetCfg { enabled: boolean; size: 'small' | 'medium' | 'large'; opacity: number; bubble: boolean; character: string }
const PET_DEFAULT: PetCfg = { enabled: true, size: 'medium', opacity: 1, bubble: true, character: 'niumou' }
const petCfg = ref<PetCfg>({ ...PET_DEFAULT })

type TauriInvoke = (cmd: string, args?: Record<string, unknown>) => Promise<unknown>
type TauriWindow = {
  core?: { invoke?: TauriInvoke }
  invoke?: TauriInvoke
}
function tauriInvoke(): TauriInvoke | null {
  const w = window as unknown as { __TAURI__?: TauriWindow; __TAURI_INTERNALS__?: TauriWindow }
  const t = w.__TAURI__ ?? w.__TAURI_INTERNALS__
  const inv = t?.core?.invoke ?? t?.invoke
  return typeof inv === 'function' ? inv : null
}

async function applyPet() {
  try {
    await config.save({ pet: { ...petCfg.value } })
    if (isDesktopShell()) {
      const iv = tauriInvoke()
      if (iv) await iv('pet_cmd', { action: 'apply' })
    }
  } catch { /* 保存失败静默，下次改动重试 */ }
}
function setPet(patch: Partial<PetCfg>) {
  petCfg.value = { ...petCfg.value, ...patch }
  void applyPet()
}
async function setPetCharacter(character: string) {
  const pet = { ...petCfg.value, character }
  await config.save({ pet })
  petCfg.value = pet
}

/** 驻留档位（短=默认 WinRT 时长 / 长=加长 / 常驻=scenario reminder 到手动关闭） */
const NOTIFY_STAY_OPTIONS: { id: NotifyStay; label: string }[] = [
  { id: 'short', label: 'settings.stayShort' },
  { id: 'long', label: 'settings.stayLong' },
  { id: 'sticky', label: 'settings.staySticky' },
]
const stayOpen = ref(false)
function setNotifyEnabled(v: boolean) {
  notifyPrefs.value = { ...notifyPrefs.value, enabled: v }
  saveNotifyPrefs(notifyPrefs.value)
}
function setNotifyStay(stay: NotifyStay) {
  notifyPrefs.value = { ...notifyPrefs.value, stay }
  saveNotifyPrefs(notifyPrefs.value)
  stayOpen.value = false
}

// ===== 即时保存：改什么保存什么（无草稿、无整体保存按钮，反馈走底部轻提示） =====
const saving = ref(false)
const saveState = ref<'idle' | 'busy' | 'ok' | 'err'>('idle')
const saveMsg = ref('')
let flashTimer: number | undefined
function flash(text: string, ok: boolean) {
  saveState.value = ok ? 'ok' : 'err'
  saveMsg.value = text
  window.clearTimeout(flashTimer)
  flashTimer = window.setTimeout(() => {
    saveState.value = 'idle'
    saveMsg.value = ''
  }, 1800)
}

/** 持久化部分配置字段；成功后 store 回读同步顶栏模型选择 */
async function persist(patch: AppConfigPatch, okText = t('settings.saved')) {
  if (saving.value) return
  saving.value = true
  saveState.value = 'busy'
  saveMsg.value = t('settings.saving')
  try {
    const res = await config.save(patch)
    if (res.success) flash(okText, true)
    else flash(res.message || t('settings.saveFailed'), false)
    return res.success
  } catch {
    flash(t('settings.saveFailed'), false)
  } finally {
    saving.value = false
  }
}

function modelsPayload(): AppConfigPatch {
  return {
    defaultModel: defaultIndex.value >= 0 ? String(models.value[defaultIndex.value]?.name ?? '').trim() : '',
    // 各字段统一 String() 兜底，避免历史/新增对象缺字段时 trim 崩溃
    models: models.value.map((m) => ({
      name: String(m.name || '').trim(),
      provider: String(m.provider || '').trim(),
      type: m.type,
      model: String(m.model || '').trim(),
      baseUrl: String(m.baseUrl || '').trim(),
      apiKey: String(m.apiKey || '').trim(),
    })),
  }
}

/** 模型列表/默认模型变更后立即持久化（名称未填完时跳过，编辑子弹窗校验通过后才会保存） */
function persistModels() {
  if (models.value.some((m) => !String(m.name ?? '').trim())) return
  persist(modelsPayload())
}

/** 保存最大迭代数（独立动作）：后端钳制 1~1000，热重载后随重建 Agent 生效 */
async function saveMaxIter() {
  if (maxIterSaving.value || !maxIterDirty.value) return
  const n = Math.floor(Number(maxIter.value))
  if (!Number.isFinite(n) || n < 1 || n > 1000) {
    maxIterTip.value = t('settings.maxIterInvalid')
    maxIterTipOk.value = false
    return
  }
  maxIterSaving.value = true
  maxIterTip.value = ''
  try {
    const res = await config.save({ maxIterations: n })
    if (res.success) {
      maxIter.value = n
      maxIterSaved.value = n
      maxIterTip.value = t('settings.saved')
      maxIterTipOk.value = true
    } else {
      maxIterTip.value = res.message || t('settings.saveFailed')
      maxIterTipOk.value = false
    }
  } catch (e) {
    maxIterTip.value = e instanceof Error ? e.message : String(e)
    maxIterTipOk.value = false
  } finally {
    maxIterSaving.value = false
  }
}

/** 保存派生工作区存储位置（独立动作）：后端写配置并全量迁移已有派生工作区 */
async function saveDerivedDir() {
  if (derivedSaving.value || !derivedDirty.value) return
  derivedSaving.value = true
  derivedTip.value = ''
  try {
    const res = await config.save({ derivedWorkspaceDir: derivedDir.value.trim() || null })
    if (res.success) {
      derivedDirSaved.value = derivedDir.value.trim()
      const failed = res.failed ?? 0
      const migrated = res.migrated ?? 0
      derivedTip.value = failed > 0
        ? t('settings.derivedMigratePartial', { m: migrated, f: failed })
        : migrated > 0 ? t('settings.derivedMigrated', { m: migrated }) : t('settings.saved')
      derivedTipOk.value = failed === 0
    } else {
      derivedTip.value = res.message || t('settings.saveFailed')
      derivedTipOk.value = false
    }
  } catch (e) {
    derivedTip.value = e instanceof Error ? e.message : String(e)
    derivedTipOk.value = false
  } finally {
    derivedSaving.value = false
  }
}

/** 恢复默认位置：清空输入并立即保存（后端把旧自定义根下的工作区迁回默认根） */
async function resetDerivedDir() {
  if (derivedSaving.value) return
  derivedDir.value = ''
  await saveDerivedDir()
}

// ===== 全局监听：Esc 分层关闭 / 点击下拉外部收起 =====
function onDocKey(e: KeyboardEvent) {
  if (e.key !== 'Escape') return
  const ui = useUiStore()
  if (ui.confirmOpen) return // 站内确认框打开时 Esc 归确认框（取消确认，不连退设置）
  if (mcpDraft.value) {
    closeMcpDialog()
    return
  }
  if (editDraft.value) {
    closeEditDialog()
    return
  }
  settings.close() // Esc 退出设置模式返回会话（子弹窗已在上层分支优先关闭）
}
function onDocClick(e: MouseEvent) {
  if (!(e.target as HTMLElement | null)?.closest('.custom-select')) {
    providerOpen.value = false
    mcpTpOpen.value = false
    stayOpen.value = false
  }
}
onMounted(() => {
  document.addEventListener('keydown', onDocKey)
  document.addEventListener('click', onDocClick)
})
onUnmounted(() => {
  document.removeEventListener('keydown', onDocKey)
  document.removeEventListener('click', onDocClick)
  window.clearTimeout(flashTimer)
  window.clearTimeout(errTimer)
})
</script>

<template>
  <section v-if="settings.open" class="settings-view">
    <div class="settings-view-head">
      <h4 class="settings-page-title">{{ activeTabTitle }}</h4>
      <div class="set-search">
        <GIcon name="search" />
        <input
          v-model="searchKw"
          :placeholder="t('settings.searchPlaceholder')"
          spellcheck="false"
          @keydown.enter.prevent="jumpSearch"
        />
        <span class="set-search-kb">⌘K</span>
      </div>
    </div>
    <div class="settings-main">
      <div class="settings-content">
           <div class="settings-body">
             <Transition name="settings-tab" mode="out-in">
             <div class="settings-tab-content" :key="activeTab">
            <!-- 关于 Tab：品牌信息 + 版本徽章（纯静态，置于链首优先于加载/错误态） -->
            <template v-if="activeTab === 'about'">
              <div class="about-hero">
                <div class="about-logo">
                  <!-- 品牌 logo：北极熊（四角圆角版，与桌面 ICO/欢迎页同源） -->
                  <img src="/brand-512.png" alt="Nanuk" draggable="false" />
                </div>
                <div class="about-name-row">
                  <span class="about-name">Nanuk</span>
                  <span class="about-ver">v{{ APP_VERSION }}</span>
                </div>
                <div class="about-slogan">{{ t('switcher.brandSlogan') }}</div>
                <p class="about-desc">{{ t('settings.aboutDesc') }}</p>
              </div>
              <!-- 更新条：紧凑胶囊（对照板 v1 拍板 D）——绿 tag 图标 + 状态一行 + 动作按钮；
                   发布说明进悬停 title；下载中进度细条压胶囊底边。仅桌面壳渲染 -->
              <div v-if="updSupported" class="au-slim" :class="{ 'st-err': upd.phase === 'error' }" :title="upd.phase === 'available' && upd.meta?.notes ? upd.meta.notes : undefined">
                <span class="au-slim-tag" :class="{ idle: upd.phase !== 'available' && upd.phase !== 'downloading' }">
                  <GIcon :name="upd.phase === 'available' || upd.phase === 'downloading' ? 'download' : 'check'" />
                </span>
                <span class="au-slim-txt">
                  <template v-if="upd.phase === 'available'"><b>v{{ upd.meta?.version }}</b> 可用 · 下载后自动安装并重启</template>
                  <template v-else-if="upd.phase === 'downloading'">正在下载更新… {{ upd.pct !== null ? upd.pct + '%' : '' }}</template>
                  <template v-else-if="upd.phase === 'checking'">{{ t('settings.updateChecking') }}</template>
                  <template v-else-if="upd.phase === 'error'">{{ upd.err || t('settings.updateCheckFail') }}</template>
                  <template v-else>{{ t('settings.updateLatest') }}</template>
                </span>
                <button
                  v-if="upd.phase === 'available'"
                  class="au-btn primary"
                  :disabled="upd.busy"
                  @click="onInstallUpdate"
                >{{ upd.busy ? t('settings.updateInstalling') : t('settings.updateInstall') }}</button>
                <button v-else class="au-btn" :disabled="upd.busy" @click="onCheckUpdate">
                  {{ upd.busy ? t('settings.updateCheckingBtn') : t('settings.updateCheck') }}
                </button>
                <div v-if="upd.phase === 'downloading' && upd.pct !== null" class="au-slim-bar">
                  <div class="au-slim-bar-fill" :style="{ width: upd.pct + '%' }"></div>
                </div>
              </div>
              <div class="about-foot">{{ t('settings.aboutCopyright') }}</div>
            </template>

            <!-- 个性 Tab：外观 / 视图 / 语言（纯本地偏好，更改即时生效，不依赖配置加载态） -->
            <!-- 通知 Tab：桌面通知开关 + 驻留档位（localStorage 即时持久化，同个性页口径） -->
            <template v-else-if="activeTab === 'notify'">
              <div class="pref-card">
                <div class="pref-info">
                  <span class="pref-title"><GIcon name="bell" />{{ t('settings.notifyEnable') }}</span>
                  <span class="pref-desc">{{ t('settings.notifyEnableDesc') }}</span>
                </div>
                <label class="toggle-switch">
                  <input type="checkbox" :checked="notifyPrefs.enabled" tabindex="-1" @change="setNotifyEnabled(($event.target as HTMLInputElement).checked)" />
                  <span class="toggle-slider"></span>
                </label>
              </div>
              <div class="pref-card" :class="{ off: !notifyPrefs.enabled }">
                <div class="pref-info">
                  <span class="pref-title"><GIcon name="clock" />{{ t('settings.notifyStay') }}</span>
                  <span class="pref-desc">{{ t('settings.notifyStayDesc') }}</span>
                </div>
                <div class="custom-select notify-stay-select" :class="{ open: stayOpen }">
                  <div class="custom-select-trigger" @click="stayOpen = !stayOpen">
                    <span class="trigger-text">{{ t(NOTIFY_STAY_OPTIONS.find((o) => o.id === notifyPrefs.stay)?.label || 'settings.stayShort') }}</span>
                    <GIcon name="chevron-down" class="trigger-arrow" />
                  </div>
                  <div class="custom-select-dropdown">
                    <div
                      v-for="opt in NOTIFY_STAY_OPTIONS"
                      :key="opt.id"
                      class="custom-option"
                      :class="{ active: notifyPrefs.stay === opt.id }"
                      @click="setNotifyStay(opt.id)"
                    >
                      <span class="option-text">{{ t(opt.label) }}</span>
                      <GIcon name="check" class="check-icon" />
                    </div>
                  </div>
                </div>
              </div>
            </template>

            <!-- 宠物 Tab：桌面悬浮宠物（config.pet 持久化，壳层 pet_cmd 即时应用窗口属性） -->
            <template v-else-if="activeTab === 'pet'">
              <div class="pref-card">
                <div class="pref-info">
                  <span class="pref-title"><GIcon name="paw-print" />{{ t('settings.petEnable') }}</span>
                  <span class="pref-desc">{{ t('settings.petEnableDesc') }}</span>
                </div>
                <label class="toggle-switch">
                  <input type="checkbox" :checked="petCfg.enabled" tabindex="-1" @change="setPet({ enabled: ($event.target as HTMLInputElement).checked })" />
                  <span class="toggle-slider"></span>
                </label>
              </div>
              <div class="pref-card" :class="{ off: !petCfg.enabled }">
                <div class="pref-info">
                  <span class="pref-title"><GIcon name="chat" />{{ t('settings.petBubble') }}</span>
                  <span class="pref-desc">{{ t('settings.petBubbleDesc') }}</span>
                </div>
                <label class="toggle-switch">
                  <input type="checkbox" :checked="petCfg.bubble" tabindex="-1" @change="setPet({ bubble: ($event.target as HTMLInputElement).checked })" />
                  <span class="toggle-slider"></span>
                </label>
              </div>
              <PetLibrary :active="petCfg.character" :activate="setPetCharacter" />
            </template>

            <template v-else-if="activeTab === 'personalize'">
              <!-- 会话列表分组模式：通用=时间线（现状）；编码=按工作空间归堆（侧栏实时切换） -->
              <div class="pref-card">
                <div class="pref-info">
                  <span class="pref-title"><GIcon name="list" />{{ t('settings.sessionMode') }}</span>
                  <span class="pref-desc">{{ t('settings.sessionModeDesc') }}</span>
                </div>
                <div class="med-seg pref-seg">
                  <button type="button" :class="{ on: sessionGroupMode === 'time' }" @click="setSessionGroupMode('time')">{{ t('settings.modeGeneral') }}</button>
                  <button type="button" :class="{ on: sessionGroupMode === 'workspace' }" @click="setSessionGroupMode('workspace')">{{ t('settings.modeCoding') }}</button>
                </div>
              </div>
              <div class="pref-card">
                <div class="pref-info">
                  <span class="pref-title"><i class="fas fa-language"></i>{{ t('settings.language') }}</span>
                  <span class="pref-desc">{{ t('settings.languageDesc') }}</span>
                </div>
                <div class="med-seg pref-seg">
                  <button type="button" :class="{ on: locale === 'zh-CN' }" @click="setLocale('zh-CN')">中文</button>
                  <button type="button" :class="{ on: locale === 'en' }" @click="setLocale('en')">English</button>
                </div>
              </div>
              <div class="appearance-page">
                <div class="appearance-toolbar">
                  <nav class="appearance-tabs" aria-label="主题分类">
                     <button type="button" :class="{ active: themeScope === 'mine' }" @click="themeScope = 'mine'">我的</button>
                     <button type="button" :class="{ active: themeScope === 'all' }" @click="themeScope = 'all'">市场</button>
                  </nav>
                  <div v-if="themeScope === 'all'" class="appearance-market-controls">
                    <input v-model="themeMarketQuery" type="search" placeholder="搜索主题名称或描述" aria-label="搜索主题" />
                    <button type="button" class="appearance-refresh" :disabled="themeMarketLoading" title="刷新主题市场" aria-label="刷新主题市场" @click="refreshThemeMarket">
                      <GIcon name="refresh" :spin="themeMarketLoading" />
                    </button>
                   </div>
                 </div>
                <ThemeMarketPanel v-if="themeScope === 'all'" ref="themeMarket" :hide-toolbar="true" :query="themeMarketQuery" @update:query="themeMarketQuery = $event" />
                <div v-else class="theme-pack-list" role="radiogroup" aria-label="我的主题">
                  <article v-for="(pack, index) in visibleThemePacks" :key="pack.id" class="theme-pack-card" :class="{ on: activeTheme === pack.id, applying: themeApplying === pack.id }" :style="{ '--card-index': index }">
                    <div class="theme-pack-preview"><img :src="pack.previewUrl || `/themes/${pack.id}/preview.png`" :alt="pack.name" loading="lazy"></div>
                    <div class="theme-pack-meta"><div><h3>{{ pack.name }}</h3><small>{{ pack.source }} · v{{ pack.version || '1.0.0' }}</small></div><b v-if="activeTheme === pack.id" class="theme-active">已启用</b></div>
                    <button type="button" class="theme-pack-action" :disabled="Boolean(themeApplying)" :aria-busy="themeApplying === pack.id" @click="applyThemePack(pack)">{{ themeApplying === pack.id ? '应用中…' : (activeTheme === pack.id && !themeNeedsUpdate(pack) ? '已启用' : (themeNeedsUpdate(pack) ? '更新并启用' : (pack.source === '资源市场' && !themeInstalled(pack.id) ? '下载并启用' : '启用'))) }}</button>
                  </article>
                </div>
              </div>            </template>

            <div v-else-if="loading" class="set-empty"><i class="fas fa-sliders-h"></i><span>{{ t('settings.loading') }}</span></div>
            <div v-else-if="loadError" class="set-empty">
              <GIcon name="circle-alert" /><span>{{ t('settings.loadFailed') }}</span>
            </div>

            <!-- 模型 Tab：双列卡片网格（与工具 Tab 同规格） -->
            <template v-else-if="activeTab === 'models'">
              <div class="models-toolbar">
                <div class="models-search"><GIcon name="search" /><input v-model="modelQuery" type="search" :placeholder="t('settings.modelsSearch')" /></div>
                <select v-model="modelProviderFilter" class="models-filter" :aria-label="t('settings.modelsFilter')">
                  <option value="all">{{ t('settings.modelsAllProviders') }}</option>
                  <option v-for="pid in modelProviderOptions" :key="pid" :value="pid">{{ providerLabel(pid) }}</option>
                </select>
                <button class="mc-btn primary models-add" type="button" @click="openEditDialog(-1)"><GIcon name="plus" /> {{ t('settings.addModel') }}</button>
              </div>
              <div class="model-grid">
                <div
                  v-for="entry in visibleModels" :key="entry.index" class="model-card" :class="{ 'is-default': entry.index === defaultIndex }"
                  :title="t('settings.clickToEdit')" @click="openEditDialog(entry.index)"
                >
                  <div class="mc-head">
                    <span class="mc-provider">
                      <span class="dot" :class="dotClass(entry.model.provider)">{{ dotLetter(entry.model) }}</span>{{ providerLabel(entry.model.provider) }}
                    </span>
                    <span v-if="entry.index === defaultIndex" class="mc-badge-default">{{ t('settings.defaultBadge') }}</span>
                  </div>
                  <div class="mc-model-id">{{ entry.model.model || t('settings.noModelSet') }}</div>
                  <div class="mc-name">{{ entry.model.name || t('settings.unnamed') }}</div>
                  <div class="mc-endpoint" :title="modelEndpoint(entry.model)"><i class="fas fa-link"></i>{{ modelEndpoint(entry.model) }}</div>
                  <div class="mc-meta">
                    <span class="mc-tag">{{ typeLabel(entry.model.type) }}</span>
                    <span class="mc-tag" :class="{ warn: modelStatus(entry.model) !== 'ready' }"><span class="status-dot" :class="modelStatus(entry.model)"></span>{{ modelStatusText(entry.model) }}</span>
                  </div>
                  <div class="mc-actions" @click.stop>
                    <button class="mc-btn primary" @click="openEditDialog(entry.index)">{{ t('settings.edit') }}</button>
                    <button v-if="entry.index !== defaultIndex" class="mc-btn ghost" @click="setDefaultModel(entry.index)">{{ t('settings.setDefault') }}</button>
                    <button class="mc-btn ghost danger" @click="delModel(entry.index)">{{ t('common.delete') }}</button>
                  </div>
                </div>
                <div v-if="!visibleModels.length" class="models-empty">{{ modelQuery || modelProviderFilter !== 'all' ? t('settings.modelsNoMatch') : t('settings.noModels') }}</div>
                <div v-else class="model-card add-card" :title="t('settings.addModel')" @click="openEditDialog(-1)">
                  <span class="plus"><GIcon name="plus" /></span>
                  <p>{{ t('settings.addModel') }}</p>
                </div>
              </div>
            </template>

            <template v-else-if="activeTab === 'mcp'">
              <div class="mcp-bar">
                <span>{{ t('settings.mcpIntro') }}</span>
                <button class="mc-btn primary" :disabled="saving" @click="openMcpDialog(-1)"><GIcon name="plus" /> {{ t('settings.addMcp') }}</button>
              </div>
              <div v-if="!mcpServers.length" class="mcp-empty">{{ t('settings.noMcp') }}</div>
              <div v-for="(s, i) in mcpServers" :key="i" class="mcp-entry">
                <div class="mcp-line">
                  <div class="mcp-info">
                    <b>{{ s.name || t('settings.mcpFallbackName') }}</b>
                    <div>{{ s.transport }} · {{ endpoint(s) }}</div>
                  </div>
                  <div class="mcp-actions">
                    <button class="mc-btn" :disabled="saving || s.transport !== 'streamable-http' || checks[i]?.state === 'busy'" @click="checkMcp(s,i)">{{ t('settings.mcpTest') }}</button>
                    <button class="mc-btn ghost" :disabled="saving" @click="openMcpDialog(i)">{{ t('settings.edit') }}</button>
                    <button class="mc-btn ghost danger" :disabled="saving" :aria-label="t('common.delete')" :title="t('common.delete')" @click="delMcp(i)"><GIcon name="x" /></button>
                    <label class="toggle-switch" :title="s.enabled ? t('settings.disableTip') : t('settings.enableTip')">
                      <input type="checkbox" :aria-label="s.name" :checked="s.enabled" :disabled="saving" @click.prevent="toggleMcp(i)" />
                      <span class="toggle-slider"></span>
                    </label>
                  </div>
                </div>
                <div v-if="checks[i]" class="mcp-status" :class="checks[i]?.state" role="status">
                  {{ checks[i]?.text }}
                  <details v-if="checks[i]?.tools?.length"><summary>{{ t('settings.mcpTools') }}</summary>{{ checks[i]?.tools?.join(' · ') }}</details>
                </div>
                <div v-else-if="s.transport !== 'streamable-http'" class="mcp-status">{{ t('settings.mcpFailure.unsupported') }}</div>
              </div>
            </template>

            <!-- 系统 Tab：派生工作区存储位置 + AGENT.md 预览/编辑双模式 -->
            <template v-else-if="activeTab === 'app'">
              <!-- 派生工作区存储位置：独立保存动作，保存后后端立即全量迁移已有派生工作区 -->
              <div class="sys-derived">
                <div class="sys-derived-head">
                  <span class="sys-derived-title"><i class="fas fa-folder-tree"></i>{{ t('settings.appDerivedTitle') }}</span>
                  <span class="sys-derived-actions">
                    <button v-if="derivedDirSaved" class="sys-derived-reset" :disabled="derivedSaving" @click="resetDerivedDir">
                      <i class="fas fa-rotate-left"></i> {{ t('settings.appDerivedReset') }}
                    </button>
                    <button class="sys-derived-save" :disabled="derivedSaving || !derivedDirty" @click="saveDerivedDir">
                      <i class="fas" :class="derivedSaving ? 'fa-circle-notch fa-spin' : 'fa-check'"></i>
                      {{ derivedSaving ? t('settings.derivedSaving') : t('settings.appDerivedSave') }}
                    </button>
                  </span>
                </div>
                <input
                  v-model="derivedDir"
                  class="sys-derived-input"
                  :placeholder="t('settings.appDerivedPlaceholder', { dir: defaultDerivedDir })"
                  spellcheck="false"
                  @keydown.enter="saveDerivedDir"
                />
                <div class="sys-derived-hint">{{ t('settings.appDerivedHint') }}</div>
                <div v-if="derivedTip" class="sys-derived-tip" :class="{ err: !derivedTipOk }">{{ derivedTip }}</div>
              </div>
              <!-- 最大迭代数：ReAct 循环上限，独立保存（后端钳制 1~1000，热重载生效） -->
              <div class="sys-derived">
                <div class="sys-derived-head">
                  <span class="sys-derived-title"><i class="fas fa-list-ol"></i>{{ t('settings.maxIterTitle') }}</span>
                  <span class="sys-derived-actions">
                    <button class="sys-derived-save" :disabled="maxIterSaving || !maxIterDirty" @click="saveMaxIter">
                      <i class="fas" :class="maxIterSaving ? 'fa-circle-notch fa-spin' : 'fa-check'"></i>
                      {{ maxIterSaving ? t('settings.derivedSaving') : t('settings.appDerivedSave') }}
                    </button>
                  </span>
                </div>
                <input
                  v-model.number="maxIter"
                  type="number"
                  min="1"
                  max="1000"
                  class="sys-derived-input sys-maxiter-input"
                  spellcheck="false"
                  @keydown.enter="saveMaxIter"
                />
                <div class="sys-derived-hint">{{ t('settings.maxIterHint') }}</div>
                <div v-if="maxIterTip" class="sys-derived-tip" :class="{ err: !maxIterTipOk }">{{ maxIterTip }}</div>
              </div>
              <!-- 历史压缩（路径①滞回摘要压缩）：头部右侧开关即改即存；预算（留空=自动 窗口÷2）失焦即存 -->
              <div class="sys-derived">
                <div class="sys-derived-head">
                  <span class="sys-derived-title"><i class="fas fa-compress"></i>{{ t('settings.sysCompactTitle') }}</span>
                  <label class="toggle-switch">
                    <input v-model="compactOn" type="checkbox" tabindex="-1" @change="toggleCompact" />
                    <span class="toggle-slider"></span>
                  </label>
                </div>
                <div class="sys-compact-budget">
                  <div class="sys-compact-cell">
                    <span class="sys-compact-budget-label">{{ t('settings.sysCompactBudget') }}</span>
                    <input
                      v-model="compactBudget"
                      type="number"
                      min="4"
                      max="2000"
                      class="sys-derived-input sys-compact-input"
                      spellcheck="false"
                      @change="saveBudget"
                      @keydown.enter="($event) => ($event.target as HTMLInputElement).blur()"
                    />
                  </div>
                  <div class="sys-compact-cell">
                    <span class="sys-compact-budget-label">{{ t('settings.sysCompactTrigger') }}</span>
                    <input
                      v-model="compactTrigger"
                      type="number"
                      min="50"
                      max="95"
                      class="sys-derived-input sys-compact-sm"
                      spellcheck="false"
                      @change="saveTrigger"
                      @keydown.enter="($event) => ($event.target as HTMLInputElement).blur()"
                    />
                  </div>
                </div>
                <div class="sys-derived-hint">{{ t('settings.sysCompactHint') }}</div>
                <div v-if="compactTip" class="sys-derived-tip" :class="{ err: !compactTipOk }">{{ compactTip }}</div>
              </div>
              <div class="app-md-hint">
                <GIcon name="circle-info" />
                <span>{{ t('settings.appHint') }}<code>~/.nanuk/AGENT.md</code></span>
                <span v-if="!agentMdExists" class="app-md-tag">{{ t('settings.appDefaultTag') }}</span>
                <span v-if="agentMdTip" class="app-md-tip">{{ agentMdTip }}</span>
                <span class="spring"></span>
                <button v-if="!agentMdEditing" class="sf-btn" @click="startEditAgentMd">
                  <GIcon name="pen" /> {{ t('settings.appEdit') }}
                </button>
                <template v-else>
                  <button class="sf-btn" :disabled="agentMdSaving" @click="cancelAgentMdEdit">{{ t('settings.appCancel') }}</button>
                  <button class="sf-btn primary" :disabled="agentMdSaving" @click="saveAgentMdNow()">{{ t('settings.appSave') }}</button>
                </template>
              </div>
              <!-- 预览模式 -->
              <div v-if="!agentMdEditing" class="app-md-preview" v-html="agentMdPreviewHtml"></div>
              <!-- 编辑模式 -->
              <textarea v-else v-model="agentMd" class="app-md-editor" spellcheck="false"></textarea>
            </template>

            <!-- 技能 Tab：原侧栏整栏视图迁入（自带页头/分段/搜索/详情二级页，挂载即拉数据） -->
            <template v-else-if="activeTab === 'skills'">
              <SkillsView />
            </template>

            <!-- 记忆 Tab：原侧栏整栏视图迁入（列表/图谱凹槽分段切换，自带页头） -->
            <template v-else-if="activeTab === 'memory'">
              <MemoryView />
            </template>

            <!-- 归档 Tab：已归档项目/会话的恢复入口（自带页头，挂载即拉数据） -->
            <template v-else-if="activeTab === 'archive'">
              <ArchiveView />
            </template>

            <!-- 插件管理 Tab：内置模块运行时装卸（不重启，plugin-spec-v0） -->
            <template v-else-if="activeTab === 'plugins'">
              <PluginManager />
            </template>

            <!-- 用量 Tab：token 消耗总览/趋势/明细（阶段监控数据源） -->
            <template v-else-if="activeTab === 'usage'">
              <UsageView />
            </template>

            <!-- 工具 Tab：双列卡片网格，整卡可点切换 -->
            <template v-else>
              <div v-if="!toolGroups.length" class="set-empty">
                <GIcon name="wrench" /><span>{{ t('settings.noTools') }}</span>
              </div>
              <template v-else>
                <div v-for="g in toolGroups" :key="g.cat" class="tool-cat">
                  <div class="tool-cat-head">{{ g.label }} · {{ g.tools.length }}</div>
                  <div class="tool-grid">
                    <div
                      v-for="tl in g.tools" :key="tl.name"
                      class="tool-card" :class="{ off: !toolEnabled(tl.name) }"
                      :title="toolEnabled(tl.name) ? t('settings.disableTip') : t('settings.enableTip')"
                      @click="toggleTool(tl.name, !toolEnabled(tl.name))"
                    >
                      <span class="tool-ic">{{ TOOL_ICONS[tl.name] ?? 'TL' }}</span>
                      <span class="tool-txt">
                        <span class="tool-name">
                          {{ tl.name }}
                          <span v-if="!toolEnabled(tl.name)" class="tool-off-tag">{{ t('settings.disabled') }}</span>
                        </span>
                        <span class="tool-desc">{{ tl.description }}</span>
                      </span>
                      <label class="toggle-switch" @click.stop.prevent>
                        <input type="checkbox" :checked="toolEnabled(tl.name)" tabindex="-1" @click.stop.prevent />
                        <span class="toggle-slider"></span>
                      </label>
                    </div>
                  </div>
                </div>
                <div class="tool-note"><GIcon name="circle-info" /><span><strong>{{ t('settings.toolsTipLabel') }}</strong>{{ t('settings.toolsTipBody') }}</span></div>
              </template>
             </template>
             </div>
             </Transition>
           </div>
         </div>
      <!-- 即时保存反馈：底部居中轻提示（改什么保存什么，无整体保存按钮） -->
      <transition name="toast">
        <div v-if="saveMsg" class="save-toast" :class="saveState">
          <i class="fas" :class="saveState === 'busy' ? 'fa-circle-notch fa-spin' : saveState === 'ok' ? 'fa-check' : 'fa-triangle-exclamation'"></i>
          <span>{{ saveMsg }}</span>
        </div>
      </transition>
    </div>

    <!-- 模型编辑子弹窗（叠于设置弹窗之上） -->
    <div v-if="editDraft" class="model-edit-overlay open" @click.self="closeEditDialog">
      <div class="model-edit-dialog model-config-dialog">
        <div class="med-head">
          <h4>
            <i class="fas" :class="editIndex < 0 ? 'fa-plus' : 'fa-pen'"></i>
            {{ editIndex < 0 ? t('settings.addModel') : t('settings.editModel') }}
          </h4>
          <button class="med-close" :title="t('common.close')" @click="closeEditDialog"><GIcon name="x" /></button>
        </div>
        <div class="med-body">
          <div class="med-section-head"><strong>{{ t('settings.modelBasics') }}</strong><span>{{ t('settings.modelBasicsHint') }}</span></div>
          <div class="med-row">
            <div class="med-field">
              <label>{{ t('settings.nameLabel') }}</label>
              <input v-model="editDraft.name" :placeholder="t('settings.nameCustom')" />
            </div>
            <div class="med-field">
              <label>{{ t('settings.serviceType') }}</label>
              <div class="med-seg">
                <button
                  v-for="mt in MODEL_TYPES" :key="mt.id" type="button"
                  :class="{ on: editDraft.type === mt.id }"
                  :disabled="allowedTypes ? !allowedTypes.includes(mt.id) : false"
                  @click="editDraft.type = mt.id"
                >
                  {{ t(mt.label) }}
                </button>
              </div>
            </div>
          </div>
          <div class="med-section-head"><strong>{{ t('settings.modelConnection') }}</strong><span>{{ providerCustom ? t('settings.customModelHint') : t('settings.modelConnectionHint') }}</span></div>
          <div class="med-row">
            <div class="med-field">
              <label>{{ t('settings.provider') }}</label>
              <div class="custom-select" :class="{ open: providerOpen }">
                <div class="custom-select-trigger" @click="providerOpen = !providerOpen">
                  <span class="trigger-text">{{ providerLabel(editDraft.provider) }}</span>
                  <GIcon name="chevron-down" class="trigger-arrow" />
                </div>
                <div class="custom-select-dropdown">
                  <div
                    v-for="pid in providerIds" :key="pid" class="custom-option"
                    :class="{ active: editDraft.provider === pid }" @click="selectProvider(pid)"
                  >
                    <span class="option-text">{{ providerLabel(pid) }}</span>
                    <GIcon name="check" class="check-icon" />
                  </div>
                  <div class="custom-option med-option-custom" :class="{ active: editDraft.provider === 'custom' }" @click="selectProvider('custom')">
                    <span class="option-text"><GIcon name="pen" /> {{ t('settings.providerCustom') }}</span>
                    <GIcon name="check" class="check-icon" />
                  </div>
                </div>
              </div>
            </div>
            <div class="med-field">
              <label>{{ t('settings.modelId') }}</label>
              <div v-if="modelCustom || !modelOptions.length" class="custom-select med-provider-row">
                <input
                  v-model="editDraft.model" class="med-provider-input mono"
                  :placeholder="t('settings.modelIdPlaceholder')" @click.stop
                />
                <button v-if="modelOptions.length" type="button" class="med-provider-swap" @click="modelCustom = false">
                  <i class="fas fa-list"></i> {{ t('settings.modelPick') }}
                </button>
              </div>
              <div v-else class="custom-select" :class="{ open: modelOpen }">
                <div class="custom-select-trigger" @click="modelOpen = !modelOpen">
                  <span class="trigger-text mono">{{ editDraft.model || t('settings.modelIdPlaceholder') }}</span>
                  <GIcon name="chevron-down" class="trigger-arrow" />
                </div>
                <div class="custom-select-dropdown">
                  <div
                    v-for="v in modelOptions" :key="v" class="custom-option"
                    :class="{ active: editDraft.model === v }" @click="selectModel(v)"
                  >
                    <span class="option-text mono">{{ v }}</span>
                    <GIcon name="check" class="check-icon" />
                  </div>
                  <div class="custom-option med-option-custom" :class="{ active: false }" @click="modelCustom = true">
                    <span class="option-text"><GIcon name="pen" /> {{ t('settings.modelCustom') }}</span>
                  </div>
                </div>
              </div>
            </div>
          </div>
          <div v-if="providerCustom" class="med-field">
            <label>Base URL<span class="hint">{{ t('settings.baseUrlHint') }}</span></label>
            <input v-model="editDraft.baseUrl" class="mono" :placeholder="t('settings.baseUrlPlaceholder')" />
          </div>
          <div v-else class="med-baseurl-note">
            <i class="fas fa-cog"></i> {{ t('settings.baseUrlNote') }}
            <span v-if="editDraft.baseUrl || presetBaseUrl" class="mono">{{ editDraft.baseUrl || presetBaseUrl }}</span>
          </div>
          <div class="med-section-head"><strong>{{ t('settings.modelCredentials') }}</strong></div>
          <div class="med-field">
            <label>API Key<span class="hint">{{ t('settings.apiKeyHint') }}</span></label>
            <div class="med-key-wrap">
              <input
                v-model="editDraft.apiKey" class="mono" :type="dlgKeyVisible ? 'text' : 'password'"
                :placeholder="t('settings.apiKeyPlaceholder')"
              />
              <button type="button" class="med-key-toggle" @click="dlgKeyVisible = !dlgKeyVisible">
                {{ dlgKeyVisible ? t('settings.hide') : t('settings.show') }}
              </button>
            </div>
          </div>
          <div class="med-test-row">
            <button type="button" class="mc-btn ghost med-test" :disabled="providerTesting" @click="testCurrentProvider">
              <i class="fas" :class="providerTesting ? 'fa-circle-notch fa-spin' : 'fa-plug'"></i>
              {{ providerTesting ? t('settings.modelTesting') : t('settings.modelTest') }}
            </button>
            <span v-if="providerTestMsg" class="med-test-result" :class="providerTestState">{{ providerTestMsg }}</span>
          </div>
          <div v-if="dlgErrorText" class="med-error" role="alert">{{ dlgErrorText }}</div>
        </div>
        <div class="med-foot">
          <button v-if="editIndex >= 0" type="button" class="mc-btn ghost danger med-del" @click="delInDialog">{{ t('common.delete') }}</button>
          <button type="button" class="mc-btn ghost" @click="closeEditDialog">{{ t('common.cancel') }}</button>
          <button type="button" class="mc-btn primary med-save" :class="{ err: dlgErr }" @click="saveEditDialog">
            {{ dlgSaveText }}
          </button>
        </div>
      </div>
    </div>

    <!-- MCP 编辑子弹窗（叠于设置弹窗之上，与模型编辑同规格三段式） -->
    <div v-if="mcpDraft" class="model-edit-overlay open" @click.self="closeMcpDialog">
      <div class="model-edit-dialog mcp-dialog" role="dialog" aria-modal="true" aria-labelledby="mcp-title">
        <div class="med-head">
          <h4 id="mcp-title">
            {{ t(mcpEditIndex < 0 ? 'settings.addMcp' : 'settings.mcpEdit') }}
          </h4>
          <button class="med-close" :title="t('common.close')" @click="closeMcpDialog"><GIcon name="x" /></button>
        </div>
        <div class="med-body" :inert="saving">
          <div class="med-row">
            <div class="med-field">
              <label for="mcp-name">{{ t('settings.nameLabel') }}</label>
              <input id="mcp-name" v-model="mcpDraft.name" :placeholder="t('settings.namePlaceholder')" />
            </div>
            <div class="med-field">
              <label>{{ t('settings.transport') }}</label>
              <div class="custom-select" :class="{ open: mcpTpOpen }">
                <div class="custom-select-trigger" @click="mcpTpOpen = !mcpTpOpen">
                  <span class="trigger-text">{{ mcpDraft.transport }}</span>
                  <GIcon name="chevron-down" class="trigger-arrow" />
                </div>
                <div class="custom-select-dropdown">
                  <div
                    v-for="tr in TRANSPORTS" :key="tr" class="custom-option"
                    :class="{ active: mcpDraft.transport === tr }" @click="mcpDraft.transport = tr; mcpTpOpen = false"
                  >
                    <span class="option-text mono">{{ tr }}</span>
                    <GIcon name="check" class="check-icon" />
                  </div>
                </div>
              </div>
            </div>
          </div>
          <div class="med-field">
            <label for="mcp-url">{{ t(mcpDraft.transport === 'stdio' ? 'settings.stdioHint' : 'settings.urlLabel') }}</label>
            <input id="mcp-url" v-model="mcpDraft.url" class="mono" :placeholder="mcpUrlPlaceholder" spellcheck="false" />
          </div>
          <div v-if="mcpDraft.transport === 'streamable-http'" class="med-field">
            <label>Headers</label>
            <div class="mcp-kv-list">
              <div v-for="(h, j) in mcpDraft.headers" :key="j" class="set-kv">
                <input v-model="h.k" :placeholder="t('settings.headerName')" spellcheck="false" />
                <input type="password" autocomplete="new-password" v-model="h.v" :placeholder="t('settings.headerValue')" spellcheck="false" />
                <button class="set-kv-del" :title="t('common.delete')" @click="mcpDraft.headers.splice(j, 1)">
                  <GIcon name="x" />
                </button>
              </div>
              <button type="button" class="mc-btn ghost mcp-kv-add" @click="mcpDraft.headers.push({ k: '', v: '' })">
                <GIcon name="plus" /> {{ t('settings.addHeader') }}
              </button>
            </div>
          </div>
          <div v-if="mcpErr" role="alert" class="mcp-status error">{{ mcpErr }}</div>
          <div v-else-if="mcpDraft.transport !== 'streamable-http'" class="mcp-status">{{ t('settings.mcpFailure.unsupported') }}</div>
          <div v-else class="mcp-status" :class="checks[draftKey]?.state" role="status">
            {{ checks[draftKey]?.text || t('settings.mcpHint') }}
            <details v-if="checks[draftKey]?.tools?.length"><summary>{{ t('settings.mcpTools') }}</summary>{{ checks[draftKey]?.tools?.join(' · ') }}</details>
          </div>
        </div>
        <div class="med-foot">
          <button class="mc-btn med-del" :disabled="saving || mcpDraft.transport !== 'streamable-http' || checks[draftKey]?.state === 'busy'" @click="checkMcp(mcpDraft,draftKey)">{{ t('settings.mcpTest') }}</button>
          <button class="mc-btn ghost" :disabled="saving" @click="closeMcpDialog">{{ t('common.cancel') }}</button>
          <button class="mc-btn primary med-save" :disabled="saving || checks[draftKey]?.state === 'busy'" @click="saveMcpDialog">{{ t('common.save') }}</button>
        </div>
      </div>
    </div>
  </section>
</template>

<style>
 .appearance-page { padding: 8px 4px 30px; }
 .appearance-heading h2 { margin:0; font-size:28px; letter-spacing:-.03em; }
 .appearance-heading p { margin:7px 0 0; color:var(--text-muted); }
 .theme-pack-list { display:grid; grid-template-columns:repeat(auto-fill,minmax(200px,240px)); justify-content:start; gap:12px; margin-top:14px; }
 .appearance-toolbar { display:flex; align-items:center; gap:10px; width:100%; margin-top:16px; flex-wrap:nowrap; }
 .appearance-tabs { display:flex; align-items:center; flex:0 0 auto; gap:6px; width:max-content; }
 .appearance-tabs button { display:inline-flex; align-items:center; justify-content:center; height:30px; padding:0 11px; border:1px solid transparent; border-radius:8px; color:var(--text-secondary); background:color-mix(in srgb,currentColor 6%,transparent); cursor:pointer; font:inherit; font-size:12px; line-height:1; }
 .appearance-tabs button.active { border-color:var(--accent,#5287db); color:var(--text-primary); background:color-mix(in srgb,var(--accent,#5287db) 8%,transparent); }
 .appearance-market-controls { display:flex; align-items:center; gap:6px; width:min(330px, 100%); margin-left:auto; }
 .appearance-market-controls input { flex:1; min-width:0; height:30px; padding:5px 10px; border:1px solid var(--border-color); border-radius:7px; background:var(--bg-input); color:var(--text-primary); font:inherit; font-size:12px; outline:none; }
 .appearance-market-controls input:focus { border-color:var(--accent); box-shadow:0 0 0 2px color-mix(in srgb,var(--accent) 14%,transparent); }
 .appearance-refresh { display:inline-grid; place-items:center; width:30px; height:30px; flex:0 0 30px; padding:0; border:1px solid var(--border-color); border-radius:7px; background:transparent; color:var(--text-secondary); cursor:pointer; }
 .appearance-refresh:hover:not(:disabled) { color:var(--text-primary); border-color:var(--accent); }
 .appearance-refresh:disabled { opacity:.6; cursor:wait; }
 .theme-pack-card { overflow:hidden; border:1px solid var(--border-color); border-radius:11px; background:var(--bg-card); }
 .theme-pack-card.on { border-color:var(--accent); box-shadow:0 0 0 1px color-mix(in srgb,var(--accent) 32%,transparent); }
 .theme-pack-preview { width:100%; aspect-ratio:16 / 9; display:flex; align-items:center; justify-content:center; padding:0; color:white; font-weight:700; letter-spacing:.03em; background:var(--bg-app); overflow:hidden; }
 .theme-pack-preview img { width:80%; height:80%; object-fit:contain; object-position:center; display:block; }
 .preview-nanuk-day { color:#243047; background:linear-gradient(135deg,#f5efe2,#d9e7e8 55%,#a9c8c5); }
 .preview-ink-paper { color:#45382f; background:linear-gradient(135deg,#eee7d7,#c9bca9 55%,#b24b32); }
 .theme-pack-meta { display:flex; justify-content:space-between; gap:8px; padding:10px 11px 6px; }
 .theme-pack-meta h3 { margin:0; font-size:13px; }
 .theme-pack-meta small { display:block; margin-top:4px; color:var(--text-muted); font-size:10.5px; }
 .theme-active { color:var(--accent); font-size:11px; white-space:nowrap; }
 .theme-pack-action { margin:0 11px 11px; width:calc(100% - 22px); padding:7px 10px; border:1px solid var(--border-color); border-radius:7px; background:transparent; color:var(--text-primary); cursor:pointer; font-size:12px; }
 .theme-pack-card.on .theme-pack-action { background:var(--accent); border-color:var(--accent); color:var(--accent-ink); }
 .swatch-nanuk-day { background:linear-gradient(135deg,#fff,#dfe8f2); }
 .swatch-ink-paper { background:linear-gradient(135deg,#f4eee3 45%,#9a8875 46%,#b64b32 70%); }
 @media (max-width:720px) { .appearance-toolbar { flex-wrap:wrap; } .appearance-market-controls { width:100%; } }
/* 夜间设置页与专属菜单共用配色，不影响插件中心和聊天区。 */
body:not(.light-theme) :is(.settings-view, .settings-preferences) {
    --bg-app: #1b1b1c;
    --bg-card: #222223;
    --bg-input: #19191a;
    --border-color: #303031;
    --text-primary: #e8e8e8;
    --text-secondary: #a6a6a6;
    --bg-active: #303030;
}
body:not(.light-theme) .settings-view .mc-btn:not(.primary):not(.ghost) {
    background: var(--bg-input);
}
.settings-view {
    /* 整栏设置页（旧弹窗壳退役）：设置菜单在侧栏，本层承载页头 + 内容（同资料/任务整栏视图口径） */
    position: absolute;
    inset: 0;
    z-index: 45;
    background: var(--bg-app);
    display: flex;
    flex-direction: column;
    overflow: hidden;
}
body:not(.light-theme) .settings-view {
    /* 与聊天区保持同一层次的夜间底色，同时保持不透明，避免底层插件页面透出。 */
    background: color-mix(in srgb, var(--bg-app) 90%, #000);
}
body.light-theme .settings-view {
    background: var(--bg-app);
}
body[data-theme='ink-paper'] .settings-view { background: #f1ede4 url('/themes/ink-paper/background.png') center / cover fixed no-repeat; }
.settings-view-head {
    flex-shrink: 0;
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 14px 18px 12px;
    border-bottom: 1px solid var(--border-color);
}
.settings-view-head h4 {
    font-size: 14.5px;
    font-weight: 650;
    color: var(--text-primary);
}
/* D2 头部搜索：过滤左侧导航项，回车跳首个匹配 Tab */
/* 头部搜索：紧跟标题（12-10 拍板：整栏页头部搜索不再甩到最右），回车跳首个匹配 Tab */
.set-search {
    width: 280px;
    display: flex;
    align-items: center;
    gap: 8px;
    background: var(--bg-input);
    border: 1px solid var(--border-color);
    border-radius: 9px;
    padding: 6px 11px;
}
.set-search:focus-within {
    border-color: var(--accent);
}
.set-search > i {
    color: var(--text-muted);
    font-size: 11px;
}
.set-search input {
    flex: 1;
    min-width: 0;
    background: none;
    border: none;
    outline: none;
    color: var(--text-primary);
    font-size: 12px;
    font-family: inherit;
}
.set-search input::placeholder {
    color: var(--text-muted);
}
.set-search-kb {
    flex-shrink: 0;
    font-size: 10px;
    color: var(--text-muted);
    border: 1px solid var(--border-color);
    border-radius: 5px;
    padding: 1px 6px;
}
.settings-main {
    flex: 1;
    min-height: 0;
    display: flex;
}
.settings-content {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
}
.settings-body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 15px 16px 13px;
    display: flex;
    flex-direction: column;
    gap: 16px;
}
/* D2 节标题行：标题 + 动态副标题 */
.sec-head {
    margin-bottom: -6px;
}
.sec-title {
    font-size: 14.5px;
    font-weight: 650;
    color: var(--text-primary);
}
.sec-sub {
    font-size: 11.5px;
    color: var(--text-secondary);
    margin-top: 3px;
}
.set-empty {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 9px;
    color: var(--text-muted);
    font-size: 11.5px;
}
.set-empty i {
    font-size: 20px;
    opacity: 0.6;
}
.set-card {
    border: 1px solid var(--border-color);
    border-radius: 9px;
    background: var(--bg-card);
    padding: 11px;
    display: flex;
    flex-direction: column;
    gap: 7px;
    margin-bottom: 9px;
}
.set-card.is-default {
    border-color: var(--accent);
}
.set-card-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
}
.set-card-info {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    flex: 1;
}
.set-card-actions {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-shrink: 0;
}
.set-card-footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding-top: 8px;
    margin-top: 4px;
    border-top: 1px solid var(--border-color);
}
.set-card-del {
    background: transparent;
    border: none;
    color: var(--text-muted);
    font-size: 10.5px;
    padding: 4px 5px;
    border-radius: 5px;
    cursor: pointer;
    transition: color 0.15s ease, background 0.15s ease;
    opacity: 0.6;
}
.set-card-del:hover {
    opacity: 1;
    background: rgba(239, 68, 68, 0.12);
    color: var(--error);
}
.set-card-actions {
    display: flex;
    align-items: center;
    gap: 2px;
}
.set-card-act {
    background: transparent;
    border: none;
    color: var(--text-muted);
    font-size: 10.5px;
    padding: 4px 5px;
    border-radius: 5px;
    cursor: pointer;
    transition: color 0.15s ease, background 0.15s ease;
    opacity: 0.6;
}
.set-card-act:hover {
    opacity: 1;
    background: rgba(128, 128, 128, 0.15);
    color: var(--text-primary);
}
/* 应用 Tab：AGENT.md 编辑器 */
.app-md-hint {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
    color: var(--text-secondary);
    margin-bottom: 10px;
}
.app-md-hint code {
    font-family: 'JetBrains Mono', monospace;
    font-size: 10.5px;
    color: var(--text-muted);
    background: var(--bg-hover);
    border-radius: 4px;
    padding: 1px 6px;
}
.app-md-tag {
    font-size: 10px;
    color: var(--accent);
    border: 1px solid var(--accent);
    border-radius: 4px;
    padding: 0 5px;
}
.app-md-hint .spring {
    margin-left: auto;
}
/* 预览模式：markdown 渲染视图（与编辑器同框规格） */
.app-md-preview {
    height: 520px;
    overflow: auto;
    padding: 14px 16px;
    font-size: 13px;
    line-height: 1.7;
    color: var(--text-primary);
    background: var(--bg-input);
    border: 1px solid var(--border-color);
    border-radius: 8px;
}
.app-md-preview h1, .app-md-preview h2, .app-md-preview h3, .app-md-preview h4 {
    margin: 14px 0 8px;
    font-weight: 600;
}
.app-md-preview h1:first-child, .app-md-preview h2:first-child, .app-md-preview h3:first-child {
    margin-top: 0;
}
.app-md-preview h1 { font-size: 17px; }
.app-md-preview h2 { font-size: 15.5px; }
.app-md-preview h3 { font-size: 14px; }
.app-md-preview h4 { font-size: 13px; }
.app-md-preview p { margin: 6px 0; }
.app-md-preview ul, .app-md-preview ol {
    margin: 6px 0;
    padding-left: 22px;
}
.app-md-preview li { margin: 3px 0; }
.app-md-preview code {
    font-family: 'JetBrains Mono', monospace;
    font-size: 11.5px;
    background: var(--bg-hover);
    border-radius: 4px;
    padding: 1px 5px;
}
.app-md-preview pre {
    background: var(--bg-hover);
    border-radius: 6px;
    padding: 10px 12px;
    overflow: auto;
}
.app-md-preview pre code {
    background: none;
    padding: 0;
}
.app-md-preview blockquote {
    margin: 8px 0;
    padding: 2px 12px;
    border-left: 3px solid var(--border-color);
    color: var(--text-secondary);
}
.app-md-preview a {
    color: var(--accent);
}
.app-md-preview hr {
    border: none;
    border-top: 1px solid var(--border-color);
    margin: 12px 0;
}
.app-md-editor {
    width: 100%;
    height: 520px;
    padding: 12px 14px;
    font-family: 'JetBrains Mono', monospace;
    font-size: 12px;
    line-height: 1.6;
    color: var(--text-primary);
    background: var(--bg-input);
    border: 1px solid var(--border-color);
    border-radius: 8px;
    outline: none;
}
.app-md-editor:focus {
    border-color: var(--accent);
}
.app-md-tip {
    font-size: 11.5px;
    color: var(--text-secondary);
}

/* ===== 系统 Tab：派生工作区存储位置 ===== */
.sys-derived {
    border: 1px solid var(--border-color);
    border-radius: 10px;
    background: var(--bg-card);
    padding: 12px 14px;
    margin-bottom: 14px;
}
.sys-derived-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 9px;
}
.sys-derived-title {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    font-size: 12.5px;
    font-weight: 600;
    color: var(--text-primary);
}
/* 最大迭代数：数字输入窄宽（与派生目录全宽输入区分） */
.sys-maxiter-input {
    width: 140px;
}
/* 历史压缩：预算+触发线各占 50% 一行。预算单位 k（输入 k，存储 ×1000 tokens） */
.sys-compact-budget {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-bottom: 10px;
}
.sys-compact-cell {
    display: flex;
    align-items: center;
    gap: 8px;
    flex: 1 1 50%;
    min-width: 0;
}
.sys-compact-budget-label {
    flex: none;
    font-size: 12px;
    color: var(--text-secondary);
    white-space: nowrap;
}
.sys-derived-title i {
    font-size: 12px;
    color: var(--text-muted);
}
.sys-derived-actions {
    display: inline-flex;
    align-items: center;
    gap: 8px;
}
.sys-derived-reset {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    border: none;
    background: none;
    cursor: pointer;
    font-family: inherit;
    font-size: 11px;
    color: var(--text-secondary);
    padding: 3px 8px;
    border-radius: 6px;
    transition: all 0.15s ease;
}
.sys-derived-reset:hover {
    background: var(--bg-hover);
    color: var(--text-primary);
}
.sys-derived-input {
    width: 100%;
    padding: 8px 11px;
    font-family: 'JetBrains Mono', monospace;
    font-size: 12px;
    color: var(--text-primary);
    background: var(--bg-surface);
    border: 1px solid var(--border-color);
    border-radius: 8px;
    outline: none;
}
.sys-derived-input:focus {
    border-color: var(--accent);
}
.sys-derived-hint {
    margin-top: 8px;
    font-size: 11px;
    line-height: 1.6;
    color: var(--text-muted);
}
.sys-derived-save {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-family: inherit;
    font-size: 11px;
    font-weight: 600;
    padding: 4px 11px;
    border-radius: 7px;
    border: 1px solid var(--accent);
    background: var(--accent);
    color: var(--accent-ink);
    cursor: pointer;
    transition: all 0.15s ease;
}
.sys-derived-save:hover {
    background: var(--accent-light);
}
.sys-derived-save:disabled {
    opacity: 0.5;
    cursor: default;
}
.sys-derived-tip {
    margin-top: 8px;
    font-size: 11px;
    color: var(--success);
    word-break: break-all;
}
.sys-derived-tip.err {
    color: var(--error);
}
/* ===== 模型筛选和双列卡片 ===== */
.models-add { flex: none; display: inline-flex; align-items: center; gap: 6px; height: 32px; padding: 0 13px; white-space: nowrap; }
.models-toolbar { display: flex; align-items: center; gap: 8px; margin-bottom: 12px; }
.models-search { position: relative; flex: 1; min-width: 0; }
.models-search > svg,.models-search > i { position: absolute; left: 10px; top: 50%; transform: translateY(-50%); color: var(--text-muted); font-size: 11px; }
.models-search input,.models-filter {
    width: 100%;
    height: 32px;
    border: 1px solid var(--border-color);
    border-radius: 8px;
    background: var(--bg-input);
    color: var(--text-primary);
    font: 11px inherit;
    outline: none;
}
.models-search input { padding: 0 10px 0 29px; }
.models-search input:focus,.models-filter:focus { border-color: var(--accent); box-shadow: var(--ring-focus); }
.models-filter { width: 150px; padding: 0 9px; }
.models-empty { grid-column: 1 / -1; padding: 40px 16px; border: 1px dashed var(--border-color); border-radius: 12px; text-align: center; color: var(--text-muted); font-size: 12px; }
/* ===== 模型卡片双列网格 ===== */
.model-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
}
@media (max-width: 900px) {
    .model-grid {
        grid-template-columns: 1fr;
    }
}
@media (max-width: 560px) {
    .models-toolbar { align-items: stretch; flex-direction: column; }
    .models-filter { width: 100%; }
    .models-add { width: 100%; justify-content: center; }
    .med-row { grid-template-columns: 1fr; }
    .model-edit-dialog { width: calc(100vw - 24px); max-height: calc(100vh - 24px); }
    .model-config-dialog { height: calc(100vh - 24px); }
    .med-body { padding: 15px 16px 5px; }
    .med-foot { padding: 12px 16px 15px; }
}
.model-card {
    position: relative;
    display: flex;
    flex-direction: column;
    background: var(--bg-card);
    border: 1px solid var(--border-color);
    border-radius: 12px;
    padding: 15px 16px 13px;
    cursor: pointer;
    overflow: hidden;
    transition: border-color 0.15s;
}
.model-card:hover {
    border-color: var(--accent);
}
.mc-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    margin-bottom: 10px;
}
.mc-provider {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    font-weight: 500;
    color: var(--text-secondary);
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
}
.mc-provider .dot {
    width: 18px;
    height: 18px;
    border-radius: 5px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-size: 9px;
    font-weight: 700;
    color: var(--white);
    flex-shrink: 0;
}
.mc-dot-dashscope { background: linear-gradient(145deg, #615ced, #8a7cf0); }
.mc-dot-deepseek { background: linear-gradient(145deg, #2f6bff, #5c9bff); }
.mc-dot-xiaomi { background: linear-gradient(145deg, #ff8a00, #ffb340); }
.mc-dot-zhipu { background: linear-gradient(145deg, #2354e6, #5a8bff); }
.mc-dot-openai { background: linear-gradient(145deg, #30333e, #5a5f70); }
.mc-dot-moonshot { background: linear-gradient(145deg, #4338ca, #818cf8); }
.mc-dot-volcengine { background: linear-gradient(145deg, #dc2626, #f87171); }
.mc-dot-siliconflow { background: linear-gradient(145deg, #0d9488, #2dd4bf); }
.mc-dot-gemini { background: linear-gradient(145deg, #1e8e3e, #81c995); }
.mc-dot-openrouter { background: linear-gradient(145deg, #7c3aed, #c4b5fd); }
.mc-dot-ollama { background: linear-gradient(145deg, #4b5563, #9ca3af); }
.mc-dot-custom { background: var(--text-muted); }
.mc-badge-default {
    display: inline-flex;
    align-items: center;
    font-size: 10px;
    font-weight: 600;
    line-height: 1;
    color: var(--accent-ink);
    background: var(--accent);
    border-radius: 4px;
    padding: 3px 7px;
    flex-shrink: 0;
}
.mc-model-id {
    font-family: 'JetBrains Mono', 'Fira Code', monospace;
    font-size: 14.5px;
    font-weight: 650;
    letter-spacing: -0.2px;
    color: var(--text-primary);
    margin-bottom: 4px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
}
.mc-endpoint {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 8px;
    color: var(--text-muted);
    font-family: 'JetBrains Mono', 'Fira Code', monospace;
    font-size: 10px;
    line-height: 1.4;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
}
.mc-endpoint i { color: var(--text-secondary); font-size: 9px; }
.mc-name {
    font-size: 11px;
    color: var(--text-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
}
.mc-meta {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: auto;
    padding-top: 10px;
}
.mc-tag {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-family: 'JetBrains Mono', 'Fira Code', monospace;
    font-size: 10px;
    color: var(--text-secondary);
    border: 1px solid var(--border-color);
    border-radius: 5px;
    padding: 2px 7px;
}
.mc-tag.warn {
    font-family: inherit;
    color: var(--warning);
    border-color: transparent;
    background: color-mix(in srgb, var(--warning) 14%, transparent);
}
.status-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--success);
}
.status-dot.key,.status-dot.model { background: var(--warning); }
/* 操作条：底部滑出（不再用全卡遮罩） */
.mc-actions {
    display: flex;
    gap: 6px;
    margin-top: 11px;
    padding-top: 10px;
    border-top: 1px solid var(--border-color);
    opacity: 1;
    transform: none;
    pointer-events: auto;
    transition: opacity 0.18s ease, transform 0.18s ease;
}
.model-card:hover .mc-actions {
    opacity: 1;
}
.mc-btn {
    font-size: 11px;
    font-weight: 500;
    font-family: inherit;
    padding: 5px 11px;
    border-radius: 7px;
    border: 1px solid var(--border-color);
    background: var(--bg-surface);
    color: var(--text-primary);
    cursor: pointer;
    transition: all 0.15s ease;
}
.mc-btn:hover {
    border-color: var(--accent);
}
.mc-btn.primary {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--accent-ink);
}
.mc-btn.ghost {
    background: transparent;
    color: var(--text-secondary);
}
.mc-btn.ghost:hover {
    color: var(--text-primary);
}
.mc-btn.danger {
    color: var(--error);
}
.mc-btn.danger:hover {
    border-color: var(--error);
}
.model-card.add-card {
    align-items: center;
    justify-content: center;
    gap: 7px;
    min-height: 122px;
    border-style: dashed;
    background: transparent;
    color: var(--text-muted);
    font-family: inherit;
}
.model-card.add-card:hover {
    color: var(--accent-light);
    border-color: var(--accent);
    box-shadow: none;
}
.model-card.add-card .plus {
    font-size: 18px;
    line-height: 1;
}
.model-card.add-card p {
    font-size: 11.5px;
}
/* MCP 弹窗 Headers 行列表（kv 行复用 set-kv 规格） */
.mcp-kv-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
}
.mcp-kv-add {
    align-self: flex-start;
}
.custom-option .mono {
    font-family: 'JetBrains Mono', 'Fira Code', monospace;
    font-size: 11px;
}
.set-row {
    display: flex;
    flex-direction: column;
    gap: 4px;
}
.set-row label {
    font-size: 10.5px;
    font-weight: 500;
    color: var(--text-muted);
    letter-spacing: 0.3px;
}
/* D2 横向表单行：label 左、输入右（宽幅下密度更合理） */
.set-hrow {
    display: flex;
    align-items: center;
    gap: 12px;
}
.set-hrow.top {
    align-items: flex-start;
}
.set-hrow label {
    width: 88px;
    flex-shrink: 0;
    font-size: 11.5px;
    font-weight: 500;
    color: var(--text-muted);
    letter-spacing: 0.3px;
}
.set-hrow.top label {
    padding-top: 6px;
}
.set-hrow input,
.set-hrow select {
    flex: 1;
    min-width: 0;
}
.set-hrow-fields {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
}
.set-hrow-fields .set-add-btn.mini {
    align-self: flex-start;
    padding: 5px 9px;
}
.set-row input, .set-row select, .set-hrow input, .set-hrow select {
    background: var(--bg-input);
    border: 1px solid var(--border-color);
    border-radius: 6px;
    padding: 6px 8px;
    font-size: 11.5px;
    color: var(--text-primary);
    outline: none;
    transition: border-color 0.15s ease;
    font-family: inherit;
}
.set-row input:focus, .set-row select:focus, .set-hrow input:focus, .set-hrow select:focus {
    border-color: var(--accent);
}
/* 自定义下拉选择器 */
.custom-select {
    position: relative;
    flex: 1;
    min-width: 0;
}
.custom-select-trigger {
    display: flex;
    align-items: center;
    justify-content: space-between;
    background: var(--bg-input);
    border: 1px solid var(--border-color);
    border-radius: 6px;
    padding: 6px 8px;
    font-size: 11.5px;
    color: var(--text-primary);
    cursor: pointer;
    transition: border-color 0.15s ease;
    gap: 6px;
}
.custom-select-trigger:hover {
    border-color: var(--accent);
}
.custom-select.open .custom-select-trigger {
    border-color: var(--accent);
}
.custom-select-trigger .trigger-text {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    min-width: 0;
    flex: 1;
}
.custom-select-trigger .trigger-arrow {
    font-size: 8px;
    color: var(--text-muted);
    transition: transform 0.2s ease;
    flex-shrink: 0;
}
.custom-select.open .trigger-arrow {
    transform: rotate(180deg);
}
.custom-select-dropdown {
    position: absolute;
    top: calc(100% + 4px);
    left: 0;
    right: 0;
    background: var(--bg-surface);
    border: 1px solid var(--border-color);
    border-radius: 8px;
    padding: 4px;
    box-shadow: var(--shadow);
    opacity: 0;
    visibility: hidden;
    transform: translateY(-4px);
    transition: opacity 0.15s ease, transform 0.15s ease, visibility 0.15s ease;
    z-index: 1000;
    display: flex;
    flex-direction: column;
    gap: 2px;
    max-height: 260px;
    overflow-y: auto;
}
/* 下拉浮层实心>玻璃（对齐 cmdk 拍板）：--bg-surface 夜间是 5% 白半透，内容透出不可读 */
body:not(.light-theme) .custom-select-dropdown {
    background: var(--bg-input);
}
.custom-select.open .custom-select-dropdown {
    opacity: 1;
    visibility: visible;
    transform: translateY(0);
}
.custom-option {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 6px 10px;
    border-radius: 6px;
    font-size: 12px;
    color: var(--text-secondary);
    cursor: pointer;
    transition: background 0.15s ease, color 0.15s ease;
    gap: 8px;
}
.custom-option:hover {
    background: var(--bg-hover);
    color: var(--text-primary);
}
.custom-option.active {
    color: var(--text-primary);
    background: var(--bg-active);
}
.custom-option .option-text {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    min-width: 0;
    flex: 1;
}
.custom-option .check-icon {
    font-size: 10px;
    color: var(--success);
    opacity: 0;
    flex-shrink: 0;
}
.custom-option.active .check-icon {
    opacity: 1;
}

.set-kv {
    display: flex;
    gap: 5px;
    align-items: center;
}
.set-kv input {
    flex: 1;
    min-width: 0;
    background: var(--bg-input);
    border: 1px solid var(--border-color);
    border-radius: 6px;
    padding: 5px 7px;
    font-size: 11px;
    color: var(--text-primary);
    outline: none;
}
.set-kv-del {
    background: transparent;
    border: none;
    color: var(--text-muted);
    cursor: pointer;
    padding: 4px 5px;
    border-radius: 5px;
    font-size: 10.5px;
}
.set-kv-del:hover {
    color: var(--error);
}
.set-add-btn {
    width: 100%;
    background: transparent;
    border: 1px dashed var(--border-color);
    border-radius: 8px;
    color: var(--text-secondary);
    font-size: 11.5px;
    padding: 7px;
    cursor: pointer;
    transition: all 0.15s ease;
}
.set-add-btn:hover {
    border-color: var(--accent);
    color: var(--accent-light);
}
.set-add-btn.mini {
    padding: 5px;
    font-size: 10.5px;
    border-radius: 6px;
}
.set-env-item {
    font-size: 11px;
    color: var(--text-secondary);
    word-break: break-all;
    line-height: 1.6;
    margin-bottom: 5px;
}
/* 即时保存反馈：底部居中轻提示（替代旧整体保存按钮区） */
.save-toast {
    position: absolute;
    bottom: 18px;
    left: 50%;
    transform: translateX(-50%);
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 8px 16px;
    border-radius: 999px;
    font-size: 12px;
    color: var(--text-primary);
    background: var(--bg-input);
    border: 1px solid var(--border-color);
    box-shadow: 0 6px 18px rgba(0, 0, 0, 0.14);
    z-index: 30;
    pointer-events: none;
}
.save-toast.ok {
    color: var(--success);
}
.save-toast.err {
    color: var(--error);
}
.toast-enter-active,
.toast-leave-active {
    transition: opacity 0.16s ease, transform 0.16s ease;
}
.toast-enter-from,
.toast-leave-to {
    opacity: 0;
    transform: translateX(-50%) translateY(8px);
}
.sf-btn {
    font-family: inherit;
    font-size: 12px;
    font-weight: 500;
    padding: 7px 16px;
    border-radius: 8px;
    border: 1px solid var(--border-color);
    background: transparent;
    color: var(--text-secondary);
    cursor: pointer;
    transition: all 0.15s ease;
}
.sf-btn:hover {
    color: var(--text-primary);
    border-color: var(--accent);
}
.sf-btn.primary {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--accent-ink);
    font-weight: 600;
}
.sf-btn.primary:hover {
    background: var(--accent-light);
}
.sf-btn.primary:disabled {
    opacity: 0.6;
    cursor: default;
}
/* ===== 模型编辑弹窗 ===== */
.model-edit-overlay {
    position: fixed;
    inset: 0;
    z-index: 1100;
    display: flex;
    align-items: center;
    justify-content: center;
    background: rgba(0, 0, 0, 0.25);
}
.model-edit-dialog {
    width: min(680px, calc(100vw - 48px));
    min-height: 0;
    max-height: calc(100vh - 80px);
    display: flex;
    flex-direction: column;
    overflow-y: auto;
    background: var(--bg-app);
    border: 1px solid var(--border-color);
    border-radius: 12px;
    box-shadow: var(--shadow);
    animation: med-pop 0.18s ease;
}
.model-config-dialog {
    height: min(720px, calc(100vh - 48px));
    overflow: hidden;
}
@keyframes med-pop {
    from { transform: scale(0.96) translateY(6px); opacity: 0; }
}
.med-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 13px 16px 10px;
    border-bottom: 1px solid var(--border-color);
}
.med-head h4 {
    font-size: 12.5px;
    font-weight: 600;
    color: var(--text-primary);
    display: flex;
    align-items: center;
    gap: 7px;
}
.med-head h4 i {
    color: var(--text-muted);
    font-size: 11.5px;
}
.med-close {
    background: transparent;
    border: none;
    color: var(--text-muted);
    font-size: 12px;
    padding: 4px 7px;
    border-radius: 6px;
    cursor: pointer;
    transition: all 0.15s ease;
}
.med-close:hover {
    background: var(--bg-hover);
    color: var(--text-primary);
}
.med-body {
    display: flex;
    flex-direction: column;
    flex: 1;
    gap: 12px;
    padding: 18px 22px 6px;
}
.model-config-dialog .med-body {
    min-height: 0;
    overflow-y: auto;
}
.med-section-head {
    display: flex;
    align-items: baseline;
    gap: 10px;
    padding-top: 4px;
    border-bottom: 1px solid var(--border-color);
}
.med-section-head strong { color: var(--text-primary); font-size: 12px; }
.med-section-head span { color: var(--text-muted); font-size: 10px; }
.med-field {
    display: flex;
    flex-direction: column;
    gap: 5px;
}
.med-field > label {
    font-size: 11.5px;
    font-weight: 500;
    color: var(--text-muted);
    letter-spacing: 0.3px;
}
.med-field > label .hint {
    color: var(--text-muted);
    font-weight: 400;
    opacity: 0.75;
    margin-left: 5px;
}
.med-field input {
    width: 100%;
    background: var(--bg-input);
    border: 1px solid var(--border-color);
    border-radius: 7px;
    padding: 7px 9px;
    font-size: 12.5px;
    color: var(--text-primary);
    outline: none;
    font-family: inherit;
    transition: border-color 0.15s ease, box-shadow 0.15s ease;
}
.med-field input.mono {
    font-size: 11.5px;
    letter-spacing: 0.02em;
}
.med-field input:focus {
    border-color: var(--accent);
    /* 焦点环走全局 token（清掉旧紫色残留，双主题自动匹配） */
    box-shadow: var(--ring-focus);
}
.med-row {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
}
.med-row .custom-select {
    flex: none;
    width: 100%;
}
.med-seg {
    display: flex;
    padding: 3px;
    gap: 3px;
    background: var(--bg-input);
    border: 1px solid var(--border-color);
    border-radius: 7px;
}
.med-seg button {
    flex: 1;
    border: none;
    cursor: pointer;
    background: transparent;
    color: var(--text-secondary);
    font-size: 11.5px;
    font-weight: 500;
    font-family: inherit;
    padding: 6px 8px;
    border-radius: 5px;
    transition: all 0.15s ease;
}
.med-seg button:disabled {
    opacity: 0.4;
    cursor: not-allowed;
}
.med-seg button.on {
    background: var(--accent);
    color: var(--accent-ink);
}
.med-key-wrap {
    position: relative;
}
.med-key-wrap input {
    padding-right: 52px;
}
.med-key-toggle {
    position: absolute;
    right: 8px;
    top: 50%;
    transform: translateY(-50%);
    border: none;
    background: transparent;
    cursor: pointer;
    font-size: 10.5px;
    color: var(--text-muted);
    font-family: inherit;
}
.med-key-toggle:hover {
    color: var(--accent);
}
.med-test-row { display: flex; align-items: center; gap: 10px; min-height: 28px; }
.med-test { display: inline-flex; align-items: center; gap: 6px; }
.med-test-result { min-width: 0; color: var(--text-secondary); font-size: 11px; overflow-wrap: anywhere; }
.med-test-result.ok { color: var(--success); }
.med-test-result.err { color: var(--error); }
.med-error { padding: 8px 10px; border-radius: 7px; background: color-mix(in srgb, var(--error) 10%, transparent); color: var(--error); font-size: 11px; }
/* 厂商自由输入模式：文本框 + 切回选择按钮 */
.med-provider-row {
    display: flex;
    align-items: center;
    gap: 6px;
}
.med-provider-input {
    flex: 1;
    min-width: 0;
}
.med-provider-swap {
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: 5px;
    border: none;
    background: transparent;
    cursor: pointer;
    font-size: 10.5px;
    color: var(--text-muted);
    font-family: inherit;
    padding: 0 2px;
    white-space: nowrap;
}
.med-provider-swap:hover {
    color: var(--accent);
}
.med-baseurl-note {
    display: flex;
    align-items: center;
    gap: 7px;
    font-size: 10.5px;
    color: var(--text-muted);
    background: var(--bg-input);
    border: 1px dashed var(--border-color);
    border-radius: 7px;
    padding: 7px 9px;
    line-height: 1.5;
}
.med-baseurl-note .mono {
    font-size: 10px;
    color: var(--text-secondary);
    word-break: break-all;
}
.custom-option.med-option-custom {
    color: var(--text-secondary);
    border-top: 1px solid var(--border-color);
    border-radius: 0 0 8px 8px;
}
.custom-option.med-option-custom .option-text i {
    font-size: 10px;
    margin-right: 2px;
}
.med-foot {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 8px;
    padding: 13px 22px 18px;
    flex-shrink: 0;
    border-top: 1px solid var(--border-color);
    background: var(--bg-app);
}
.med-foot .med-del {
    margin-right: auto;
}
.med-save {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--accent-ink);
}
.med-save:hover {
    background: var(--accent-light);
    border-color: var(--accent-light);
}
.med-save.err {
    background: var(--error);
    border-color: var(--error);
}
.mcp-bar,.mcp-line,.mcp-actions {display:flex;align-items:center;gap:10px;flex-wrap:wrap}
.mcp-bar,.mcp-line {justify-content:space-between}
.mcp-bar,.mcp-info,.mcp-status,.mcp-empty {font-size:12px;color:var(--text-secondary);line-height:1.7}
.mcp-entry,.mcp-empty {background:var(--bg-card);border:1px solid var(--border-color);border-radius:10px;padding:15px 16px;margin-top:12px}
.mcp-empty {padding:40px;text-align:center}
.mcp-info {min-width:0;overflow-wrap:anywhere;flex:1 1 170px}
.mcp-info b {color:var(--text-primary);font-size:14px}
.mcp-actions {gap:5px}
.mcp-actions .toggle-switch {margin-left:8px}
.mcp-status {overflow-wrap:anywhere}
.mcp-entry .mcp-status {border-top:1px solid var(--border-color);padding-top:10px;margin-top:10px}
.mcp-status summary {cursor:pointer;color:var(--text-secondary)}
.mcp-status.error {color:var(--error)}
.mcp-status.ok {color:var(--success)}
.mcp-actions button:disabled,.med-foot button:disabled {opacity:.55;cursor:wait}
.mcp-dialog {width:min(530px,calc(100vw - 40px));min-height:0}
.mcp-dialog .med-foot {flex-wrap:wrap}
.mcp-dialog .mcp-status {padding:10px 12px;border-radius:8px;background:var(--bg-card);border:1px solid var(--border-color)}
.mcp-dialog .med-field > label {font-size:12px;color:var(--text-secondary)}
.mcp-dialog .mc-btn,.mcp-entry .mc-btn,.mcp-bar .mc-btn {font-size:12px;padding:7px 11px}
/* ===== 个性 Tab：外观 / 视图 / 语言设置行（卡片行 + 右侧控件）===== */
.pref-card {
    border: 1px solid var(--border-color);
    border-radius: 9px;
    background: var(--bg-card);
    padding: 12px 14px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 14px;
    margin-bottom: 9px;
}
.pref-info {
    display: flex;
    flex-direction: column;
    gap: 3px;
    min-width: 0;
}
.pref-title {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12.5px;
    font-weight: 600;
    color: var(--text-primary);
}
.pref-title i {
    width: 14px;
    text-align: center;
    color: var(--text-secondary);
}
.pref-desc {
    font-size: 11.5px;
    color: var(--text-secondary);
}
.pref-seg {
    width: 168px;
    flex-shrink: 0;
}
/* 通知页：驻留下拉固定宽度靠右；关闭通知时驻留卡整卡弱化 */
.custom-select.notify-stay-select {
    flex: 0 0 200px;
    min-width: 200px;
}
.pref-card.off > * {
    opacity: 0.55;
}
/* 视图选项：双缩略图等宽并排，所见即所选（微缩预览取用真实视图的主题变量） */
/* 视图行纵向布局：标题/描述在上，缩略图选项在下占满整行 */
.pref-view {
    flex-direction: column;
    align-items: stretch;
    gap: 10px;
}
.view-thumbs {
    width: 100%;
    max-width: 560px;
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 9px;
}
.view-thumb {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 8px 12px 9px;
    background: transparent;
    border: 1px solid var(--border-color);
    border-radius: 9px;
    cursor: pointer;
    font-family: inherit;
    transition: border-color 0.15s ease, background 0.15s ease;
}
.view-thumb:hover {
    border-color: var(--text-muted);
}
/* 选中态：accent 描边 + 勾选标记；置后声明覆盖 hover 边框 */
.view-thumb.on {
    border-color: var(--accent);
    box-shadow: 0 0 0 1px var(--accent);
    background: var(--bg-hover);
}
.vt-preview {
    height: 112px;
    border-radius: 6px;
    border: 1px solid var(--border-color);
    overflow: hidden;
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 9px 10px;
}
.vt-label {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 5px;
    font-size: 11.5px;
    font-weight: 500;
    color: var(--text-secondary);
}
.vt-label i {
    display: none;
    font-size: 10px;
}
.view-thumb.on .vt-label {
    color: var(--accent);
    font-weight: 600;
}
.view-thumb.on .vt-label i {
    display: inline-block;
}
/* 气泡微缩：左文本行 + 右用户气泡 + 底部输入条（对齐 ChatArea 真实形态） */
.vtp-bubble {
    background: var(--bg-hover);
}
.vt-line {
    display: block;
    height: 6px;
    border-radius: 3px;
    background: var(--text-muted);
    opacity: 0.55;
}
.vtp-bubble .l-a {
    width: 58%;
}
.vtp-bubble .l-b {
    width: 66%;
}
.vt-user-bubble {
    align-self: flex-end;
    width: 46%;
    height: 13px;
    border-radius: 7px 7px 2px 7px;
    background: var(--bg-bubble-user);
    border: 1px solid rgba(177, 186, 196, 0.16);
}
.vt-input {
    margin-top: auto;
    height: 15px;
    border-radius: 6px;
    background: var(--bg-input);
    border: 1px solid var(--border-color);
}
/* 终端微缩：恒定深底 + 绿色提示符 + 闪烁光标（对齐 ChatTerminal，深浅主题同貌） */
.vtp-term {
    background: var(--terminal-bg);
    border-color: rgba(255, 255, 255, 0.08);
}
.vt-trow {
    display: flex;
    align-items: center;
    gap: 4px;
}
.vt-trow.indent {
    padding-left: 10px;
}
.vt-ps {
    flex-shrink: 0;
    width: 5px;
    height: 5px;
    border-radius: 1px;
    background: var(--terminal-success);
}
.vt-seg {
    height: 5px;
    border-radius: 2.5px;
    background: var(--terminal-idle);
    opacity: 0.5;
}
.vtp-term .s-a {
    width: 52%;
}
.vtp-term .s-b {
    width: 40%;
}
.vtp-term .s-c {
    width: 30%;
}
.vtp-term .s-d {
    width: 45%;
}
.vt-caret {
    width: 7px;
    height: 8px;
    border-radius: 1px;
    background: var(--terminal-text);
    animation: vt-blink 1.1s steps(2, start) infinite;
}
@keyframes vt-blink {
    to {
        visibility: hidden;
    }
}
.set-card.disabled > * {
    opacity: 0.5;
}
/* ===== 工具管理 Tab ===== */
.tool-cat {
    margin-bottom: 16px;
}
.tool-cat:last-child {
    margin-bottom: 0;
}
.tool-cat-head {
    font-size: 11px;
    font-weight: 650;
    color: var(--text-muted);
    letter-spacing: 0.5px;
    margin-bottom: 8px;
}
.tool-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 8px;
}
@media (max-width: 900px) {
    .tool-grid {
        grid-template-columns: 1fr;
    }
}
.tool-card {
    display: flex;
    align-items: center;
    gap: 10px;
    background: var(--bg-card);
    border: 1px solid var(--border-color);
    border-radius: 10px;
    padding: 10px 12px;
    cursor: pointer;
    transition: border-color 0.15s;
}
.tool-card:hover {
    border-color: var(--text-muted);
}
.tool-card.off > * {
    opacity: 0.62;
}
.tool-ic {
    width: 28px;
    height: 28px;
    border-radius: 7px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    background: var(--bg-hover);
    border: 1px solid var(--border-color);
    font-family: 'JetBrains Mono', 'Fira Code', monospace;
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.5px;
    color: var(--text-secondary);
    flex-shrink: 0;
}
.tool-txt {
    flex: 1;
    min-width: 0;
}
.tool-name {
    display: flex;
    align-items: center;
    gap: 6px;
    font-family: 'JetBrains Mono', 'Fira Code', monospace;
    font-size: 12px;
    font-weight: 600;
    color: var(--text-primary);
}
.tool-off-tag {
    font-family: inherit;
    font-size: 10px;
    font-weight: 500;
    line-height: 1;
    padding: 2px 6px;
    border-radius: 4px;
    color: var(--warning);
    background: color-mix(in srgb, var(--warning) 14%, transparent);
}
.tool-desc {
    font-size: 10.5px;
    color: var(--text-muted);
    line-height: 1.4;
    margin-top: 3px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
}
.tool-note {
    display: flex;
    align-items: flex-start;
    gap: 9px;
    margin-top: 14px;
    padding: 10px 13px;
    border-radius: 9px;
    background: var(--bg-card);
    border: 1px solid var(--border-color);
    font-size: 11px;
    color: var(--text-muted);
    line-height: 1.6;
}
.tool-note i {
    font-size: 11px;
    margin-top: 2px;
}
.tool-note strong {
    color: var(--text-secondary);
    font-weight: 600;
}

/* ===== 关于 Tab：品牌居中 + 版本徽章（纯静态展示，视觉复用 hero-logo 渐变徽章） ===== */
.about-hero {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 5px;
    padding: 30px 0 16px;
}
.about-logo {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 52px;
    height: 52px;
    border-radius: 15px;
    /* 熊图自足黑圆角块：不垫浅色底不挂白发光（避免圆角缺口白边） */
    background: transparent;
    color: var(--accent-ink);
}
body.light-theme .about-logo {
    box-shadow: 0 8px 24px rgba(31, 35, 40, 0.18);
}
.about-logo svg {
    width: 26px;
    height: 26px;
}
/* 名称与版本徽章同行，节省纵向空间 */
.about-name-row {
    margin-top: 8px;
    display: flex;
    align-items: center;
    gap: 10px;
}
.about-name {
    font-size: 17px;
    font-weight: 700;
    letter-spacing: -0.3px;
    color: var(--text-primary);
}
.about-ver {
    font-family: 'JetBrains Mono', monospace;
    font-size: 10.5px;
    color: var(--text-secondary);
    background: var(--bg-input);
    border: 1px solid var(--border-color);
    border-radius: 999px;
    padding: 2px 10px;
}
.about-slogan {
    font-size: 12px;
    color: var(--text-secondary);
}
.about-desc {
    max-width: 430px;
    margin: 5px auto 0;
    text-align: center;
    font-size: 12px;
    line-height: 1.75;
    color: var(--text-secondary);
}
.about-foot {
    margin-top: auto;
    padding-top: 10px;
    text-align: center;
    font-size: 11px;
    color: var(--text-muted);
}

/* ===== 更新条（关于页）：居中窄栏对齐 about-hero ===== */
.au-slim {
    position: relative;
    max-width: 430px;
    margin: 16px auto 0;
    display: flex;
    align-items: center;
    gap: 10px;
    border: 1px solid var(--border-color);
    border-radius: 9px;
    background: var(--bg-card);
    padding: 6px 8px 6px 7px;
    overflow: hidden;
}
.au-slim-tag {
    flex: none;
    width: 20px;
    height: 20px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border-radius: 5px;
    background: var(--terminal-success, #4aad80);
    color: var(--bg-app, #0b0e15);
    font-size: 11px;
}
.au-slim-tag svg {
    width: 11px;
    height: 11px;
}
.au-slim-tag.idle {
    background: var(--text-muted);
}
.au-slim.st-err .au-slim-tag {
    background: #e5534b;
}
.au-slim-txt {
    font-size: 12px;
    color: var(--text-secondary);
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
}
.au-slim-txt b {
    color: var(--text-primary);
    font-weight: 600;
}
.au-slim .au-btn {
    margin-left: auto;
    padding: 4px 12px;
}
/* 下载中：进度细条压胶囊底边（board 拍板配套） */
.au-slim-bar {
    position: absolute;
    left: 0;
    bottom: 0;
    width: 100%;
    height: 2px;
}
.au-slim-bar-fill {
    height: 100%;
    background: var(--terminal-success, #4aad80);
    transition: width 0.2s ease;
}

.au-btn {
    flex-shrink: 0;
    padding: 6px 14px;
    border-radius: 7px;
    border: 1px solid var(--border-color);
    background: transparent;
    color: var(--text-primary);
    font-size: 12px;
    cursor: pointer;
    transition: background 0.15s ease, border-color 0.15s ease;
}

.au-btn:hover:not(:disabled) {
    background: var(--bg-hover);
}

.au-btn:disabled {
    opacity: 0.5;
    cursor: default;
}

.au-btn.primary {
    background: var(--terminal-success, #4aad80);
    border-color: transparent;
    color: #0a130d;
    font-weight: 600;
}

.au-btn.primary:hover:not(:disabled) {
    background: #3f9e73;
}

/* ===== 设置页统一规格 ===== */
.settings-view-head {
    min-height: 58px;
    padding: 12px 24px 11px;
    background: var(--bg-content, var(--bg-app));
}
.set-search {
    width: min(320px, 100%);
    height: 32px;
    margin-left: auto;
    padding: 0 10px;
    border-radius: 9px;
    transition: border-color .16s ease, background .16s ease, box-shadow .16s ease;
}
.set-search:focus-within {
    background: var(--bg-card);
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent) 12%, transparent);
}
.settings-body {
    padding: 22px 30px 38px;
    gap: 12px;
    scrollbar-gutter: stable;
}
.settings-tab-content {
    width: min(100%, 980px);
    min-height: 100%;
    margin: 0 auto;
    display: flex;
    flex-direction: column;
    gap: 12px;
}
.settings-tab-enter-active,
.settings-tab-leave-active {
    transition: opacity .18s ease, transform .18s cubic-bezier(.22, 1, .36, 1);
}
.settings-tab-enter-from {
    opacity: 0;
    transform: translateY(5px);
}
.settings-tab-leave-to {
    opacity: 0;
    transform: translateY(-3px);
}
.pref-card {
    min-height: 64px;
    margin-bottom: 0;
    padding: 14px 16px;
    border-radius: 12px;
    transition: border-color .16s ease, background .16s ease, transform .16s ease;
}
.pref-card:hover {
    border-color: color-mix(in srgb, var(--text-muted) 55%, var(--border-color));
}
.pref-title {
    font-size: 13px;
}
.pref-desc {
    line-height: 1.5;
}
.appearance-page {
    padding: 4px 0 30px;
}
.appearance-toolbar {
    margin-top: 0;
    gap: 12px;
}
.appearance-tabs,
.settings-tabs {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    padding: 3px;
    border: 1px solid var(--border-color);
    border-radius: 10px;
    background: var(--bg-input);
}
.appearance-tabs button,
.settings-tabs button {
    height: 30px;
    padding: 0 13px;
    border: 0;
    border-radius: 7px;
    background: transparent;
    color: var(--text-secondary);
    transition: background .16s ease, color .16s ease, box-shadow .16s ease;
}
.appearance-tabs button:hover,
.settings-tabs button:hover {
    color: var(--text-primary);
}
.appearance-tabs button.active,
.settings-tabs button.active,
.settings-tabs button[aria-pressed='true'] {
    border-color: transparent;
    background: var(--bg-active);
    color: var(--text-primary);
    box-shadow: 0 1px 3px rgba(0, 0, 0, .18);
}
.appearance-market-controls {
    width: min(340px, 100%);
}
.appearance-market-controls input,
.appearance-refresh {
    height: 32px;
}
.theme-pack-card {
    border-radius: 12px;
    transition: border-color .16s ease, box-shadow .16s ease, transform .16s ease;
    animation: theme-card-in .24s cubic-bezier(.22, 1, .36, 1) both;
    animation-delay: calc(var(--card-index, 0) * 28ms);
}
@keyframes theme-card-in {
    from { opacity: 0; transform: translateY(6px); }
    to { opacity: 1; transform: translateY(0); }
}
.theme-pack-card:hover {
    transform: translateY(-1px);
}
.theme-pack-preview img {
    transition: transform .36s cubic-bezier(.22, 1, .36, 1), filter .36s ease;
}
.theme-pack-card:hover .theme-pack-preview img {
    transform: scale(1.018);
}
.theme-pack-card.applying .theme-pack-preview img {
    transform: scale(1.035);
    filter: saturate(1.08);
}
.theme-pack-action {
    min-height: 30px;
    border-radius: 8px;
    transition: background .16s ease, border-color .16s ease, color .16s ease, transform .1s ease;
}
.theme-pack-action:active {
    transform: scale(.98);
}
.theme-pack-action:disabled[aria-busy='true'] {
    cursor: wait;
}
.model-card,
.mcp-entry,
.sys-derived,
.tool-card {
    border-radius: 12px;
}
.settings-body .set-empty {
    min-height: 260px;
}

</style>







