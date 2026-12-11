/**
 * 桌面通知偏好（仅桌面壳消费，浏览器 serve 模式无系统通知）：
 * enabled=完成事件是否弹 Toast；stay=驻留模式（short≈5秒 / long≈25秒 / sticky=常驻到手动关闭）。
 * localStorage['codex-notify'] 持久化（同主题/语言偏好口径）；设置页「通知」tab 读写，通知触发时现读现用。
 */
export type NotifyStay = 'short' | 'long' | 'sticky'

export interface NotifyPrefs {
  enabled: boolean
  stay: NotifyStay
}

const KEY = 'codex-notify'

const DEFAULTS: NotifyPrefs = { enabled: true, stay: 'short' }

export function loadNotifyPrefs(): NotifyPrefs {
  try {
    const raw = localStorage.getItem(KEY)
    if (!raw) return { ...DEFAULTS }
    const parsed = JSON.parse(raw) as Partial<NotifyPrefs>
    return {
      enabled: typeof parsed.enabled === 'boolean' ? parsed.enabled : DEFAULTS.enabled,
      stay: parsed.stay === 'long' || parsed.stay === 'sticky' ? parsed.stay : 'short',
    }
  } catch {
    return { ...DEFAULTS }
  }
}

export function saveNotifyPrefs(prefs: NotifyPrefs) {
  localStorage.setItem(KEY, JSON.stringify(prefs))
}
