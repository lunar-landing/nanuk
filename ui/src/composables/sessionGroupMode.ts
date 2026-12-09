import { ref } from 'vue'

// 会话列表分组模式（对齐 chatView.ts 约定：模块级单例 + localStorage 持久化）
// 'time' = 通用：时间线分组（今天/昨天/7天内/更早，现状）；
// 'workspace' = 编码：按绑定工作空间归堆（组序=组内最近活跃）。
// 设置弹窗「个性」页切换，ConversationList 按模式重算分组。

export type SessionGroupMode = 'time' | 'workspace'

const STORAGE_KEY = 'codex-session-group'

const mode = ref<SessionGroupMode>('time')
let inited = false

function restore(): SessionGroupMode {
  try {
    return localStorage.getItem(STORAGE_KEY) === 'workspace' ? 'workspace' : 'time'
  } catch {
    return 'time'
  }
}

/** 应用启动时调用一次：恢复持久化的分组偏好 */
export function initSessionGroupMode() {
  if (inited) return
  inited = true
  mode.value = restore()
}

export function useSessionGroupMode() {
  /** 直接指定分组模式（设置弹窗「个性」页用）：同值静默返回，避免无谓写存储 */
  function setMode(m: SessionGroupMode) {
    if (mode.value === m) return
    mode.value = m
    try {
      localStorage.setItem(STORAGE_KEY, m)
    } catch {
      /* 隐私模式等存储失败时仅内存生效 */
    }
  }
  return { mode, setMode }
}
