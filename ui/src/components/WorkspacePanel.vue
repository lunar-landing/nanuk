<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useWorkspaceStore } from '@/stores/workspace'
import { useSessionStore } from '@/stores/session'
import { useBrowserStore } from '@/stores/browser'
import { useWorkspaceFilePreviewStore } from '@/stores/workspaceFilePreview'
import ChangesPanel from './ChangesPanel.vue'
import BrowserPane from './BrowserPane.vue'
import FileTree from './FileTree.vue'
import FilePreview from './FilePreview.vue'

/**
 * 工作区面板壳（平移旧 index.html 的 steps-panel 结构与 toggleStepsPanel/initWsResize 逻辑）：
 * 文件 / 审查 / 浏览器三 Tab。文件树随会话绑定显示：绑定变化时镜像失效，
 * 切到文件 Tab 重新挂载 FileTree 即按当前绑定重载；标题随绑定显示项目名（沙箱态显示「沙箱」）；
 * 点树节点在文件 Tab 内打开：左侧文件查看区，右侧文件列表，不占聊天区。
 * 浏览器 Tab 由 BrowserPane(pane=browser) 渲染：内联页/外部网页快看签（不打断聊天），
 * 有签打开/切换时自动展开面板并切到本 Tab。
 * 左缘拖拽调宽（252 ~ 视口余宽，不持久化）；
 * 放大转为覆盖层从右向左铺开盖住聊天区（占位符钉住布局避免重排）。
 */
const { t } = useI18n()
const ws = useWorkspaceStore()
const sessionStore = useSessionStore()
const browser = useBrowserStore()
const filePreview = useWorkspaceFilePreviewStore()

// label 存字典 key，渲染时 t() 翻译，保证切语言同步（文件在首位，对齐「先看结构再看变更」动线）；
// 图标已去（12-11：FA 字形与 CJK 文字视觉中线难对齐，纯文字标签无此问题）
const TABS = [
  { id: 'wsFiles', label: 'wsPanel.files', icon: 'folder' },
  { id: 'wsChanges', label: 'wsPanel.changes', icon: 'code' },
  { id: 'wsPreview', label: 'wsPanel.browser', icon: 'globe' },
] as const

const panelEl = ref<HTMLElement | null>(null)

// ===== 宽度拖拽：null = CSS 默认 420px =====
const width = ref<number | null>(null)
const resizing = ref(false)
let stopPanelResize: (() => void) | null = null

function clampWidth(w: number): number {
  // 上限受视口约束：给侧边栏+聊天区保留至少 690px
  return Math.min(Math.max(252, window.innerWidth - 690), Math.max(252, w))
}

