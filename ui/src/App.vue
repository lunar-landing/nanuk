<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import NavRail from '@/components/NavRail.vue'
import SidebarArea from '@/components/SidebarArea.vue'
import ChatArea from '@/components/ChatArea.vue'
import WorkspacePanel from '@/components/WorkspacePanel.vue'
import FileTabsView from '@/components/FileTabsView.vue'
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
import { initSessionGroupMode } from '@/composables/sessionGroupMode'
import { startNotifyOpenListener } from '@/utils/desktopNotify'
import { startUpdateListener } from '@/utils/desktopUpdate'
import OnboardingWizard from '@/components/OnboardingWizard.vue'
import ExternalPluginView from '@/components/plugins/ExternalPluginView.vue'
import PluginsHubView from '@/components/plugins/PluginsHubView.vue'
import { uiModules } from '@/modules'
import { useWorkspaceStore } from '@/stores/workspace'
import { useConfigStore } from '@/stores/config'
import { useSessionStore } from '@/stores/session'
import { useSchedulesStore } from '@/stores/schedules'
import { useMaterialsStore } from '@/stores/materials'
import { usePluginsStore } from '@/stores/plugins'
import { useSettingsStore } from '@/stores/settings'
import { usePreviewStore } from '@/stores/preview'
import { useUiStore } from '@/stores/ui'

/** 设置模式：侧栏切菜单 + 会话区域渲染设置页（stores/settings.ts）；tab = 全局搜索技能项等 deep-link 目标页 */
const settings = useSettingsStore()
const plugins = usePluginsStore()
function onOpenSettings(tab?: string) {
  // 设置是整栏覆盖页，打开前收起所有会话外的模块，避免内容从设置页头部透出。
  uiModules.forEach((m) => m.close())
  plugins.closeExternal()
  plugins.closeHub()
  settings.show(tab)
}
const wsStore = useWorkspaceStore()
const schedStore = useSchedulesStore()
const sessionStore = useSessionStore()
const materialsStore = useMaterialsStore()
const uiStore = useUiStore()
/** 模块整栏视图（需要我/自动化/资料库）与外部界面型插件打开时隐藏会话侧栏；
     插件中心打开时侧栏保留（承载插件菜单） */
const sidebarVisible = computed(() => {
  // 插件中心：侧栏保留（承载扩展插件/内置模块菜单）——最优先
  if (plugins.hubOpen) return true
  // 设置模式：侧栏显示设置二级菜单（从需要我/插件中心等页面进入设置也如此）
  if (settings.open) return true
  // 外部插件视图：侧栏隐藏（插件整栏铺满）
  if (plugins.externalOpenId) return false
  // 其余：内置模块整栏打开时隐藏（需要我/自动化/资料库）
  return !uiModules.some((m) => m.isOpen() && plugins.isEnabled(m.id))
})
/** 坑位互斥：设置页 / 外部插件视图打开时关闭插件中心；
 * 内置模块打开时，若其并非中心当前选中项才关闭（中心选中项的开启不算冲突） */
watch(
  () => [settings.open, schedStore.open, materialsStore.open, uiStore.needsmeOpen] as const,
  () => {
    if (settings.open || plugins.externalOpenId) {
      plugins.closeHub()
      return
    }
    const openBuiltin = uiModules.find((m) => m.isOpen() && plugins.isEnabled(m.id))
    if (openBuiltin && openBuiltin.id !== plugins.hubSelectedId) plugins.closeHub()
  },
)
/** 聊天位文件预览：有签即占住聊天区位置（FileTabsView），签全关回到聊天 */
const preview = usePreviewStore()

/** 首启向导（品牌主视觉版）：模型未配置时全屏拉起；跳过落 sessionStorage 本会话不再弹 */
const showOnboarding = ref(false)
const startupReady = ref(false)
const { t } = useI18n()

/** 启动回到工作台，整栏模块不作为刷新后的默认页面。 */
function resetToWorkbench() {
  settings.close()
  schedStore.closeView()
  materialsStore.closeView()
  uiModules.forEach((m) => m.close())
  plugins.closeExternal()
  plugins.closeHub()
}

/** 启动进入新会话草稿，模块清理与新会话切换分开，避免首帧闪出“需要我”。 */
function openNewChat() {
  resetToWorkbench()
  sessionStore.prepareDraft()
}

// setup 阶段就清掉旧模块状态，避免刷新后的首帧短暂渲染“需要我”。
resetToWorkbench()

onMounted(async () => {
  initTheme()
  initSessionGroupMode()
  // 先清理可能残留的整栏模块，避免异步加载期间短暂显示“需要我”再切换。
  resetToWorkbench()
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

  // 并行加载配置与会话列表与任务列表与插件清单（失败不阻塞主界面；任务列表驱动会话列表时钟标识与 30s 轮询）
  await Promise.allSettled([config.loadAll(), sessionStore.loadSessions(), schedStore.load(), plugins.load()])

  // 保持原有启动策略，进入新会话草稿。需要我等模块不参与默认页面渲染。
  resetToWorkbench()
  openNewChat()
  startupReady.value = true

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
    <SidebarArea v-show="startupReady && sidebarVisible" />

    <!-- MAIN：内容层内聊天区与工作区面板水平排列（对齐旧版 .main-content > .steps-panel） -->
    <div class="main">
      <div class="main-content">
        <!-- 聊天区双组件并存（v-show 保活：切换不卸载，输入草稿与后台流不断）；预览签打开且未收起时让位 -->
        <ChatArea v-show="startupReady && preview.chatVisible" />
        <!-- 聊天位文件预览：多签查看工作区文件/内联页/网页，签全关回到聊天 -->
        <FileTabsView />
        <WorkspacePanel />
        <!-- 模块整栏视图（plugin-spec 坑位 2）：注册表驱动挂载、插件管理启停过滤（停用即卸载）；
             插件中心打开时视图收敛到中心内容区（此处不渲染）；顺序：需要我 → 自动化 → 资料库 -->
        <template v-for="m in uiModules" :key="m.id">
          <component v-if="startupReady && plugins.isEnabled(m.id) && !plugins.hubOpen" :is="m.view" />
        </template>
        <!-- 外部界面型插件整栏视图（plugin-spec-v1.1 ui 坑位）：iframe 承载插件入口页 -->
        <ExternalPluginView />
        <!-- 插件中心（plugin-spec 坑位 1）：外部界面型插件收敛入口的二级页 -->
        <PluginsHubView />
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
