import { computed, ref } from 'vue'

// 全局主题只保留深色、浅色和跟随系统三种偏好。
// hljs 高亮主题在构建期取本地资源（无 CDN），按实际明暗状态动态切换。
import hljsDarkUrl from 'highlight.js/styles/github-dark.css?url'
import hljsLightUrl from 'highlight.js/styles/github.css?url'
import { syncPluginFrames } from '@/utils/pluginTheme'

export type ThemeId = 'nanuk-night' | 'nanuk-day' | 'system'
type ThemePack = {
  id: ThemeId
  name: string
  source: '内置'
  mode: 'dark' | 'light' | 'system'
  version: string
  preview: string
}

export const THEME_PACKS: ThemePack[] = [
  { id: 'nanuk-night', name: '深色主题', source: '内置', mode: 'dark', version: '1.0.0', preview: '深色默认主题' },
  { id: 'nanuk-day', name: '浅色主题', source: '内置', mode: 'light', version: '1.0.0', preview: '明亮默认主题' },
  { id: 'system', name: '跟随系统', source: '内置', mode: 'system', version: '1.0.0', preview: '跟随操作系统的外观设置' },
]

const activeTheme = ref<ThemeId>('nanuk-night')
const isLight = ref(false)
let inited = false
let themeTransitionTimer: number | undefined
const systemScheme = typeof window !== 'undefined' && window.matchMedia
  ? window.matchMedia('(prefers-color-scheme: light)')
  : null

function systemPrefersLight() {
  return systemScheme?.matches ?? false
}

function effectiveLight(id: ThemeId) {
  return id === 'system' ? systemPrefersLight() : id === 'nanuk-day'
}

function clearLegacyThemePacks() {
  for (let i = localStorage.length - 1; i >= 0; i--) {
    const key = localStorage.key(i)
    if (key?.startsWith('nanuk-theme-pack:')) localStorage.removeItem(key)
  }
}

function applyTheme(id: ThemeId) {
  const light = effectiveLight(id)
  activeTheme.value = id
  isLight.value = light

  // data-theme 表示当前实际明暗状态，偏好本身仍保存在 activeTheme/localStorage。
  document.body.dataset.theme = light ? 'nanuk-day' : 'nanuk-night'
  for (const key of [
    '--bg-app', '--bg-card', '--bg-surface', '--bg-sidebar', '--bg-hover', '--bg-active', '--bg-input',
    '--text-primary', '--text-secondary', '--text-muted', '--border-color', '--border-line-2',
    '--accent', '--accent-ink', '--accent-light', '--link', '--input-border',
  ]) document.body.style.removeProperty(key)
  document.body.style.setProperty('--theme-background-image', 'none')
  document.body.classList.remove('theme-pack')
  document.body.classList.toggle('light-theme', light)

  const link = document.getElementById('hljsTheme') as HTMLLinkElement | null
  if (link) link.href = light ? hljsLightUrl : hljsDarkUrl

  // 通知浏览器 Tab 内的预览页（搜索结果/阅读模式/技能详情页）同步主题。
  document.querySelectorAll<HTMLIFrameElement>('.ws-preview-frame').forEach((frame) => {
    frame.contentWindow?.postMessage({ type: 'qualia-theme', light }, '*')
  })
  syncPluginFrames(light)

  // 桌面外壳（Tauri）同步标题栏/窗口底色；纯浏览器环境静默跳过。
  const tauri = (window as any).__TAURI__ ?? (window as any).__TAURI_INTERNALS__
  const invoke = tauri?.core?.invoke ?? tauri?.invoke
  if (typeof invoke === 'function') {
    try {
      invoke('set_shell_theme', { light, inkPaper: false }).catch(() => {})
    } catch {
      /* 外壳不在或 IPC 不可用：忽略 */
    }
  }
}

function onSystemPreferenceChange() {
  if (activeTheme.value !== 'system') return
  document.body.classList.add('theme-switching')
  applyTheme('system')
  if (themeTransitionTimer) window.clearTimeout(themeTransitionTimer)
  themeTransitionTimer = window.setTimeout(() => document.body.classList.remove('theme-switching'), 420)
}

/** 应用启动时调用一次：恢复深色、浅色或跟随系统偏好。 */
export function initTheme() {
  if (inited) return
  inited = true
  clearLegacyThemePacks()
  const saved = localStorage.getItem('nanuk-theme')
  const validSaved: ThemeId = saved === 'nanuk-day' || saved === 'nanuk-night' || saved === 'system'
    ? saved
    : saved ? 'system' : 'nanuk-night'
  if (saved !== validSaved) localStorage.setItem('nanuk-theme', validSaved)
  localStorage.setItem('codex-theme', effectiveLight(validSaved) ? 'light' : 'dark')
  systemScheme?.addEventListener('change', onSystemPreferenceChange)
  applyTheme(validSaved)
}

export function useTheme() {
  function toggleTheme() {
    setTheme(isLight.value ? 'nanuk-night' : 'nanuk-day')
  }

  async function setTheme(id: ThemeId) {
    if (!THEME_PACKS.some((theme) => theme.id === id)) return
    localStorage.setItem('nanuk-theme', id)
    localStorage.setItem('codex-theme', id === 'system' ? (systemPrefersLight() ? 'light' : 'dark') : id === 'nanuk-day' ? 'light' : 'dark')
    document.body.classList.add('theme-switching')
    applyTheme(id)
    if (themeTransitionTimer) window.clearTimeout(themeTransitionTimer)
    themeTransitionTimer = window.setTimeout(() => document.body.classList.remove('theme-switching'), 420)
  }

  return { isLight, activeTheme, toggleTheme, setTheme, themes: computed(() => THEME_PACKS) }
}
