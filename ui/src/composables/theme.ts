import { computed, ref } from 'vue'

// 全局明暗主题（沿用旧实现约定：body.light-theme + localStorage['codex-theme']）
// hljs 高亮主题在构建期取本地资源（无 CDN），按主题动态切换 link href
// 2026-09 墨线加重定稿：atom-one → GitHub 官方色板；函数/类名的紫色由 index.css 去紫化覆盖接管
import hljsDarkUrl from 'highlight.js/styles/github-dark.css?url'
import hljsLightUrl from 'highlight.js/styles/github.css?url'
import { syncPluginFrames } from '@/utils/pluginTheme'

export type ThemeId = string
type ThemePack = {
  id: ThemeId
  name: string
  source: string
  mode: string
  version: string
  preview: string
  previewUrl?: string
  downloadUrl?: string
  backgroundUrl?: string
}
export const THEME_PACKS: ThemePack[] = [
  { id: 'nanuk-night' as ThemeId, name: '夜间主题', source: '内置', mode: 'dark', version: '1.0.0', preview: '深色默认主题' },
  { id: 'nanuk-day' as ThemeId, name: '日间主题', source: '内置', mode: 'light', version: '1.0.0', preview: '明亮默认主题' },
]
const marketplaceThemes = ref<ThemePack[]>([])
const activeTheme = ref<ThemeId>('nanuk-night')
const isLight = ref(false)
let inited = false
let themeTransitionTimer: number | undefined

function isNewerVersion(remote: string, local: string) {
  const r = remote.split('.').map(Number)
  const l = local.split('.').map(Number)
  for (let i = 0; i < 3; i++) {
    if ((r[i] || 0) !== (l[i] || 0)) return (r[i] || 0) > (l[i] || 0)
  }
  return false
}

function readPackage(id: ThemeId): any | null {
  try { return JSON.parse(localStorage.getItem(`nanuk-theme-pack:${id}`) || 'null') } catch { return null }
}

function applyTheme(id: ThemeId, manifest: any | null = readPackage(id)) {
  activeTheme.value = id
  const light = id !== 'nanuk-night' && manifest?.mode !== 'dark'
  isLight.value = light
  document.body.dataset.theme = id
  const colors = manifest?.colors
  if (colors) {
    const vars: Record<string, string> = {
      '--bg-app': colors.window, '--bg-card': colors.surface, '--bg-surface': colors.surface,
      '--bg-sidebar': colors.sidebar, '--bg-hover': colors.hover || colors.surface,
      '--bg-active': colors.active || colors.hover || colors.surface, '--bg-input': colors.input || colors.surface,
      '--text-primary': colors.text, '--text-secondary': colors.muted || colors.text,
      '--text-muted': colors.muted || colors.text, '--border-color': colors.border,
      '--border-line-2': colors.border, '--accent': colors.accent,
      '--accent-ink': colors.accentInk || '#ffffff', '--accent-light': colors.accent,
      '--link': colors.accent,
    }
    for (const [key, value] of Object.entries(vars)) document.body.style.setProperty(key, value)
  } else {
    for (const key of ['--bg-app','--bg-card','--bg-surface','--bg-sidebar','--bg-hover','--bg-active','--bg-input','--text-primary','--text-secondary','--text-muted','--border-color','--border-line-2','--accent','--accent-ink','--accent-light','--link']) document.body.style.removeProperty(key)
  }
  const background = id === 'ink-paper'
    ? "url('/themes/ink-paper/background.png')"
    : manifest?.backgroundUrl ? `url("${manifest.backgroundUrl}")` : 'none'
  document.body.style.setProperty('--theme-background-image', background)
  document.body.classList.toggle('theme-pack', Boolean(colors))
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
      invoke('set_shell_theme', {
        light,
        inkPaper: id === 'ink-paper',
        // The native title bar is part of the theme pack. Passing the same
        // surface colors used by the sidebar keeps the shell and the app in
        // one visual system after a remote theme is enabled.
        windowColor: colors?.window,
        captionColor: colors?.sidebar || colors?.window,
      }).catch(() => {})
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
  const validSaved = saved && (THEME_PACKS.some((x) => x.id === saved) || localStorage.getItem(`nanuk-theme-pack:${saved}`))
  applyTheme(validSaved ? saved : 'nanuk-night')
}

