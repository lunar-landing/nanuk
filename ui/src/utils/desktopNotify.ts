/**
 * 定时任务系统通知（仅桌面壳生效）：
 * - 检测：任务 store 每次加载后做快照差分（最近一次运行时间+状态为键），
 *   键变化且落到终态 = 出现新的完成轮次；仅窗口不可见（最小化/遮挡）时弹系统 Toast，
 *   界面可见时静默更新快照不打扰。
 * - 点击：Rust 侧拉起主窗口并回发 nanook-notify-open（携带该轮 sessionId），
 *   此处跳转到对应会话（列表没有则先刷新；文件预览签让位聊天区；设置整栏关闭）。
 * 纯浏览器（serve 模式）无 Tauri 全局：检测与监听都静默跳过。
 */
import { i18n } from '@/i18n'
import { loadNotifyPrefs } from '@/utils/notifyPrefs'
import { usePreviewStore } from '@/stores/preview'
import { useSessionStore } from '@/stores/session'
import { useSettingsStore } from '@/stores/settings'
import type { ScheduleDef, ScheduleRun } from '@/types'

function tauri(): any {
  return (window as any).__TAURI__ ?? (window as any).__TAURI_INTERNALS__
}

function isTauri(): boolean {
  const t = tauri()
  return typeof (t?.core?.invoke ?? t?.invoke) === 'function'
}

/** 每任务快照：id → 「最近一次运行时间|状态」；首轮加载只建基线不通知 */
let baseline = new Map<string, string>()

/** 单条完成轮次 → 系统 Toast（设置页「通知」可整体关闭；驻留档位随设置传递） */
function fireRunToast(def: ScheduleDef, run?: ScheduleRun) {
  if (!isTauri()) return
  const prefs = loadNotifyPrefs()
  if (!prefs.enabled) return
  const t = i18n.global.t
  const invoke = tauri()?.core?.invoke ?? tauri()?.invoke
  const ok = def.lastStatus === 'ok'
  const detail = ((ok ? run?.summary : run?.error) ?? '').trim()
  const status = ok ? t('notify.runOk') : t('notify.runFail')
  try {
    void invoke('notify_task_complete', {
      title: def.title,
      body: detail ? `${status}：${detail}` : status,
      sessionId: run?.sessionId ?? null,
      stay: prefs.stay,
      buttonLabel: prefs.stay === 'sticky' ? t('common.close') : null,
    }).catch(() => {})
  } catch {
    /* 外壳不在或 IPC 不可用：忽略 */
  }
}

/**
 * 聊天回复完成/失败 → 系统 Toast（点击查看跳回该会话）。
 * 摘要取回复首个非空行截 80 字；启用开关与驻留档位读设置页「通知」偏好。
 */
export function notifyChatReply(sid: string, title: string, raw: string, failed = false) {
  if (!isTauri()) return
  const prefs = loadNotifyPrefs()
  if (!prefs.enabled) return
  const t = i18n.global.t
  const invoke = tauri()?.core?.invoke ?? tauri()?.invoke
  const line = raw.split('\n').map((l) => l.trim()).find(Boolean) ?? ''
  const preview = line.length > 80 ? `${line.slice(0, 80)}...` : line
  const status = failed ? t('notify.chatFail') : t('notify.chatDone')
  try {
    void invoke('notify_task_complete', {
      title,
      body: preview ? `${status}：${preview}` : status,
      sessionId: sid,
      stay: prefs.stay,
      buttonLabel: prefs.stay === 'sticky' ? t('common.close') : null,
    }).catch(() => {})
  } catch {
    /* 外壳不在或 IPC 不可用：忽略 */
  }
}

/** 任务 store 加载完成后的差分入口（schedules.load 调用） */
export function diffScheduleRuns(list: ScheduleDef[]) {
  if (!isTauri()) return
  const next = new Map<string, string>()
  const finished: { def: ScheduleDef; run?: ScheduleRun }[] = []
  for (const def of list) {
    const key = `${def.lastRunAt ?? ''}|${def.lastStatus ?? ''}`
    next.set(def.id, key)
    const prev = baseline.get(def.id)
    if (prev !== undefined && prev !== key && (def.lastStatus === 'ok' || def.lastStatus === 'error')) {
      finished.push({ def, run: def.runs[0] })
    }
  }
  baseline = next
  if (!finished.length) return
  for (const { def, run } of finished.slice(0, 3)) fireRunToast(def, run)
}

/**
 * 手动执行（runNow）完成后的补发：后端 /run 等整轮跑完才返回，
 * 差分基线在首次加载时就已是终态、永远等不到转变——轮次确为新增时直接补发。
 */
export function notifyFinishedRun(def: ScheduleDef, run?: ScheduleRun) {
  fireRunToast(def, run)
}

let listening = false

/** 注册通知点击跳转（App 挂载时调用一次；幂等） */
export function startNotifyOpenListener() {
  if (listening) return
  const listen = tauri()?.event?.listen
  if (typeof listen !== 'function') return
  listening = true
  void listen('nanook-notify-open', async (e: { payload?: string | null }) => {
    const sid = typeof e?.payload === 'string' ? e.payload : null
    if (!sid) return
    const sessionStore = useSessionStore()
    if (!sessionStore.sessions.some((s) => s.id === sid)) {
      await sessionStore.loadSessions().catch(() => {})
    }
    if (!sessionStore.sessions.some((s) => s.id === sid)) return // 该轮会话已删除
    if (usePreviewStore().tabs.length) usePreviewStore().hidden = true // 文件签让位聊天区
    useSettingsStore().close()
    sessionStore.switchTo(sid)
  })
}
