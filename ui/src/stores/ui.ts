import { defineStore } from 'pinia'
import type { UpdateMeta } from '@/utils/desktopUpdate'
import { useSettingsStore } from '@/stores/settings'
import { useMaterialsStore } from '@/stores/materials'
import { useSchedulesStore } from '@/stores/schedules'

/** Toast 种类：info=中性 / success=完成 / error=失败（error 驻留更久） */
export type ToastKind = 'info' | 'success' | 'error'

export interface ToastItem {
  id: number
  kind: ToastKind
  text: string
  /** 次行补充说明（如导入汇总的篇名列表），弱色小字 */
  sub?: string
}

/** 站内确认对话框选项（替代 window.confirm；destructive 场景 danger=true 红色确认钮） */
export interface ConfirmOptions {
  title: string
  message?: string
  confirmText?: string
  cancelText?: string
  danger?: boolean
}

/** 确认框 state 只持有按钮文案（标题/正文/danger 单独存，便于覆盖默认值） */
interface ConfirmState {
  confirmText: string
  cancelText: string
}

const CONFIRM_DEFAULTS: ConfirmState = {
  confirmText: '',
  cancelText: '',
}

let seq = 0

/**
 * 全局 UI 反馈单例：toast 队列 + 站内确认对话框。
 * 替换散落的 window.alert / window.confirm（原生弹窗与全站质感割裂、阻塞 UI）；
 * 非 setup 上下文可直接 useUiStore() 调用（pinia 已激活）。
 */
export const useUiStore = defineStore('ui', {
  state: () => ({
    toasts: [] as ToastItem[],
    confirmOpen: false,
    confirmOpts: { ...CONFIRM_DEFAULTS } as ConfirmState,
    /** 需要我整栏视图开合（全会话 ask_user/审批事件聚合） */
    needsmeOpen: false,
    confirmTitle: '',
    confirmMessage: '',
    confirmDanger: false,
    /** 未决确认的 resolve（confirmOpen=true 期间非空；函数存于 state 仅作持有，无响应式语义） */
    confirmResolve: null as ((v: boolean) => void) | null,
    /** 输入框预填草稿（编辑重发通道）：{ sid, text } 由输入区组件 watch 消费（取走即清） */
    inputDraft: null as { sid: string; text: string } | null,
    /** 编辑重发待截断标记：点「编辑」只预填不动历史；真正发送时才按 userIndex 截断（防误点即毁史） */
    pendingEdit: null as { sid: string; msgId: string; userIndex: number } | null,
    /**
     * 待装新版本元信息（非 null = 设置按钮挂角标）：启动后台检查命中（nanuk-update-available）
     * 与设置页手动检查命中都写入；安装启动或复查已最新时清除。持久态替代 8s toast 的「看完即忘」。
     */
    updateAvailable: null as UpdateMeta | null,
  }),

  actions: {
    /** 待装新版本写入/清除（null=清除）：设置按钮角标与关于页卡片共用此单一状态源 */
    setUpdateAvailable(meta: UpdateMeta | null) {
      this.updateAvailable = meta
    },
    /** 打开需要我（互斥收起设置/资料/任务整栏） */
    openNeedsMe() {
      useSettingsStore().close()
      useMaterialsStore().closeView()
      useSchedulesStore().closeView()
      this.needsmeOpen = true
    },
    closeNeedsMe() {
      this.needsmeOpen = false
    },
    /** 入队 toast（同屏最多 4 条，超出挤掉最旧；默认 2.6s 自动消失，error 4s）；sub 为弱色次行 */
    toast(kind: ToastKind, text: string, ttl?: number, sub?: string) {
      const id = ++seq
      const stay = ttl ?? (kind === 'error' ? 4000 : 2600)
      this.toasts.push({ id, kind, text, sub })
      if (this.toasts.length > 4) this.toasts.shift()
      setTimeout(() => this.dismiss(id), stay)
    },

    info(text: string, sub?: string) {
      this.toast('info', text, undefined, sub)
    },
    success(text: string, sub?: string) {
      this.toast('success', text, undefined, sub)
    },
    error(text: string, sub?: string) {
      this.toast('error', text, undefined, sub)
    },

    dismiss(id: number) {
      const idx = this.toasts.findIndex((t) => t.id === id)
      if (idx >= 0) this.toasts.splice(idx, 1)
    },

    /** 站内确认：resolve(true)=确认 / false=取消（Esc、遮罩点击、取消钮）。同一时刻仅一个（后到覆盖前到并取消前者） */
    confirm(opts: ConfirmOptions): Promise<boolean> {
      // 若已有未决确认，先按取消结清，避免悬挂 promise
      if (this.confirmOpen) this.settle(false)
      this.confirmTitle = opts.title
      this.confirmMessage = opts.message ?? ''
      this.confirmDanger = opts.danger ?? false
      this.confirmOpts = {
        ...CONFIRM_DEFAULTS,
        confirmText: opts.confirmText ?? '',
        cancelText: opts.cancelText ?? '',
      }
      this.confirmOpen = true
      return new Promise<boolean>((resolve) => {
        this.confirmResolve = resolve
      })
    },

    /** 结算确认框（AppConfirm 按钮/Esc 调用） */
    settle(result: boolean) {
      this.confirmOpen = false
      const resolve = this.confirmResolve
      this.confirmResolve = null
      resolve?.(result)
    },

    /** 投放输入框预填（编辑重发）；输入区组件按 sid 认领 */
    prefill(sid: string, text: string) {
      this.inputDraft = { sid, text }
    },

    /** 认领预填（sid 匹配才给，取走即清）；不匹配返回 null */
    takeDraft(sid: string): string | null {
      if (this.inputDraft && this.inputDraft.sid === sid) {
        const text = this.inputDraft.text
        this.inputDraft = null
        return text
      }
      return null
    },

    /** 进入编辑态：记录待截断目标（发送时才真正截断） */
    beginEdit(sid: string, msgId: string, userIndex: number) {
      this.pendingEdit = { sid, msgId, userIndex }
    },

    /** 清除编辑态：切会话/清空输入即放弃编辑（历史不动） */
    clearEdit(sid?: string) {
      if (!this.pendingEdit) return
      if (!sid || this.pendingEdit.sid === sid) this.pendingEdit = null
    },
  },
})
