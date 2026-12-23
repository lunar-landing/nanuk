import { ref } from 'vue'

const THEME_KEY = 'nanuk-site-theme'
const theme = ref('dark')

function apply() {
  document.documentElement.classList.toggle('dark', theme.value === 'dark')
}

export function initTheme() {
  let q = null
  try { q = new URLSearchParams(location.search).get('theme') } catch {}
  let saved = null
  try { saved = localStorage.getItem(THEME_KEY) } catch {}
  theme.value = q || saved || 'light'
  apply()
  // 旧站口径：?theme= 覆盖同样写入持久化
  try { localStorage.setItem(THEME_KEY, theme.value) } catch {}
}

export function useTheme() {
  function toggle() {
    theme.value = theme.value === 'dark' ? 'light' : 'dark'
    apply()
    try { localStorage.setItem(THEME_KEY, theme.value) } catch {}
  }
  return { theme, toggle }
}