export function useTheme() {
  function toggleTheme() {
    setTheme(isLight.value ? 'nanuk-night' : 'nanuk-day')
  }
  async function setTheme(id: ThemeId, refreshRemote = false) {
    const pack = marketplaceThemes.value.find((item) => item.id === id)
    if (id === 'ink-paper' || pack) {
      const cached = readPackage(id)
      if (refreshRemote || !cached) {
        const url = pack?.downloadUrl || 'https://raw.githubusercontent.com/lunar-landing/nanuk-resources/refs/heads/main/themes/ink-paper/theme.json'
        try {
          const response = await fetch(url, { signal: AbortSignal.timeout(10000), cache: 'no-store' })
          if (!response.ok) return
          const manifest = await response.json()
          manifest.backgroundUrl = pack?.backgroundUrl || `https://raw.githubusercontent.com/lunar-landing/nanuk-resources/refs/heads/main/themes/${id}/${manifest.assets?.background || 'background.png'}`
          localStorage.setItem(`nanuk-theme-pack:${id}`, JSON.stringify(manifest))
        } catch { return }
      }
    }
    localStorage.setItem('nanuk-theme', id)
    localStorage.setItem('codex-theme', id === 'nanuk-day' ? 'light' : 'dark')
    document.body.classList.add('theme-switching')
    applyTheme(id, readPackage(id))
    if (themeTransitionTimer) window.clearTimeout(themeTransitionTimer)
    themeTransitionTimer = window.setTimeout(() => document.body.classList.remove('theme-switching'), 420)
  }
  async function loadMarketplaceThemes() {
    const sources = ['https://raw.githubusercontent.com/lunar-landing/nanuk-resources/refs/heads/main/index.json', 'https://cdn.jsdelivr.net/gh/lunar-landing/nanuk-resources@main/index.json']
    for (const source of sources) {
      try {
        const response = await fetch(`${source}?v=${Date.now()}`, { signal: AbortSignal.timeout(8000), cache: 'no-store' })
        if (!response.ok) continue
        const data = await response.json()
        const normalizeResourceUrl = (url: string | undefined) => url?.replace('/nanuk-resources/main/', '/nanuk-resources/refs/heads/main/')
        const withVersion = (url: string | undefined, version: string) => {
          if (!url) return undefined
          const normalized = normalizeResourceUrl(url) || url
          return `${normalized}${normalized.includes('?') ? '&' : '?'}v=${encodeURIComponent(version)}`
        }
        const remote = (data.themes ?? []).map((theme: any) => ({
          id: theme.id as ThemeId, name: theme.name, source: '资源市场', mode: theme.mode ?? 'light',
          version: theme.version ?? '1.0.0', preview: theme.description ?? '在线主题',
          previewUrl: withVersion(theme.previewUrl, theme.version ?? '1.0.0'),
          downloadUrl: normalizeResourceUrl(theme.downloadUrl),
          backgroundUrl: withVersion(`https://raw.githubusercontent.com/lunar-landing/nanuk-resources/refs/heads/main/${theme.path || `themes/${theme.id}`}/${theme.assets?.background || 'background.png'}`, theme.version ?? '1.0.0'),
        }))
        marketplaceThemes.value = remote
        // Refresh an active downloaded pack in the background. This makes a
        // published theme update take effect after restarting the desktop app,
        // without requiring the user to open Settings first.
        const activePack = remote.find((item: ThemePack) => item.id === activeTheme.value)
        const cached = readPackage(activeTheme.value)
        if (activePack && cached?.version && isNewerVersion(activePack.version, cached.version)) {
          await setTheme(activeTheme.value, true)
        }
        return remote
      } catch { /* fallback to built-ins when offline */ }
    }
    return []
  }
  return { isLight, activeTheme, toggleTheme, setTheme, themes: computed(() => [...THEME_PACKS, ...marketplaceThemes.value]), loadMarketplaceThemes }
}
