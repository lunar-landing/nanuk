/**
 * 厂商清单单一真源（首启向导用；设置页 SettingsPage.vue 仍持局部副本，
 * 合并时机待并行改动收口——两处数据源均为 MODEL_PRESETS 口径，字段 1:1）。
 * labelKey = i18n 键（settings.preset*），dot/keyUrl 为向导内联展示所需的品牌色与控制台直链。
 */
export type PresetType = 'pay-as-you-go' | 'token-plan' | 'free'

export interface ModelPreset {
  labelKey: string
  models: string[]
  types: PresetType[]
  baseUrls: Partial<Record<PresetType, string>>
}

export const MODEL_PRESETS = {
  dashscope: {
    labelKey: 'settings.presetDashscope',
    models: ['qwen3.7-plus', 'qwen-max-latest', 'qwen-plus-latest', 'qwen3-coder-plus'],
    types: ['pay-as-you-go'],
    baseUrls: { 'pay-as-you-go': 'https://dashscope.aliyuncs.com/compatible-mode/v1' },
  },
  deepseek: {
    labelKey: 'settings.presetDeepSeek',
    models: ['deepseek-chat', 'deepseek-reasoner'],
    types: ['pay-as-you-go'],
    baseUrls: { 'pay-as-you-go': 'https://api.deepseek.com/v1' },
  },
  moonshot: {
    labelKey: 'settings.presetMoonshot',
    models: ['kimi-k3.1-pro', 'kimi-k3.1-pro-highspeed', 'kimi-k3'],
    types: ['pay-as-you-go'],
    baseUrls: { 'pay-as-you-go': 'https://api.moonshot.cn/v1' },
  },
  zhipu: {
    labelKey: 'settings.presetZhipu',
    models: ['glm-5.3', 'glm-4.6', 'glm-4.5', 'glm-4.5-air'],
    types: ['pay-as-you-go', 'token-plan'],
    baseUrls: {
      'pay-as-you-go': 'https://open.bigmodel.cn/api/paas/v4',
      'token-plan': 'https://open.bigmodel.cn/api/coding/paas/v4',
    },
  },
  xiaomi: {
    labelKey: 'settings.presetXiaomi',
    models: ['MiMo'],
    types: ['pay-as-you-go', 'token-plan'],
    baseUrls: {
      'pay-as-you-go': 'https://api.xiaomimimo.com/v1',
      'token-plan': 'https://token-plan-cn.xiaomimimo.com/v1',
    },
  },
  volcengine: {
    labelKey: 'settings.presetVolcengine',
    models: ['doubao-seed-2-1-pro-260915', 'doubao-seed-2-1-pro-260628', 'doubao-seed-1-6', 'doubao-seed-1-6-thinking'],
    types: ['pay-as-you-go'],
    baseUrls: { 'pay-as-you-go': 'https://ark.cn-beijing.volces.com/api/v3' },
  },
  siliconflow: {
    labelKey: 'settings.presetSiliconFlow',
    models: ['deepseek-ai/DeepSeek-V3.2', 'Qwen/Qwen3-235B-A22B', 'Qwen/Qwen3-32B', 'zai-org/GLM-4.6'],
    types: ['pay-as-you-go'],
    baseUrls: { 'pay-as-you-go': 'https://api.siliconflow.cn/v1' },
  },
  openai: {
    labelKey: 'settings.presetOpenAI',
    models: ['gpt-6.1-terra', 'gpt-6.1-sol', 'gpt-6-luna', 'gpt-5.1'],
    types: ['pay-as-you-go'],
    baseUrls: { 'pay-as-you-go': 'https://api.openai.com/v1' },
  },
  gemini: {
    labelKey: 'settings.presetGemini',
    models: ['gemini-4-argon', 'gemini-4-carbon', 'gemini-4-hydrogen', 'gemini-3.8-flash'],
    types: ['pay-as-you-go', 'free'],
    baseUrls: {
      'pay-as-you-go': 'https://generativelanguage.googleapis.com/v1beta/openai',
      free: 'https://generativelanguage.googleapis.com/v1beta/openai',
    },
  },
  openrouter: {
    labelKey: 'settings.presetOpenRouter',
    models: ['openai/gpt-6-luna', 'anthropic/claude-opus-5.5', 'google/gemini-3.8-flash', 'moonshotai/kimi-k3'],
    types: ['pay-as-you-go'],
    baseUrls: { 'pay-as-you-go': 'https://openrouter.ai/api/v1' },
  },
  ollama: {
    labelKey: 'settings.presetOllama',
    models: ['qwen3', 'deepseek-r1', 'glm4', 'llama3.1'],
    types: ['free'],
    baseUrls: { free: 'http://localhost:11434/v1' },
  },
} satisfies Record<string, ModelPreset>

const PRESET_MAP = MODEL_PRESETS as unknown as Record<string, ModelPreset>

/** 取厂商预设（未知 id 兜底回 DeepSeek，杜绝 undefined 渗入 UI） */
export function getModelPreset(id: string): ModelPreset {
  return PRESET_MAP[id] ?? MODEL_PRESETS.deepseek
}

/** 厂商品牌色点（与设置页 .mc-dot-* 同源渐变，向导内联使用） */
export const PROVIDER_DOT: Record<string, string> = {
  dashscope: 'linear-gradient(145deg, #615ced, #8a7cf0)',
  deepseek: 'linear-gradient(145deg, #2f6bff, #5c9bff)',
  moonshot: 'linear-gradient(145deg, #4338ca, #818cf8)',
  zhipu: 'linear-gradient(145deg, #2354e6, #5a8bff)',
  xiaomi: 'linear-gradient(145deg, #ff8a00, #ffb340)',
  volcengine: 'linear-gradient(145deg, #dc2626, #f87171)',
  siliconflow: 'linear-gradient(145deg, #0d9488, #2dd4bf)',
  openai: 'linear-gradient(145deg, #30333e, #5a5f70)',
  gemini: 'linear-gradient(145deg, #1e8e3e, #81c995)',
  openrouter: 'linear-gradient(145deg, #7c3aed, #c4b5fd)',
  ollama: 'linear-gradient(145deg, #4b5563, #9ca3af)',
}

/** 获取密钥的控制台直链（ollama 本地无密钥 → null） */
export const PROVIDER_KEY_URL: Record<string, string | null> = {
  dashscope: 'https://bailian.console.aliyun.com/?apiKey=1',
  deepseek: 'https://platform.deepseek.com/apiKey',
  moonshot: 'https://platform.moonshot.cn/apiKeys',
  zhipu: 'https://open.bigmodel.cn/usercenter/apikeys',
  xiaomi: 'https://xiaomimimo.com',
  volcengine: 'https://console.volcengine.com/ark',
  siliconflow: 'https://cloud.siliconflow.cn/account/ak',
  openai: 'https://platform.openai.com/api-keys',
  gemini: 'https://aistudio.google.com/apikey',
  openrouter: 'https://openrouter.ai/settings/keys',
  ollama: null,
}