function startResize(e: PointerEvent) {
  e.preventDefault()
  const panel = panelEl.value
  if (!panel) return
  stopPanelResize?.()
  autoFilePreviewWidth.value = false
  resizing.value = true
  document.body.style.cursor = 'col-resize'
  document.body.style.userSelect = 'none'
  const panelRight = panel.getBoundingClientRect().right
  const handle = e.currentTarget as HTMLElement | null
  const pointerId = e.pointerId
  let latestX = e.clientX
  let frame = 0
  let finished = false
  const apply = () => {
    frame = 0
    width.value = clampWidth(panelRight - latestX)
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
    if (stopPanelResize === cleanup) stopPanelResize = null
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
  stopPanelResize = cleanup
}

const panelStyle = computed(() => {
  if (width.value == null) return undefined
  return { width: width.value + 'px', minWidth: width.value + 'px' }
})

// 文件 Tab 内部左右分栏：左侧查看内容，右侧文件列表。列表宽度可拖拽调整。
const filesSplitEl = ref<HTMLElement | null>(null)
const fileTreeWidth = ref(212)
const fileSplitResizing = ref(false)
const FILE_PREVIEW_MIN_WIDTH = 600
const FILE_PREVIEW_MAX_WIDTH = 1300
const FILE_PREVIEW_WIDTH_RATIO = 0.45
const autoFilePreviewWidth = ref(false)
const FILE_TREE_COLLAPSE_WIDTH = 720
const fileTreeCollapsed = ref(false)
const fileTreePreference = ref<'auto' | 'expanded' | 'collapsed'>('auto')

function preferredFilePreviewWidth(): number {
  return Math.round(Math.min(FILE_PREVIEW_MAX_WIDTH, Math.max(FILE_PREVIEW_MIN_WIDTH, window.innerWidth * FILE_PREVIEW_WIDTH_RATIO)))
}

function applyAutoFilePreviewWidth() {
  if (!autoFilePreviewWidth.value || resizing.value || ws.panelMaximized) return
  width.value = clampWidth(preferredFilePreviewWidth())
}

// 文件预览需要同时容纳内容区和文件树。面板刚展开时默认宽度不足，首次打开文件自动扩宽。
// 一旦用户手动调整过宽度就完全交给用户控制，后续切换文件不反复改变布局。
watch(
  () => filePreview.path,
  (path) => {
    if (!path || width.value != null) return
    autoFilePreviewWidth.value = true
    applyAutoFilePreviewWidth()
  },
)

function onWindowResize() {
  applyAutoFilePreviewWidth()
}

onMounted(() => window.addEventListener('resize', onWindowResize))
onBeforeUnmount(() => window.removeEventListener('resize', onWindowResize))

function syncFileTreeVisibility(panelWidth: number) {
  if (fileTreePreference.value !== 'auto') {
    fileTreeCollapsed.value = fileTreePreference.value === 'collapsed'
    return
  }
  fileTreeCollapsed.value = panelWidth < FILE_TREE_COLLAPSE_WIDTH
}

let panelResizeObserver: ResizeObserver | null = null
onMounted(() => {
  const panel = panelEl.value
  if (!panel) return
  syncFileTreeVisibility(panel.getBoundingClientRect().width)
  panelResizeObserver = new ResizeObserver(([entry]) => {
    if (entry) syncFileTreeVisibility(entry.contentRect.width)
  })
  panelResizeObserver.observe(panel)
})
onBeforeUnmount(() => {
  stopPanelResize?.()
  panelResizeObserver?.disconnect()
})

function toggleFileTree() {
  fileTreeCollapsed.value = !fileTreeCollapsed.value
  fileTreePreference.value = fileTreeCollapsed.value ? 'collapsed' : 'expanded'
}

function startFileSplitResize(e: PointerEvent) {
  e.preventDefault()
  const split = filesSplitEl.value
  if (!split) return
  stopPanelResize?.()
  autoFilePreviewWidth.value = false
  fileSplitResizing.value = true
  document.body.style.cursor = 'col-resize'
  document.body.style.userSelect = 'none'
  const right = split.getBoundingClientRect().right
  const total = split.getBoundingClientRect().width
  const handle = e.currentTarget as HTMLElement | null
  const pointerId = e.pointerId
  let latestX = e.clientX
  let frame = 0
  let finished = false
  const apply = () => {
    frame = 0
    fileTreeWidth.value = Math.min(Math.max(160, right - latestX), Math.max(160, total - 180))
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
    fileSplitResizing.value = false
    document.body.style.cursor = ''
    document.body.style.userSelect = ''
    if (stopPanelResize === cleanup) stopPanelResize = null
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
  stopPanelResize = cleanup
}

function openWorkspaceFile(path: string) {
  ws.openFilePreview(path)
}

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

// 隐藏面板时立即清理放大态（不播还原动画，避免与折叠动画打架）；同帧撤 overlay
function hidePanel() {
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
    <div class="ws-resizer" @pointerdown="startResize"></div>
    <div class="steps-panel-header">
      <div class="ws-tabs">
        <template v-for="(tab, index) in TABS" :key="tab.id">
          <span
            v-if="index"
            class="ws-tab-divider"
            :class="{ hidden: ws.activeTab === tab.id || ws.activeTab === TABS[index - 1]?.id }"
            aria-hidden="true"
          ></span>
          <button
            class="ws-tab"
            :class="{ active: ws.activeTab === tab.id, dot: ws.tabDots[tab.id] }"
            @click="ws.switchTab(tab.id)"
          >
            <GIcon :name="tab.icon" />
            {{ t(tab.label) }}
          </button>
        </template>
      </div>
      <div class="steps-panel-actions">
        <button
          class="steps-panel-size"
          :title="ws.panelMaximized ? t('wsPanel.restore') : t('wsPanel.maximize')"
          @click="toggleMax"
        >
          <GIcon :name="ws.panelMaximized ? 'compress' : 'maximize'" />
        </button>
        <button class="steps-panel-hide" :title="t('wsPanel.hide')" @click="hidePanel"><GIcon name="panel" /></button>
      </div>
    </div>

    <!-- 文件 Tab：有会话即渲染（未绑定 = 派生沙箱树，随会话 id 变化重载）；无会话才显示空态。
         左侧查看区显示当前文件，右侧文件列表支持点击切换 -->
    <div class="ws-pane" :class="{ active: ws.activeTab === 'wsFiles' }" id="wsFiles">
      <div v-if="sessionStore.currentSessionId" ref="filesSplitEl" class="ws-files-split" :class="{ 'split-resizing': fileSplitResizing, 'file-tree-collapsed': fileTreeCollapsed }">
        <section class="ws-split-preview">
          <button
            class="ws-file-tree-toggle"
            type="button"
            :title="t(fileTreeCollapsed ? 'wsPanel.showFileTree' : 'wsPanel.hideFileTree')"
            @click="toggleFileTree"
          >
            <GIcon name="list" />
          </button>
          <FilePreview
            v-if="filePreview.path"
            :path="filePreview.path"
            :refresh-key="filePreview.current?.refreshAt ?? 0"
            :source-only="true"
          />
          <div v-else class="pf-empty">
            <GIcon name="file" />
            <span>{{ t('wsPanel.filesSelectHint') }}</span>
          </div>
        </section>
        <div class="split-resizer" role="separator" aria-orientation="vertical" @pointerdown="startFileSplitResize"></div>
        <section class="ws-split-tree" :style="{ flex: `0 0 ${fileTreeWidth}px` }">
          <div class="ws-file-list-head">{{ t('wsPanel.files') }}</div>
          <div class="pf-scroll">
            <FileTree :active-path="filePreview.path" @open="openWorkspaceFile" />
          </div>
        </section>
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
