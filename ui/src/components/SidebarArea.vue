<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useSessionStore } from '@/stores/session'
import { useSettingsStore, NAV_GROUPS, SETTINGS_TABS } from '@/stores/settings'
import { usePluginsStore } from '@/stores/plugins'
import { uiModules } from '@/modules'
import { useCommandPalette } from '@/composables/cmdk'
import { useSessionGroupMode, type SessionGroupMode } from '@/composables/sessionGroupMode'
import ConversationList from '@/components/ConversationList.vue'

const sessionStore = useSessionStore()
const settings = useSettingsStore()
const plugins = usePluginsStore()
const { t } = useI18n()
const cmdk = useCommandPalette()
const { mode: sessionGroupMode, setMode: setSessionGroupMode } = useSessionGroupMode()
const sessionModeMenuEl = ref<HTMLElement | null>(null)
const sessionModeMenuOpen = ref(false)
const sessionModeLabel = computed(() => sessionGroupMode.value === 'workspace' ? t('sidebar.projectsView') : t('sidebar.sessionsView'))

function toggleSessionModeMenu() {
  sessionModeMenuOpen.value = !sessionModeMenuOpen.value
}

function chooseSessionMode(mode: SessionGroupMode) {
  setSessionGroupMode(mode)
  sessionModeMenuOpen.value = false
}

function closeSessionModeMenu(event: PointerEvent) {
  if (!sessionModeMenuEl.value?.contains(event.target as Node)) sessionModeMenuOpen.value = false
}

/** 插件中心只展示已启用的内置模块，与导航栏和内容区保持同一过滤口径。 */
const enabledUiModules = computed(() => uiModules.filter((m) => plugins.isEnabled(m.id)))

/** 插件中心：打开设置页的插件管理 tab（中心页关闭交由设置 store show 联动） */
function openPluginManager(market = false) {
  if (market) {
    plugins.closeHub()
    plugins.openMarketOnEntry = true
    settings.show('plugins')
    return
  }
  plugins.openMarketOnEntry = market
  plugins.closeHub()
  settings.show('plugins')
}

/** 分组项 id → Tab 元数据（icon/label），与设置页同源 */
function tabMeta(id: string) {
  return SETTINGS_TABS.find((s) => s.id === id)!
}

// ===== 宽度拖拽：null = CSS 默认宽；钳制与 .ws-resizer 同思路（不持久化） =====
const sidebarEl = ref<HTMLElement | null>(null)
const sideWidth = ref<number | null>(null)
const resizing = ref(false)
let stopResize: (() => void) | null = null

function clampSideWidth(w: number): number {
  // 上限受视口约束：给聊天区+工作区面板保留至少 690px（与面板 clampWidth 的保留量一致）
  return Math.min(Math.max(198, window.innerWidth - 690), Math.max(198, w))
}

function startResize(e: PointerEvent) {
  e.preventDefault()
  const aside = sidebarEl.value
  if (!aside) return
  stopResize?.()
  resizing.value = true
  document.body.style.cursor = 'col-resize'
  document.body.style.userSelect = 'none'
  const asideLeft = aside.getBoundingClientRect().left
  const handle = e.currentTarget as HTMLElement | null
  const pointerId = e.pointerId
  let latestX = e.clientX
  let frame = 0
  let finished = false
  const apply = () => {
    frame = 0
    sideWidth.value = clampSideWidth(latestX - asideLeft)
  }
  const schedule = (clientX: number) => {
    latestX = clientX
    if (!frame) frame = requestAnimationFrame(apply)
  }
  const cleanup = () => {
    if (finished) return
    finished = true
    if (frame) cancelAnimationFrame(frame)
    apply()
    document.removeEventListener('pointermove', onMove)
    document.removeEventListener('pointerup', onEnd)
    document.removeEventListener('pointercancel', onEnd)
    window.removeEventListener('blur', onBlur)
    handle?.removeEventListener('lostpointercapture', onLostCapture)
    if (handle?.hasPointerCapture(pointerId)) handle.releasePointerCapture(pointerId)
    resizing.value = false
    document.body.style.cursor = ''
    document.body.style.userSelect = ''
    if (stopResize === cleanup) stopResize = null
  }
  const onMove = (ev: PointerEvent) => {
    if (ev.pointerId === pointerId) schedule(ev.clientX)
  }
  const onEnd = (ev: PointerEvent) => {
    if (ev.pointerId !== pointerId) return
    if (ev.type === 'pointerup') latestX = ev.clientX
    cleanup()
  }
  const onBlur = () => cleanup()
  const onLostCapture = () => cleanup()
  handle?.setPointerCapture(pointerId)
  handle?.addEventListener('lostpointercapture', onLostCapture)
  document.addEventListener('pointermove', onMove)
  document.addEventListener('pointerup', onEnd)
  document.addEventListener('pointercancel', onEnd)
  window.addEventListener('blur', onBlur)
  stopResize = cleanup
}

