<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useSessionStore } from '@/stores/session'
import { useMaterialsStore } from '@/stores/materials'
import { useSchedulesStore } from '@/stores/schedules'
import { useSettingsStore, NAV_GROUPS, SETTINGS_TABS } from '@/stores/settings'
import { useUiStore } from '@/stores/ui'
import { useCommandPalette } from '@/composables/cmdk'
import ConversationList from '@/components/ConversationList.vue'

const sessionStore = useSessionStore()
const materials = useMaterialsStore()
const schedules = useSchedulesStore()
const settings = useSettingsStore()
const ui = useUiStore()
const { t } = useI18n()
const cmdk = useCommandPalette()

/** 有待装新版本时点设置 = 直达关于页（角标的完成动作）；常规打开不劫持所在 tab */
function onSettingsClick() {
  if (!settings.open && ui.updateAvailable) settings.tab = 'about'
  settings.toggle()
}
/** 设置按钮 title：待装新版本时提示版本号（角标语义的可达性兜底） */
const settingsTitle = computed(() => {
  if (settings.open) return t('sidebar.back')
  if (ui.updateAvailable) return t('settings.updateDotTip', { v: ui.updateAvailable.version })
  return t('sidebar.settings')
})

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

function startResize(e: MouseEvent) {
  e.preventDefault()
  const aside = sidebarEl.value
  if (!aside) return
  resizing.value = true
  document.body.style.cursor = 'col-resize'
  document.body.style.userSelect = 'none'
  const asideLeft = aside.getBoundingClientRect().left
  const onMove = (ev: MouseEvent) => {
    sideWidth.value = clampSideWidth(ev.clientX - asideLeft)
  }
  const onUp = () => {
    document.removeEventListener('mousemove', onMove)
    document.removeEventListener('mouseup', onUp)
    resizing.value = false
    document.body.style.cursor = ''
    document.body.style.userSelect = ''
  }
  document.addEventListener('mousemove', onMove)
  document.addEventListener('mouseup', onUp)
  stopResize = onUp // 卸载兖底：拖拽中途组件被卸也能摘掉 document 监听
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
})
onBeforeUnmount(() => {
  narrowMq.removeEventListener('change', onNarrowChange)
  stopResize?.()
})
</script>

<template>
  <aside class="sidebar" ref="sidebarEl" :class="{ resizing }" :style="sideStyle">
    <!-- 右缘拖拽调宽手柄（198 ~ 视口余量，不持久化；≤820px 隐藏并复位） -->
    <div class="side-resizer" @mousedown="startResize"></div>

    <template v-if="settings.open">
      <!-- 设置模式：顶部不设标题/返回行（12-10 拍板），菜单直起；返回走底部入口行按钮切换 -->
      <nav class="settings-menu">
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
      <span class="header-title">{{ t('sidebar.sessionsTitle') }}</span>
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
      <!-- 底部入口行：首钮双态——会话模式显「设置」开设置模式，设置模式显「返回」回会话（12-10 拍板）；
           右侧「定时任务 / 资料中心」小图标（覆盖视图互斥在 stores 内裁决） -->
      <div class="settings-anchor">
        <button
          class="settings-btn" :class="{ open: settings.open }"
          :title="settingsTitle"
          @click="onSettingsClick"
        >
          <i class="fas" :class="settings.open ? 'fa-arrow-left' : 'fa-sliders-h'"></i>
          <span>{{ settings.open ? t('sidebar.back') : t('sidebar.settings') }}</span>
          <!-- 更新可用指示：下载图标钉在按钮内部右侧（margin-left:auto 推到行尾，绿=待装新版本）；
               点设置直达关于页，安装启动/复查已最新时随 ui.updateAvailable 消失 -->
          <GIcon v-if="ui.updateAvailable && !settings.open" name="download" class="update-ico" />
        </button>
        <button
          class="icon-entry"
          :class="{ open: schedules.open }"
          :title="t('sched.title')"
          @click="schedules.toggleView()"
        >
          <!-- 原型自绘 sprite 同款（#i-clock）：描边线性风格 -->
          <svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="9" /><path d="M12 7v5l3.5 2" /></svg>
        </button>
        <button
          class="icon-entry"
          :class="{ open: materials.open }"
          :title="t('materials.title')"
          @click="materials.toggleView()"
        >
          <!-- 原型自绘 sprite 同款（#i-book） -->
          <svg viewBox="0 0 24 24"><path d="M4 19.5V5a2 2 0 0 1 2-2h14v16H6a2 2 0 0 0-2 2zm0 0a2 2 0 0 0 2 2h14" /><path d="M9 7h7" /></svg>
        </button>
      </div>
    </div>
  </aside>
</template>
