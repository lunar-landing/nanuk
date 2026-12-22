/**
 * 外部界面型插件主题适配（plugin-spec ui 坑位）：宿主向同源插件 iframe 注入
 * 官方主题变量表（与 webpage.ts 内置预览页同一色板），并在主题切换时实时同步。
 * 插件页样式使用 var(--bg) 等约定变量名即自动适配日/夜两态；另广播
 * postMessage({type:'qualia-theme', light}) 供插件做自定义联动。
 */

export const PLUGIN_FRAME_SELECTOR = 'iframe[data-nanuk-plugin]'

const STYLE_ID = 'nanuk-theme-vars'
const LIGHT_CLASS = 'nanuk-light'

const THEME_VARS_CSS = `
:root {
  color-scheme: dark;
  --bg: #0d0f16; --card: #14161c; --text: #e4e9f2; --sub: #8f97ae; --muted: #4f566b;
  --border: rgba(255, 255, 255, 0.08); --hover: rgba(255, 255, 255, 0.04);
  --accent: #b3a8ff; --scrollbar: #2e3546;
}
:root.${LIGHT_CLASS} {
  color-scheme: light;
  --bg: #ffffff; --card: #ffffff; --text: #1e232e; --sub: #5f6883; --muted: #8f97ae;
  --border: rgba(0, 0, 0, 0.09); --hover: rgba(0, 0, 0, 0.04);
  --accent: #7c6cf0; --scrollbar: #cbd0db;
}
`

function currentLight(): boolean {
  return localStorage.getItem('codex-theme') === 'light'
}

/** 单个插件 iframe：注入变量表（缺则补）+ 同步明暗类 + postMessage 通知 */
function applyPluginFrame(frame: HTMLIFrameElement, light: boolean) {
  try {
    const doc = frame.contentDocument
    if (!doc) return
    if (!doc.getElementById(STYLE_ID)) {
      const style = doc.createElement('style')
      style.id = STYLE_ID
      style.textContent = THEME_VARS_CSS
      doc.head.appendChild(style)
    }
    doc.documentElement.classList.toggle(LIGHT_CLASS, light)
  } catch {
    /* 非同源或文档未就绪：跳过 */
  }
  frame.contentWindow?.postMessage({ type: 'qualia-theme', light }, '*')
}

/** iframe load 事件接入点：以当前主题初始化注入 */
export function onPluginFrameLoad(e: Event) {
  const frame = e.target as HTMLIFrameElement | null
  if (frame) applyPluginFrame(frame, currentLight())
}

/** 全量同步所有插件 iframe（theme.ts apply 在主题切换时调用） */
export function syncPluginFrames(light: boolean) {
  document.querySelectorAll<HTMLIFrameElement>(PLUGIN_FRAME_SELECTOR).forEach((frame) => {
    applyPluginFrame(frame, light)
  })
}
