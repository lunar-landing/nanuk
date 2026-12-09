<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useWorkspaceStore } from '@/stores/workspace'
import { useSessionStore } from '@/stores/session'
import { usePreviewStore } from '@/stores/preview'
import { useBrowserStore } from '@/stores/browser'
import ChangesPanel from './ChangesPanel.vue'
import BrowserPane from './BrowserPane.vue'
import FileTree from './FileTree.vue'

/**
 * 工作区面板壳（平移旧 index.html 的 steps-panel 结构与 toggleStepsPanel/initWsResize 逻辑）：
 * 文件 / 审查 / 浏览器三 Tab。文件树随会话绑定显示：绑定变化时镜像失效，
 * 切到文件 Tab 重新挂载 FileTree 即按当前绑定重载；标题随绑定显示项目名（沙箱态显示「沙箱」）；
 * 点树节点开成聊天位文件签（ws.openFilePreview → preview store，预览占聊天区位置）。
 * 浏览器 Tab 由 BrowserPane(pane=browser) 渲染：内联页/外部网页快看签（不打断聊天），
 * 有签打开/切换时自动展开面板并切到本 Tab。
 * 左缘拖拽调宽（252 ~ 视口余宽，不持久化）；
 * 放大转为覆盖层从右向左铺开盖住聊天区（占位符钉住布局避免重排）。
 */
const { t } = useI18n()
const ws = useWorkspaceStore()
const sessionStore = useSessionStore()
const preview = usePreviewStore()
const browser = useBrowserStore()

// label 存字典 key，渲染时 t() 翻译，保证切语言同步（文件在首位，对齐「先看结构再看变更」动线）
const TABS = [
  { id: 'wsFiles', icon: 'fa-folder-tree', label: 'wsPanel.files' },
  { id: 'wsChanges', icon: 'fa-code-pull-request', label: 'wsPanel.changes' },
  { id: 'wsPreview', icon: 'fa-globe', label: 'wsPanel.browser' },
] as const

const panelEl = ref<HTMLElement | null>(null)

// ===== 宽度拖拽：null = CSS 默认 420px =====
const width = ref<number | null>(null)
const resizing = ref(false)

function clampWidth(w: number): number {
  // 上限受视口约束：给侧边栏+聊天区保留至少 690px
  return Math.min(Math.max(252, window.innerWidth - 690), Math.max(252, w))
}

function startResize(e: MouseEvent) {
  e.preventDefault()
  const panel = panelEl.value
  if (!panel) return
  resizing.value = true
  document.body.style.cursor = 'col-resize'
  document.body.style.userSelect = 'none'
  const panelRight = panel.getBoundingClientRect().right
  const onMove = (ev: MouseEvent) => {
    width.value = clampWidth(panelRight - ev.clientX)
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
}

const panelStyle = computed(() => {
  if (width.value == null) return undefined
  return { width: width.value + 'px', minWidth: width.value + 'px' }
})

// ===== 最大化两阶段动画（对齐旧 toggleWsMaximize）=====
// 进入：以当前宽度进 overlay（右缘不动）→ 双 rAF 后置 maximized 触发宽度过渡；占位符接管原 flex 位置
// 还原：先撤 maximized 滑回原宽，动画结束后退出 overlay 并撤占位符
const overlaying = ref(false)
const heldWidth = ref(0)

function toggleMax() {
  if (!ws.panelMaximized) {
    heldWidth.value = panelEl.value?.getBoundingClientRect().width ?? 0
    overlaying.value = true
    requestAnimationFrame(() =>
      requestAnimationFrame(() => {
        ws.panelMaximized = true
      }),
    )
  } else {
    ws.panelMaximized = false
    setTimeout(() => {
      overlaying.value = false
    }, 330)
  }
}

// 关闭面板时立即清理放大态（不播还原动画，避免与折叠动画打架）；同帧撤 overlay
function closePanel() {
  overlaying.value = false
  ws.togglePanel()
}

// 兜底：面板折叠时保证退出覆盖态
watch(
  () => ws.panelCollapsed,
  (collapsed) => {
    if (collapsed) overlaying.value = false
  },
)

// 浏览器签联动（对齐旧行为）：有签打开/切换时展开面板并切到浏览器 Tab；seq 兼具「mode 不变的重复 open」触发
watch(
  [() => browser.mode, () => browser.seq],
  ([mode]) => {
    if (mode === 'none') return
    ws.panelCollapsed = false
    ws.switchTab('wsPreview')
  },
)
</script>

<template>
  <!-- 最大化/还原过渡期间钉住聊天区布局（等价旧 #wsPlaceholder） -->
  <div v-if="overlaying" :style="{ width: heldWidth + 'px', flexShrink: '0' }"></div>

  <aside
    ref="panelEl"
    class="steps-panel"
    :class="{ collapsed: ws.panelCollapsed, maximized: ws.panelMaximized, overlay: overlaying, resizing }"
    :style="panelStyle"
  >
    <div class="ws-resizer" @mousedown="startResize"></div>
    <div class="steps-panel-header">
      <h4>
        <i class="fas fa-layer-group"></i>
        <span class="ws-title-name" :title="ws.current?.path">{{ t('wsPanel.title') }}</span>
      </h4>
      <div class="steps-panel-actions">
        <button :title="ws.panelMaximized ? t('wsPanel.restore') : t('wsPanel.maximize')" @click="toggleMax">
          <i
            class="fas"
            :class="ws.panelMaximized ? 'fa-down-left-and-up-right-to-center' : 'fa-up-right-and-down-left-from-center'"
          ></i>
        </button>
        <button :title="t('common.close')" @click="closePanel"><GIcon name="x" /></button>
      </div>
    </div>
    <div class="ws-tabs">
      <button
        v-for="tab in TABS"
        :key="tab.id"
        class="ws-tab"
        :class="{ active: ws.activeTab === tab.id, dot: ws.tabDots[tab.id] }"
        @click="ws.switchTab(tab.id)"
      >
        <i class="fas" :class="tab.icon"></i> {{ t(tab.label) }}
      </button>
    </div>

    <!-- 文件 Tab：有会话即渲染（未绑定 = 派生沙箱树，随会话 id 变化重载）；无会话才显示空态。
         当前打开的文件签在树中高亮（active-path 取聊天位预览的当前签） -->
    <div class="ws-pane" :class="{ active: ws.activeTab === 'wsFiles' }" id="wsFiles">
      <div v-if="sessionStore.currentSessionId" class="pf-scroll">
        <FileTree :active-path="preview.current?.path" @open="ws.openFilePreview($event)" />
      </div>
      <div v-else class="pf-empty">
        <GIcon name="folder-plus" />
        <span>{{ t('wsPanel.filesEmpty') }}</span>
      </div>
    </div>
    <div class="ws-pane" :class="{ active: ws.activeTab === 'wsChanges' }" id="wsChanges">
      <ChangesPanel />
      <div class="cp-note"><GIcon name="circle-info" /> {{ t('wsPanel.changesNote') }}</div>
    </div>
    <div class="ws-pane" :class="{ active: ws.activeTab === 'wsPreview' }" id="wsPreview">
      <BrowserPane pane="browser" />
    </div>
  </aside>
</template>
