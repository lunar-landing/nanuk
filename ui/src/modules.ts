import type { Component } from 'vue'
import NeedsMeView from '@/components/NeedsMeView.vue'
import SchedulesView from '@/components/schedules/SchedulesView.vue'
import MaterialsView from '@/components/materials/MaterialsView.vue'
import { useUiStore } from '@/stores/ui'
import { useSchedulesStore } from '@/stores/schedules'
import { useMaterialsStore } from '@/stores/materials'

/**
 * 模块注册表（plugin-spec-v0 坑位 1/2：导航项 + 整栏视图）。
 * NavRail 与 App 均由此渲染——新增模块在此加一行，导航与视图挂载自动生效。
 * 后台接口（坑位 3）与模型工具（坑位 4）的登记在后端 src/server/modules/（/api/modules 可自省）。
 */
export interface UiModule {
  id: string
  icon: string
  label: string
  /** 插件管理页的一句话描述 */
  desc: string
  view: Component
  /** 视图是否打开（读 store，模板内响应式生效） */
  isOpen(): boolean
  open(): void
  close(): void
}

export const uiModules: UiModule[] = [
  {
    id: 'needsme',
    icon: 'bell',
    label: '需要我',
    desc: '全会话的 ask_user 反问与审批事件聚合：待处理/已完成两态，一处看、一键去处理',
    view: NeedsMeView,
    isOpen: () => useUiStore().needsmeOpen,
    open: () => useUiStore().openNeedsMe(),
    close: () => useUiStore().closeNeedsMe(),
  },
  {
    id: 'schedules',
    icon: 'clock',
    label: '自动化',
    desc: '定时任务中心：把重复的事交给时间，到点自动运行、结果回到会话',
    view: SchedulesView,
    isOpen: () => useSchedulesStore().open,
    open: () => useSchedulesStore().openView(),
    close: () => useSchedulesStore().closeView(),
  },
  {
    id: 'materials',
    icon: 'book',
    label: '资料库',
    desc: '本地知识库：文档上传转换（md/PDF/Word/HTML）、文章树与阅读检索',
    view: MaterialsView,
    isOpen: () => useMaterialsStore().open,
    open: () => useMaterialsStore().openView(),
    close: () => useMaterialsStore().closeView(),
  },
]
