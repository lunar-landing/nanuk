/**
 * 桌面应用在线更新（装包版专用）：
 * - 检查/安装走桌面壳自定义命令（Rust 侧 updater 插件：拉 GitHub 更新清单 → ed25519 验签 →
 *   下载签名安装包 → NSIS 静默升级 → 重启新版本）；下载进度经 nanuk-update-progress 事件回推。
 * - 启动后台检查命中新版本时，Rust 推 nanuk-update-available，此处转 toast 引导去 设置→关于。
 * - 纯浏览器（serve 模式）无 Tauri 全局：检测/监听全部静默跳过（走手动下载安装包的路子）。
 */
import { i18n } from '@/i18n'
import { useUiStore } from '@/stores/ui'

export interface UpdateMeta {
  version: string
  notes: string
  currentVersion: string
}

function tauri(): any {
  return (window as any).__TAURI__ ?? (window as any).__TAURI_INTERNALS__
}

/** 是否跑在桌面壳里（决定「关于」页是否渲染更新卡片） */
export function isDesktopShell(): boolean {
  const t = tauri()
  return typeof (t?.core?.invoke ?? t?.invoke) === 'function'
}

/** 手动检查（设置→关于「检查更新」钮）：命中返回新版本元信息，null = 已是最新 */
export async function checkUpdate(): Promise<UpdateMeta | null> {
  const t = tauri()
  const invoke = t?.core?.invoke ?? t?.invoke
  return (await invoke('update_check')) as UpdateMeta | null
}

/** 下载并安装（NSIS 静默升级 + 重启）：onProgress 收百分比（total 缺失时 null = 未知大小） */
export async function installUpdate(onProgress?: (pct: number | null) => void): Promise<void> {
  const t = tauri()
  const invoke = t?.core?.invoke ?? t?.invoke
  // 先挂进度监听再发起（安装完成后进程会被替换，unlisten 仅在异常路径执行）
  const unlisten: Promise<() => void> | undefined = t?.event?.listen
    ? Promise.resolve(
        t.event.listen('nanuk-update-progress', (e: { payload?: { downloaded: number; total: number | null } }) => {
          const p = e?.payload
          if (!p || !onProgress) return
          onProgress(p.total ? Math.min(100, Math.round((p.downloaded / p.total) * 100)) : null)
        }),
      )
    : undefined
  try {
    await invoke('update_install')
  } finally {
    ;(await unlisten)?.()
  }
}

let listening = false

/** 注册启动「发现新版本」监听（App 挂载时调用一次；幂等） */
export function startUpdateListener() {
  if (listening || !isDesktopShell()) return
  const listen = tauri()?.event?.listen
  if (typeof listen !== 'function') return
  listening = true
  void listen('nanuk-update-available', (e: { payload?: UpdateMeta }) => {
    const m = e?.payload
    if (!m) return
    const t = i18n.global.t
    // 持久角标：toast 8s 即逝不够醒目，状态挂 ui store → 设置按钮常驻绿点直到安装/复查最新
    useUiStore().setUpdateAvailable(m)
    useUiStore().toast('info', t('update.availableToast', { v: m.version }), 8000, t('update.availableToastSub'))
  })
}
