import { ref } from 'vue'

/**
 * 全局搜索面板开合（模块级单例，对齐 theme.ts / chatView.ts 约定）：
 * 侧栏「全局搜索」菜单行与 Ctrl+K 快捷键共用同一状态；组件挂载在 App 层（Teleport 面板）。
 */
const open = ref(false)

export function useCommandPalette() {
  function show() {
    open.value = true
  }
  function hide() {
    open.value = false
  }
  function toggle() {
    open.value = !open.value
  }
  return { open, show, hide, toggle }
}
