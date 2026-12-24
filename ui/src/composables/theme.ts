import { computed, ref } from 'vue'

// 全局明暗主题（沿用旧实现约定：body.light-theme + localStorage['codex-theme']）
// hljs 高亮主题在构建期取本地资源（无 CDN），按主题动态切换 link href
// 2026-09 墨线加重定稿：atom-one → GitHub 官方色板；函数/类名的紫色由 index.css 去紫化覆盖接管
import hljsDarkUrl from 'highlight.js/styles/github-dark.css?url'
import hljsLightUrl from 'highlight.js/styles/github.css?url'
import { syncPluginFrames } from '@/utils/pluginTheme'

export type ThemeId = 'nanuk-night' | 'nanuk-day' | 'ink-paper'
export const THEME_PACKS = [
  { id: 'nanuk-night' as ThemeId, name: 'Nanuk 夜间', source: '内置', mode: 'dark', version: '1.0.0', preview: '深色默认主题' },
  { id: 'nanuk-day' as ThemeId, name: 'Nanuk 日间', source: '内置', mode: 'light', version: '1.0.0', preview: '明亮默认主题' },
]
const marketplaceThemes = ref<typeof THEME_PACKS>([])
const activeTheme = ref<ThemeId>('nanuk-night')
const isLight = ref(false)
let inited = false

function applyTheme(id: ThemeId) {
  activeTheme.value = id
  const light = id !== 'nanuk-night'
  isLight.value = light
  document.body.dataset.theme = id
  if (id === 'ink-paper') {
    const vars: Record<string, string> = { '--bg-app':'#f1ede4', '--bg-card':'#f8f5ee', '--bg-surface':'rgba(80,55,35,.06)', '--bg-sidebar':'#e8e1d5', '--bg-hover':'#eee8dd', '--bg-active':'#e2d8c8', '--bg-input':'#f8f5ee', '--text-primary':'#292621', '--text-secondary':'#5d5147', '--text-muted':'#82786c', '--border-color':'#cfc3b3', '--border-line-2':'#b9aa98', '--accent':'#b24b32', '--accent-light':'#c56b50', '--link':'#8d4b35' }
    for (const [key, value] of Object.entries(vars)) document.body.style.setProperty(key, value)
  } else {
    for (const key of ['--bg-app','--bg-card','--bg-surface','--bg-sidebar','--bg-hover','--bg-active','--bg-input','--text-primary','--text-secondary','--text-muted','--border-color','--border-line-2','--accent','--accent-light','--link']) document.body.style.removeProperty(key)
  }
  document.body.classList.toggle('light-theme', light)
  const link = document.getElementById('hljsTheme') as HTMLLinkElement | null
  if (link) link.href = light ? hljsLightUrl : hljsDarkUrl
  // 通知浏览器 Tab 内的预览页（搜索结果/阅读模式/技能详情页）同步切主题
  document.querySelectorAll<HTMLIFrameElement>('.ws-preview-frame').forEach((frame) => {
    frame.contentWindow?.postMessage({ type: 'qualia-theme', light }, '*')
  })
  // 外部插件 iframe：注入/同步官方主题变量（pluginTheme.ts）
  syncPluginFrames(light)
  // 桌面外壳（Tauri）同步：标题栏/窗口底色跟随主题；纯浏览器环境无注入全局，静默跳过
  const tauri = (window as any).__TAURI__ ?? (window as any).__TAURI_INTERNALS__
  const invoke = tauri?.core?.invoke ?? tauri?.invoke
  if (typeof invoke === 'function') {
    try {
      invoke('set_shell_theme', { light, inkPaper: id === 'ink-paper' }).catch(() => {})
    } catch {
      /* 外壳不在或 IPC 不可用：忽略 */
    }
  }
}

/** 应用启动时调用一次：恢复持久化的主题偏好 */
export function initTheme() {
  if (inited) return
  inited = true
  const saved = localStorage.getItem('nanuk-theme') as ThemeId | null
  const validSaved = saved && (THEME_PACKS.some((x) => x.id === saved) || (saved === 'ink-paper' && localStorage.getItem('nanuk-theme-pack:ink-paper')))
  applyTheme(validSaved ? saved : 'nanuk-night')
}

export function useTheme() {
  function toggleTheme() {
    setTheme(isLight.value ? 'nanuk-night' : 'nanuk-day')
  }
  async function setTheme(id: ThemeId, refreshRemote = false) {
    if (id === 'ink-paper' && (refreshRemote || !localStorage.getItem('nanuk-theme-pack:ink-paper'))) {
      const url = 'https://raw.githubusercontent.com/lunar-landing/nanuk-resources/main/themes/ink-paper/theme.json'
      try { const response = await fetch(url, { signal: AbortSignal.timeout(10000) }); if (response.ok) localStorage.setItem('nanuk-theme-pack:ink-paper', await response.text()) } catch { return }
    }
    localStorage.setItem('nanuk-theme', id)
    localStorage.setItem('codex-theme', id === 'nanuk-day' ? 'light' : 'dark')
    applyTheme(id)
  }
  async function loadMarketplaceThemes() {
    const sources = ['https://raw.githubusercontent.com/lunar-landing/nanuk-resources/main/index.json', 'https://cdn.jsdelivr.net/gh/lunar-landing/nanuk-resources@main/index.json']
    for (const source of sources) {
      try {
        const response = await fetch(source, { signal: AbortSignal.timeout(8000), cache: 'no-store' })
        if (!response.ok) continue
        const data = await response.json()
        const remote = (data.themes ?? []).map((theme: any) => ({ id: theme.id as ThemeId, name: theme.name, source: '资源市场', mode: theme.mode ?? 'light', version: theme.version ?? '1.0.0', preview: theme.description ?? '在线主题' }))
        marketplaceThemes.value = remote
        return remote
      } catch { /* fallback to built-ins when offline */ }
    }
    return []
  }
  return { isLight, activeTheme, toggleTheme, setTheme, themes: computed(() => [...THEME_PACKS, ...marketplaceThemes.value]), loadMarketplaceThemes }
}
