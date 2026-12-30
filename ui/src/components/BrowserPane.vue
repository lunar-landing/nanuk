<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useWorkspaceStore } from '@/stores/workspace'
import { useSessionStore } from '@/stores/session'
import { usePreviewStore } from '@/stores/preview'
import { useBrowserStore } from '@/stores/browser'
import { rawFileUrl, readFileContent, revealWorkspaceFile } from '@/api/config'
import { useTheme } from '@/composables/theme'
import { buildMarkdownPage, isMarkdownFile } from '@/utils/markdownPage'
import FilePreview from './FilePreview.vue'

/**
 * 预览渲染体（两处复用）：多标签条 + 工具栏（地址栏面包屑/URL + 刷新/reveal/外开/复制）+ 渲染区。
 * pane=chat（默认）：聊天位文件签（FileTabsView 宿主，占住聊天区位置）；
 * pane=browser：工作区面板「浏览器」Tab（内联页/外部网页快看，不打断聊天）。
 * 签按类型渲染：html=srcdoc（文件渲染页/内联页）、url=外链网页 iframe、
 * file=工作区文件交 FilePreview（行号高亮/图片/二进制提示）。沙箱策略对齐旧版。
 */
const { t } = useI18n()
const ws = useWorkspaceStore()
const props = defineProps<{ pane?: 'chat' | 'browser' }>()
/** 渲染哪一面签：两 store 签结构同形，pane 挂载点静态，setup 期一次定型 */
const store = props.pane === 'browser' ? useBrowserStore() : usePreviewStore()
const { isLight } = useTheme()

/** 刷新重挂计数（srcdoc/同 URL 内容不变时也强制重建 iframe 的 key） */
const tick = ref(0)
const reloading = ref(false)
/** 复制成功反馈（按钮图标短暂切换为对勾） */
const copied = ref(false)
let copiedTimer: ReturnType<typeof setTimeout> | null = null

/** 标签条标题：文件取路径尾段，网页取域名，内联页取标题（缺省回「内联预览」） */
function tabTitle(tab: { path: string; title: string; url: string; mode: 'html' | 'url' | 'file' }): string {
  if (tab.path) return tab.path.replace(/\\/g, '/').split('/').filter(Boolean).pop() ?? tab.path
  if (tab.mode === 'url') {
    try {
      return new URL(tab.url).hostname
    } catch {
      return tab.url
    }
  }
  return tab.title || t('wsPanel.inlinePreview')
}

/** 同名标签消歧：第 2/3 个同名签追加 ·2/·3（内联预览常重名） */
const tabLabels = computed(() => {
  const names = store.tabs.map(tabTitle)
  const seen = new Map<string, number>()
  return names.map((n) => {
    const c = (seen.get(n) ?? 0) + 1
    seen.set(n, c)
    return c > 1 ? `${n} ·${c}` : n
  })
})

/** 文件模式 = srcdoc 且带工作区文件语义 */
const isFile = computed(() => store.mode === 'html' && !!store.path)
/** 带路径语义的签（file 模式或 html 文件）：地址条/路径动作的判据（12-15 拍板：内联预览至少显示文件路径） */
const hasPath = computed(() => (store.mode === 'file' || isFile.value) && !!store.path)

/**
 * 地址栏面包屑：工作区名 › 目录 › 文件，末段加粗；
 * 超过 4 段折叠中段为 …（工作区名占首段，不参与折叠）
 */
const crumbs = computed(() => {
  if (!hasPath.value) return []
  const segs = store.path.split('/')
  const out: { text: string; cur: boolean }[] = []
  const wsName = ws.current?.name
  if (wsName) out.push({ text: wsName, cur: false })
  if (segs.length > 4) {
    out.push(
      { text: segs[0] ?? '', cur: false },
      { text: '…', cur: false },
      { text: segs[segs.length - 1] ?? '', cur: true },
    )
  } else {
    segs.forEach((s, i) => out.push({ text: s, cur: i === segs.length - 1 }))
  }
  return out
})

/** 刷新：html 文件重拉内容重建 srcdoc（md 重新转阅读页）；file 模式走 refresh-key 重挂 FilePreview；内联/网页直接重挂 iframe */
async function reload() {
  if (isFile.value) {
    reloading.value = true
    try {
      const res = await readFileContent(store.path, useSessionStore().currentSessionId)
      if (res.type === 'text') {
        const content = String(res.content ?? '')
        store.openHtml(
          isMarkdownFile(store.path) ? buildMarkdownPage(content, isLight.value) : content,
          store.title,
          store.path,
        )
      }
    } catch {
      // 拉取失败保留当前内容，仅重挂
    }
    reloading.value = false
  }
  tick.value++
}

/** 在系统文件管理器中定位文件（后端 explorer /select，失败静默） */
async function revealFolder() {
  if (!store.path) return
  try {
    await revealWorkspaceFile(store.path, useSessionStore().currentSessionId)
  } catch {
    // 后端报错（未选工作区/路径越界）静默
  }
}