const sideStyle = computed(() => {
  if (sideWidth.value == null) return undefined
  return { width: sideWidth.value + 'px', minWidth: sideWidth.value + 'px' }
})

// 窄屏（≤820px）切回固定 198px 布局：复位拖拽宽度，避免内联样式压过媒体查询
const narrowMq = window.matchMedia('(max-width: 820px)')
function onNarrowChange() {
  if (narrowMq.matches) sideWidth.value = null
}

onMounted(() => {
  narrowMq.addEventListener('change', onNarrowChange)
  document.addEventListener('pointerdown', closeSessionModeMenu)
})
onBeforeUnmount(() => {
  narrowMq.removeEventListener('change', onNarrowChange)
  document.removeEventListener('pointerdown', closeSessionModeMenu)
  stopResize?.()
})
</script>

<template>
  <aside class="sidebar" ref="sidebarEl" :class="{ resizing, 'sidebar-hub-mode': plugins.hubOpen }" :style="sideStyle">
    <!-- 右缘拖拽调宽手柄（198 ~ 视口余量，不持久化；≤820px 隐藏并复位） -->
    <div class="side-resizer" @pointerdown="startResize"></div>

    <template v-if="settings.open">
      <!-- 设置模式：顶部不设标题/返回行（12-10 拍板），菜单直起；返回走底部入口行按钮切换 -->
      <nav class="settings-menu settings-preferences">
        <template v-for="grp in NAV_GROUPS" :key="grp.key">
          <div class="settings-menu-group">{{ t(grp.label) }}</div>
          <button
            v-for="id in grp.items" :key="id" class="settings-menu-item"
            :class="{ active: settings.tab === id }"
            @click="settings.tab = id"
          >
            <GIcon :name="tabMeta(id).icon" />
            <span class="nav-txt">{{ t(tabMeta(id).label) }}</span>
          </button>
        </template>
      </nav>
    </template>
    <template v-else-if="plugins.hubOpen">
      <!-- 插件中心模式：同一侧栏容器承载插件菜单（与设置页同构，背景必然一致） -->
      <nav class="settings-menu" style="padding-bottom: 6px">
        <div
          v-for="m in enabledUiModules" :key="m.id" class="settings-menu-item"
          :class="{ active: plugins.hubSelectedId === m.id }"
          role="button"
          @click="plugins.selectHub(m.id)"
        >
          <GIcon :name="m.icon" />
          <span class="nav-txt">{{ m.label }}</span>
          <span
            class="settings-pin-btn"
            :class="{ on: plugins.pinned.includes(m.id) }"
            :title="plugins.pinned.includes(m.id) ? '取消图钉（从导航栏移除独立入口）' : '图钉固定（在导航栏创建独立入口）'"
            @click.stop="plugins.togglePinned(m.id)"
          >
            <i class="fas fa-thumbtack"></i>
          </span>
        </div>
        <div class="settings-menu-group">扩展插件</div>
        <div
          v-for="p in plugins.externalUiPlugins" :key="p.id" class="settings-menu-item"
          :class="{ active: plugins.hubSelectedId === p.id }"
          role="button"
          @click="plugins.selectHub(p.id)"
        >
          <GIcon :name="p.ui?.icon || 'puzzle'" />
          <span class="nav-txt">{{ p.ui?.label || p.name }}</span>
          <span
            class="settings-pin-btn"
            :class="{ on: plugins.pinned.includes(p.id) }"
            :title="plugins.pinned.includes(p.id) ? '取消图钉（从导航栏移除独立入口）' : '图钉固定（在导航栏创建独立入口）'"
            @click.stop="plugins.togglePinned(p.id)"
          >
            <i class="fas fa-thumbtack"></i>
          </span>
        </div>
        <div class="hub-menu-sp"></div>
        <button class="hub-manage-btn" @click="openPluginManager()">管理插件</button>
      </nav>
    </template>
    <template v-else>
      <!-- 会话模式：新建/搜索入口 + 会话库（header 仅存「会话」标题与刷新） -->
      <button class="new-chat-entry" :title="t('sidebar.newChat')" @click="sessionStore.prepareDraft()">
      <GIcon name="plus" />
      <span>{{ t('sidebar.newChat') }}</span>
    </button>
    <button class="new-chat-entry" :title="t('sidebar.globalSearch')" @click="cmdk.show()">
      <GIcon name="search" />
      <span>{{ t('sidebar.globalSearch') }}</span>
    </button>

    <div class="sidebar-header">
      <div ref="sessionModeMenuEl" class="session-mode-menu">
        <button type="button" class="header-title session-mode-trigger" :class="{ open: sessionModeMenuOpen }" :aria-expanded="sessionModeMenuOpen" aria-haspopup="menu" @click="toggleSessionModeMenu">
          <span>{{ sessionModeLabel }}</span>
          <GIcon name="chevron-down" />
        </button>
        <div v-if="sessionModeMenuOpen" class="session-mode-dropdown" role="menu">
          <button type="button" role="menuitemradio" :aria-checked="sessionGroupMode === 'time'" :class="{ active: sessionGroupMode === 'time' }" @click="chooseSessionMode('time')">
            <span>{{ t('sidebar.sessionsView') }}</span>
            <GIcon v-if="sessionGroupMode === 'time'" name="check" />
          </button>
          <button type="button" role="menuitemradio" :aria-checked="sessionGroupMode === 'workspace'" :class="{ active: sessionGroupMode === 'workspace' }" @click="chooseSessionMode('workspace')">
            <span>{{ t('sidebar.projectsView') }}</span>
            <GIcon v-if="sessionGroupMode === 'workspace'" name="check" />
          </button>
        </div>
      </div>
      <span class="header-acts">
        <!-- 刷新：重拉会话列表（外部/并行改动可见）。动效三件：单字形 transform 旋转（换 glyph 会跳变）、
             按压微缩反馈、新增行由列表软色落位呈现——反馈闭环见 session.refreshSessions -->
        <button
          class="refresh-btn"
          :title="t('sidebar.refreshSessions')"
          @click="sessionStore.refreshSessions().catch(() => {})"
        >
          <GIcon name="refresh" :class="{ spinning: sessionStore.refreshing }" />
        </button>
      </span>
    </div>

      <!-- 全局会话库（工作区分组）；token 用量统计已迁至欢迎 Hero 迷你统计条 -->
      <ConversationList />
    </template>

    <div class="sidebar-footer">
      <!-- 底部入口行：定时任务（更名自动化）/资料库 已迁至 60px 导航栏；设置入口同迁 rail 底部 -->
      <div class="settings-anchor"></div>
    </div>
  </aside>
</template>
