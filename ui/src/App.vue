<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import NavRail from '@/components/NavRail.vue'
import SidebarArea from '@/components/SidebarArea.vue'
import ChatArea from '@/components/ChatArea.vue'
import ChatTerminal from '@/components/ChatTerminal.vue'
import WorkspacePanel from '@/components/WorkspacePanel.vue'
import FileTabsView from '@/components/FileTabsView.vue'
import MaterialsView from '@/components/materials/MaterialsView.vue'
import SchedulesView from '@/components/schedules/SchedulesView.vue'
import NeedsMeView from '@/components/NeedsMeView.vue'
import ScheduleDialog from '@/components/schedules/ScheduleDialog.vue'
import SkillsView from '@/components/skills/SkillsView.vue'
import MemoryView from '@/components/memory/MemoryView.vue'
import WorkspaceSwitcher from '@/components/WorkspaceSwitcher.vue'
import Lightbox from '@/components/Lightbox.vue'
import SettingsPage from '@/components/SettingsPage.vue'
import CommandPalette from '@/components/CommandPalette.vue'
import AppToast from '@/components/ui/AppToast.vue'
import AppConfirm from '@/components/ui/AppConfirm.vue'
import { initTheme } from '@/composables/theme'
import { initChatView, useChatView } from '@/composables/chatView'
import { initSessionGroupMode } from '@/composables/sessionGroupMode'
import { startNotifyOpenListener } from '@/utils/desktopNotify'
import { startUpdateListener } from '@/utils/desktopUpdate'
import OnboardingWizard from '@/components/OnboardingWizard.vue'
import { useWorkspaceStore } from '@/stores/workspace'
import { useConfigStore } from '@/stores/config'
import { useSessionStore } from '@/stores/session'
import { useSchedulesStore } from '@/stores/schedules'
import { useMaterialsStore } from '@/stores/materials'
import { useSettingsStore } from '@/stores/settings'
import { usePreviewStore } from '@/stores/preview'
import { useUiStore } from '@/stores/ui'

/** 设置模式：侧栏切菜单 + 会话区域渲染设置页（stores/settings.ts）；tab = 全局搜索技能项等 deep-link 目标页 */
const settings = useSettingsStore()
function onOpenSettings(tab?: string) {
  settings.show(tab)
}
/** 聊天区视图模式（气泡/终端，localStorage 持久化） */
const { view: chatView } = useChatView()

const wsStore = useWorkspaceStore()
const schedStore = useSchedulesStore()
const matStore = useMaterialsStore()
const uiStore = useUiStore()
/** 自动化/资料库/需要我整栏视图打开时隐藏会话侧栏，让视图从导航栏右缘铺开（设置模式侧栏保留二级菜单） */
const sidebarVisible = computed(() => !schedStore.open && !matStore.open && !uiStore.needsmeOpen)
/** 聊天位文件预览：有签即占住聊天区位置（FileTabsView），签全关回到聊天 */
const preview = usePreviewStore()

/** 首启向导（品牌主视觉版）：模型未配置时全屏拉起；跳过落 sessionStorage 本会话不再弹 */
const showOnboarding = ref(false)
const { t } = useI18n()

onMounted(async () => {
  initTheme()
  initChatView()
  initSessionGroupMode()
  startNotifyOpenListener() // 桌面壳：系统通知点击 → 拉起窗口跳对应会话
  startUpdateListener() // 桌面壳：启动检查命中新版本 → toast 引导去 设置→关于
  // 桌面壳：宠物右键菜单「宠物设置」→ 打开设置页并切到宠物 tab
  const petListen = ((window as any).__TAURI__ ?? (window as any).__TAURI_INTERNALS__)?.event?.listen
  if (typeof petListen === 'function') {
    void petListen('nanuk-open-pet-settings', () => {
      settings.open = true
      settings.tab = 'pet'
    })
  }

  const config = useConfigStore()
  const sessionStore = useSessionStore()

  // 并行加载配置与会话列表与任务列表（失败不阻塞主界面；任务列表驱动会话列表时钟标识与 30s 轮询）
  await Promise.allSettled([config.loadAll(), sessionStore.loadSessions(), schedStore.load()])

  // 旧版 loadSessions：自动选中第一个会话；列表为空落到欢迎态
  if (!sessionStore.currentSessionId) {
    const first = sessionStore.sessions[0]
    if (first) sessionStore.switchTo(first.id)
  }

  // 首启向导：模型未配置 → 品牌主视觉向导（本会话跳过则不再弹，直接落欢迎态）
  if (!config.modelReady) {
    if (sessionStorage.getItem('qualia.onboardSkip') !== '1') showOnboarding.value = true
  }
})