/** 系统浏览器打开：带路径签走 raw 字节端点，网页走原 URL */
function openExternal() {
  window.open(hasPath.value ? rawFileUrl(store.path, useSessionStore().currentSessionId) : store.url)
}

/** 复制路径/链接，按钮短暂显示对勾反馈 */
async function copyText(text: string) {
  try {
    await navigator.clipboard.writeText(text)
    copied.value = true
    if (copiedTimer) clearTimeout(copiedTimer)
    copiedTimer = setTimeout(() => (copied.value = false), 1200)
  } catch {
    // 剪贴板不可用（非安全上下文等）静默
  }
}
</script>

<template>
  <!-- 空态（复用面板空态样式，与审查/终端 Tab 视觉一致） -->
  <div v-if="store.mode === 'none'" class="empty-steps">
    <GIcon name="globe" />
    <span>{{ t('wsPanel.emptyBrowser') }}</span>
    <span class="bp-empty-hint">{{ t('wsPanel.emptyBrowserHint') }}</span>
  </div>
  <template v-else>
    <!-- 多标签条：一次预览一签；同文件/同 URL 复用已开签；关闭激活签自动落右邻。
         行首 leading 槽：聊天位文件签视图在此塞「回到会话」钮（sticky 元素，签多横向滚动不被卷走） -->
    <div v-if="store.tabs.length > 1 || store.tabs.length === 1" class="bp-tabs">
      <slot name="leading"></slot>
      <div
        v-for="(tab, i) in store.tabs"
        :key="tab.id"
        class="bp-tab"
        :class="{ on: tab.id === store.activeId }"
        :title="tab.mode === 'url' ? tab.url : tab.path || tab.title || tabLabels[i]"
        @click="store.activate(tab.id)"
      >
        <GIcon :name="tab.mode === 'url' ? 'globe' : tab.path ? 'file' : 'code'" class="bp-tico" />
        <span class="bt-title">{{ tabLabels[i] }}</span>
        <button class="bt-x" :title="t('wsPanel.closeTab')" @click.stop="store.closeTab(tab.id)">
          <GIcon name="x" />
        </button>
      </div>
    </div>
    <!-- 工具栏地址条：三种模式共用——路径签（file/html 文件）显面包屑，内联页显「内联预览」，网页显 URL -->
    <div class="bp-bar">
      <div class="bp-addr" :title="hasPath ? store.path : store.url">
        <!-- 路径签：mono 路径面包屑（工作区名 › 目录 › 文件） -->
        <template v-if="hasPath">
          <GIcon name="file" class="bp-aico file" />
          <span class="bp-crumb">
            <template v-for="(c, i) in crumbs" :key="i">
              <i v-if="i > 0" class="fas fa-chevron-right bp-sep"></i>
              <span class="bp-seg" :class="{ cur: c.cur }">{{ c.text }}</span>
            </template>
          </span>
        </template>
        <!-- 内联预览（代码块预览等，无文件语义） -->
        <template v-else-if="store.mode === 'html'">
          <GIcon name="code" class="bp-aico" />
          <span class="bp-seg">{{ t('wsPanel.inlinePreview') }}</span>
        </template>
        <!-- 网页模式：来源 URL -->
        <template v-else>
          <GIcon name="globe" class="bp-aico" />
          <span class="bp-seg">{{ store.url }}</span>
        </template>
      </div>
      <div class="bp-acts">
        <button :title="t('wsPanel.reload')" :class="{ spin: reloading }" @click="reload">
          <i class="fas fa-arrows-rotate"></i>
        </button>
        <button v-if="hasPath" :title="t('wsPanel.revealFolder')" @click="revealFolder">
          <GIcon name="folder" />
        </button>
        <button :title="t('wsPanel.openExternal')" @click="openExternal">
          <i class="fas fa-arrow-up-right-from-square"></i>
        </button>
        <button
          :title="hasPath ? t('wsPanel.copyPath') : t('wsPanel.copyLink')"
          @click="copyText(hasPath ? store.path : store.url)"
        >
          <GIcon :name="copied ? 'check' : 'copy'" />
        </button>
      </div>
    </div>
    <!-- 工作区文件签（非 html/md）：FilePreview 渲染（行号高亮/图片/二进制提示），关签走签条 ✕；
         refresh-key 含 tick：file 模式刷新钮重挂重拉（此前刷新钮对 file 模式无效） -->
    <FilePreview
      v-if="store.mode === 'file'"
      :path="store.path"
      :refresh-key="`${store.current?.refreshAt ?? 0}-${tick}`"
    />
    <template v-else>
      <!-- 沙箱策略对齐旧版：srcdoc（自建页）绝不可给 allow-same-origin，否则可逆向操作父页；
           外部 URL（源网页）则需要它，否则站点访问 cookie/localStorage 会报错白屏 -->
      <iframe
        v-if="store.mode === 'html'"
        :key="`h${store.activeId}${tick}`"
        class="ws-preview-frame"
        :srcdoc="store.html"
        sandbox="allow-scripts allow-popups allow-popups-to-escape-sandbox"
      ></iframe>
      <!-- 部分站点用 X-Frame-Options/CSP 禁止嵌入会显示空白（改用来源 chip 的阅读模式） -->
      <iframe
        v-else-if="store.mode === 'url'"
        :key="`u${store.activeId}${tick}`"
        class="ws-preview-frame"
        :src="store.url"
        sandbox="allow-scripts allow-same-origin allow-forms allow-popups allow-popups-to-escape-sandbox"
      ></iframe>
      <div v-if="store.mode === 'html'" class="bp-note">
        <GIcon name="circle-info" />
        {{ t('wsPanel.sandboxNote') }}
      </div>
    </template>
  </template>