function onOnboardDone() {
  showOnboarding.value = false
  useUiStore().toast('success', t('ob.doneToast'))
}
function onOnboardSkip() {
  showOnboarding.value = false
  sessionStorage.setItem('qualia.onboardSkip', '1')
  useUiStore().toast('info', t('ob.skipToast'), 6000)
}
</script>

<template>
  <div class="app">
    <!-- 首启向导：模型未配置时全屏拉起（品牌主视觉版，跳过落 sessionStorage 本会话不再弹） -->
    <OnboardingWizard v-if="showOnboarding" @done="onOnboardDone" @skip="onOnboardSkip" />

    <!-- 左侧 60px 导航栏：功能入口逐个上架（工作台 = 主工作视图） -->
    <NavRail />

    <!-- 侧栏（会话库 ⇄ 设置菜单双模式 + 底部入口行）；自动化/资料库整栏视图打开时隐藏让位；
         设置 deep-link（全局搜索技能项 → 技能页）经 settings.show(tab) -->
    <SidebarArea v-show="sidebarVisible" />

    <!-- MAIN：内容层内聊天区与工作区面板水平排列（对齐旧版 .main-content > .steps-panel） -->
    <div class="main">
      <div class="main-content">
        <!-- 聊天区双组件并存（v-show 保活：切换不卸载，输入草稿与后台流不断）；预览签打开且未收起时让位 -->
        <ChatArea v-show="chatView !== 'terminal' && preview.chatVisible" />
        <ChatTerminal v-show="chatView === 'terminal' && preview.chatVisible" />
        <!-- 聊天位文件预览：多签查看工作区文件/内联页/网页，签全关回到聊天 -->
        <FileTabsView />
        <WorkspacePanel />
        <!-- 资料整栏视图：覆盖聊天区 + 工作区面板（内部随 materials store 开合） -->
        <MaterialsView />
        <!-- 定时任务中心：同款整栏覆盖视图（内部随 schedules store 开合） -->
        <SchedulesView />
        <!-- 需要我整栏视图：全会话 ask_user/审批事件聚合（待处理/已完成两态） -->
        <NeedsMeView />
        <!-- 设置整栏视图：侧栏切菜单，本层渲染当前设置页（内部随 settings store 开合，与资料/任务互斥） -->
        <SettingsPage />
      </div>
    </div>

    <!-- 图片灯箱：点击消息内图片全屏预览 -->
    <Lightbox />
    <!-- 全局搜索面板：侧栏菜单行 / Ctrl+K 唤起（开合状态在 composables/cmdk.ts 模块单例） -->
    <CommandPalette @open-settings="onOpenSettings" />
    <!-- 绑定选择弹窗：由输入区 chip / 引导条唤起，为当前会话绑定工作区（可关闭） -->
    <WorkspaceSwitcher v-if="wsStore.pickerOpen" @close="wsStore.closePicker()" />
    <!-- 定时任务新建/修改弹窗：任务中心与输入区管理浮层共用，由 schedules store 开合 -->
    <ScheduleDialog v-if="schedStore.dialog" @close="schedStore.closeDialog()" />
    <!-- 全局 toast（顶部居中）与站内确认对话框（替代原生 alert/confirm） -->
    <AppToast />
    <AppConfirm />
  </div>
</template>