</template>

<style>
/* 浏览器 Tab 工具栏（bp- 前缀全局；地址栏 pill 同 tool-chip 的 bg-hover + mono 语言） */
.bp-tabs {
  flex-shrink: 0;
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 8px 9px 4px;
  border-bottom: 1px solid var(--border-color);
  overflow-x: auto;
  scrollbar-width: none;
}
.bp-tabs::-webkit-scrollbar {
  display: none;
}
.bp-tab {
  display: flex;
  align-items: center;
  gap: 6px;
  max-width: 190px;
  min-width: 0;
  flex: none;
  margin-bottom: 4px;
  padding: 5px 6px 5px 10px;
  border-radius: 8px;
  background: transparent;
  border: none;
  color: var(--text-secondary);
  font-size: 11.5px;
  cursor: pointer;
  transition: background 0.15s ease, color 0.15s ease;
}
.bp-tab:hover {
  background: var(--bg-hover);
}
.bp-tab.on {
  background: var(--bg-active);
  color: var(--text-primary);
}
.bp-tab .bp-tico {
  width: 12px;
  height: 12px;
  flex: none;
  opacity: 0.75;
}
.bp-tab .bt-title {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-family: 'JetBrains Mono', monospace;
  font-size: 10.5px;
}
.bp-tab .bt-x {
  flex: none;
  display: flex;
  align-items: center;
  justify-content: center;
  width: 16px;
  height: 16px;
  border-radius: 5px;
  background: none;
  border: none;
  padding: 0;
  color: var(--text-muted);
  cursor: pointer;
  opacity: 0.7;
}
.bp-tab .bt-x:hover {
  background: var(--bg-hover);
  color: var(--text-primary);
  opacity: 1;
}
.bp-tab .bt-x .g-icon {
  width: 9px;
  height: 9px;
}
.bp-bar {
  flex-shrink: 0;
  display: flex;
  align-items: center;
  gap: 7px;
  padding: 7px 9px;
  border-bottom: 1px solid var(--border-color);
}
.bp-addr {
  flex: 1;
  min-width: 0;
  display: flex;
  align-items: center;
  gap: 7px;
  background: var(--bg-hover);
  border: 1px solid transparent;
  border-radius: 7px;
  padding: 5px 10px;
  font-family: 'JetBrains Mono', monospace;
  font-size: 10.5px;
  color: var(--text-secondary);
  overflow: hidden;
  white-space: nowrap;
}
.bp-addr:hover {
  border-color: var(--border-active);
}
.bp-aico {
  flex-shrink: 0;
  color: var(--text-muted);
  font-size: 10px;
}
.bp-aico.file {
  color: var(--text-primary);
}
.bp-crumb {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
  overflow: hidden;
}
.bp-seg {
  overflow: hidden;
  text-overflow: ellipsis;
  color: var(--text-muted);
}
.bp-seg.cur {
  color: var(--text-primary);
  font-weight: 600;
}
.bp-sep {
  flex-shrink: 0;
  font-size: 7px;
  color: var(--text-muted);
  opacity: 0.55;
}
.bp-acts {
  display: flex;
  align-items: center;
  gap: 2px;
  flex-shrink: 0;
}
.bp-acts button {
  width: 26px;
  height: 26px;
  flex-shrink: 0;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border: 1px solid transparent;
  border-radius: 7px;
  background: transparent;
  color: var(--text-muted);
  font-size: 11px;
  cursor: pointer;
  transition:
    border-color 0.12s,
    color 0.12s,
    background 0.12s;
}
.bp-acts button:hover {
  background: var(--bg-hover);
  color: var(--text-primary);
  border-color: var(--border-color);
}
.bp-acts button.spin i {
  animation: bp-spin 0.8s linear infinite;
}
@keyframes bp-spin {
  from {
    transform: rotate(0deg);
  }
  to {
    transform: rotate(360deg);
  }
}
.bp-note {
  flex-shrink: 0;
  display: flex;
  align-items: center;
  gap: 5px;
  padding: 5px 11px;
  border-top: 1px solid var(--border-color);
  font-size: 10px;
  color: var(--text-muted);
}
.bp-note i {
  font-size: 9px;
}
.bp-empty-hint {
  font-size: 10.5px;
  opacity: 0.75;
}
</style>
