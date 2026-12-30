<script setup lang="ts">
import { computed, nextTick, onUnmounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import hljs from 'highlight.js/lib/common'
import { readFileContent, rawFileUrl, revealWorkspaceFile, openWorkspaceFile } from '@/api/config'
import { useSessionStore } from '@/stores/session'
import { renderMarkdown } from '@/utils/markdown'
import { LANG_MAP, extOf } from '@/utils/fileMeta'
import type { WorkspaceFileContent } from '@/types'

/**
 * 工作区文件预览：可挂在文件 Tab 的左侧查看区，也可复用在聊天位文件签中。
 * 签条已带文件名与关闭钮，切换钮归底部状态条（html/md 专属）：编辑 = 行号 + hljs 高亮源码，预览 = 渲染。
 * 预览按类型渲染：text 行号 + hljs 高亮 / md 走 renderMarkdown（.mat-md 阅读态排版）/
 * image 走 raw 字节 / binary（pptx/ppt 等）显示元信息 + 资源管理器定位；过期响应丢弃。
 * HTML 预览用 iframe srcdoc 沙箱渲染。
 */
const props = defineProps<{ path: string; refreshKey?: number | string; sourceOnly?: boolean }>()

const { t } = useI18n()

const info = ref<WorkspaceFileContent | null>(null)
const loadError = ref('')
const loading = ref(false)

// 模式切换：'code' 编辑（源码）/ 'render' 预览 —— html 与 md 都有
const viewMode = ref<'code' | 'render'>('code')
const isHtml = computed(() => /\.html?$/i.test(props.path))
const isMd = computed(() => /\.(md|markdown)$/i.test(props.path))

// PowerPoint 预览：.pptx 走 pptx-preview 分页渲染（fetch 原件字节，列表模式竖排纸片）；
// .ppt 旧二进制格式库不支持，保留元信息 + 资源管理器定位兜底
const isPptx = computed(() => /\.pptx$/i.test(props.path))
const isPptLegacy = computed(() => /\.ppt$/i.test(props.path))
const pptHost = ref<HTMLElement | null>(null)
const pptScaler = ref<HTMLElement | null>(null)
const pptState = ref<'loading' | 'ready' | 'error'>('loading')
let pptSeq = 0
/** 设计宽度（渲染定宽 960），容器宽度变化时 transform 等比缩放适配 */
const PPT_DESIGN_WIDTH = 960

/** 容器宽度 ≠ 设计宽度时 zoom 等比缩放（zoom 影响布局，滚动高度自然正确；拖拽面板实时跟手） */
function applyPptScale() {
  const host = pptHost.value
  const scaler = pptScaler.value
  if (!host || !scaler) return
  const designW = Number(scaler.dataset.designWidth || 0)
  if (!designW) return
  const k = host.clientWidth / designW
  if (Math.abs(k - 1) < 0.01) {
    scaler.style.zoom = ''
    return
  }
  scaler.style.zoom = String(k)
}

async function renderPptx() {
  const seq = ++pptSeq
  const path = props.path
  pptState.value = 'loading'
  await nextTick() // 等渲染 host 挂载（info 到位后分支才出现）
  attachPptScaleObserver()
  const el = pptScaler.value
  if (!el || props.path !== path) return
  el.innerHTML = ''
  let buffer: ArrayBuffer | null = null
  try {
    const res = await fetch(rawFileUrl(path, useSessionStore().currentSessionId))
    if (!res.ok) throw new Error(`HTTP ${res.status}`)
    buffer = await res.arrayBuffer()
    // 动态引入：pptx-preview 体量不小，只在真正预览 pptx 时加载
    const { init } = await import('pptx-preview')
    if (props.path !== path || seq !== pptSeq) return
    // 定宽 960 渲染一次成型，容器宽度变化走 transform 等比缩放（applyPptScale）
    const previewer = init(el, { width: PPT_DESIGN_WIDTH, mode: 'list' })
    await previewer.preview(buffer)
    // pptxgenjs 等脚本产物可能解析出 0 页（库兼容缺陷，实测）→ 轻量形状渲染器兜底
    const slides = (previewer as { pptx?: { slides?: unknown[] } }).pptx?.slides?.length ?? 0
    if (props.path !== path || seq !== pptSeq) return
    if (slides > 0) {
      el.dataset.designWidth = String(PPT_DESIGN_WIDTH)
      await nextTick()
      applyPptScale()
      pptState.value = 'ready'
      return
    }
  } catch {
    // 渲染库抛错（结构不识别）同样落到轻量渲染器兜底
  }
  if (!buffer || props.path !== path || seq !== pptSeq) return
  el.innerHTML = ''
  try {
    const ok = await renderPptxLiteFallback(el, buffer, PPT_DESIGN_WIDTH)
    if (props.path !== path || seq !== pptSeq) return
    if (ok) {
      el.dataset.designWidth = String(PPT_DESIGN_WIDTH)
      await nextTick()
      applyPptScale()
      pptState.value = 'ready'
      return
    }
    pptState.value = 'error'
  } catch {
    if (props.path === path && seq === pptSeq) pptState.value = 'error'
  }
}

/**
 * 轻量形状渲染器兜底（utils/pptxLite）：pptx-preview 对 pptxgenjs 产物解析 0 页时，
 * 直接解 slide XML 按形状坐标/颜色/文字还原版式。
 */
async function renderPptxLiteFallback(el: HTMLElement, buffer: ArrayBuffer, width: number): Promise<boolean> {
  const { renderPptxLite } = await import('@/utils/pptxLite')
  const { unzipSync } = await import('fflate')
  const files = unzipSync(new Uint8Array(buffer))
  const r = await renderPptxLite(files, el, width)
  return r.slides > 0
}

watch(
  () => [props.path, info.value?.type],
  () => {
    if (isPptx.value && info.value) void renderPptx()
  },
)

// ===== Excel 预览：.xlsx/.xls 走 SheetJS 解析值网格（sheet 页签 + 行号表格）；动态引入懒分包 =====
const isExcel = computed(() => /\.(xlsx|xls)$/i.test(props.path))
const excelState = ref<'loading' | 'ready' | 'error'>('loading')
const excelSheets = ref<{ name: string }[]>([])
const activeSheet = ref(0)
const excelRows = ref<string[][]>([])
const excelTruncated = ref(false)
/** 网格容量上限（超大表的性能护栏；截断有提示条） */
const EXCEL_MAX_ROWS = 500
const EXCEL_MAX_COLS = 60
let excelSeq = 0
let xlsxMod: typeof import('xlsx') | null = null
let excelWb: import('xlsx').WorkBook | null = null

async function renderExcel() {
  const seq = ++excelSeq
  const path = props.path
  excelState.value = 'loading'
  try {
    const res = await fetch(rawFileUrl(path, useSessionStore().currentSessionId))
    if (!res.ok) throw new Error(`HTTP ${res.status}`)
    const buffer = await res.arrayBuffer()
    // 动态引入：SheetJS 体量不小，只在真正预览 Excel 时加载
    xlsxMod = await import('xlsx')
    if (props.path !== path || seq !== excelSeq) return
    excelWb = xlsxMod.read(buffer, { type: 'array' })
    excelSheets.value = excelWb.SheetNames.map((name) => ({ name }))
    activeSheet.value = 0
    fillSheet(0)
    excelState.value = 'ready'
  } catch {
    if (props.path === path && seq === excelSeq) excelState.value = 'error'
  }
}

/** 填充当前 sheet 网格：raw:false 取 cell.w 格式化文本（日期/千分位与 Excel 显示一致），超限截断提示 */
function fillSheet(idx: number) {
  if (!xlsxMod || !excelWb) return
  const name = excelWb.SheetNames[idx]
  const ws = name ? excelWb.Sheets[name] : undefined
  if (!ws) {
    excelRows.value = []
    excelTruncated.value = false
    return
  }
  const aoa = xlsxMod.utils.sheet_to_json(ws, { header: 1, raw: false, defval: '' }) as unknown[][]
  excelRows.value = aoa.slice(0, EXCEL_MAX_ROWS).map((r) => r.slice(0, EXCEL_MAX_COLS).map((c) => String(c ?? '')))
  excelTruncated.value = aoa.length > EXCEL_MAX_ROWS || aoa.some((r) => r.length > EXCEL_MAX_COLS)
}

function switchSheet(idx: number) {
  activeSheet.value = idx
  fillSheet(idx)
}

// ===== Word 预览：.docx 走 mammoth 转语义 HTML（复用 .mat-md 阅读排版）；.doc 旧二进制格式不支持 =====
const isDocx = computed(() => /\.docx$/i.test(props.path))
const docxState = ref<'loading' | 'ready' | 'error'>('loading')
const docxHtml = ref('')
let docxSeq = 0

async function renderDocx() {
  const seq = ++docxSeq
  const path = props.path
  docxState.value = 'loading'
  try {
    const res = await fetch(rawFileUrl(path, useSessionStore().currentSessionId))
    if (!res.ok) throw new Error(`HTTP ${res.status}`)
    const buffer = await res.arrayBuffer()
    // 动态引入：mammoth 体量不小，只在真正预览 docx 时加载
    const mammoth = await import('mammoth')
    const result = await (mammoth.default ?? mammoth).convertToHtml({ arrayBuffer: buffer })
    if (props.path !== path || seq !== docxSeq) return
    docxHtml.value = result.value
    docxState.value = 'ready'
  } catch {
    if (props.path === path && seq === docxSeq) docxState.value = 'error'
  }
}

watch(
  () => [props.path, info.value?.type, props.refreshKey],
  () => {
    if (isExcel.value && info.value) void renderExcel()
    else if (isDocx.value && info.value) void renderDocx()
  },
)

// 容器宽度变化（拖拽工作区面板 / 窗口缩放）→ transform 等比缩放适配；观察器随 host 挂载接入
let pptScaleRaf = 0
let pptResizeObserver: ResizeObserver | null = null

function schedulePptScale() {
  if (pptScaleRaf) cancelAnimationFrame(pptScaleRaf)
  pptScaleRaf = requestAnimationFrame(() => {
    pptScaleRaf = 0
    applyPptScale()
  })
}

function attachPptScaleObserver() {
  const host = pptHost.value
  if (host && !pptResizeObserver && typeof ResizeObserver !== 'undefined') {
    pptResizeObserver = new ResizeObserver(schedulePptScale)
    pptResizeObserver.observe(host)
  }
}

onUnmounted(() => {
  pptResizeObserver?.disconnect()
  pptResizeObserver = null
  if (pptScaleRaf) cancelAnimationFrame(pptScaleRaf)
})

// 切换文件时重置为源码模式
watch(() => props.path, () => { viewMode.value = 'code' })

const codeHtml = computed(() => {
  const inf = info.value
  if (!inf || inf.type !== 'text') return ''
  const content = String(inf.content ?? '').replace(/\r\n?/g, '\n')
  const lang = LANG_MAP[extOf(inf.name)]
  if (lang && hljs.getLanguage(lang)) {
    try {
      return hljs.highlight(content, { language: lang }).value
    } catch {
      /* 高亮失败按纯文本 */
    }
  }
  return escapeHtml(content)
})

const gutterText = computed(() => {
  const inf = info.value
  if (!inf || inf.type !== 'text') return ''
  const lines = String(inf.content ?? '').replace(/\r\n?/g, '\n').split('\n').length
  let nums = ''
  for (let i = 1; i <= lines; i++) nums += i + '\n'
  return nums
})

/** HTML 渲染模式下的 srcdoc 内容 */
const htmlSrcdoc = computed(() => {
  const inf = info.value
  if (!inf || inf.type !== 'text') return ''
  return String(inf.content ?? '')
})

/** md 预览渲染（复用聊天区同一 renderMarkdown 出口） */
const mdHtml = computed(() => {
  const inf = info.value
  if (!inf || inf.type !== 'text') return ''
  return renderMarkdown(String(inf.content ?? ''))
})

function escapeHtml(s: unknown): string {
  return String(s ?? '')
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#39;')
}

/** 加载文件内容：过期响应丢弃（对齐旧 open 的竞态防护） */
async function load(path: string) {
  info.value = null
  loadError.value = ''
  loading.value = true
  try {
    const res = await readFileContent(path, useSessionStore().currentSessionId)
    if (props.path !== path) return
    // 后端读取失败以 200 + {error} 返回
    const err = (res as WorkspaceFileContent & { error?: string }).error
    if (err) loadError.value = err
    else info.value = res
  } catch (e) {
    if (props.path === path) loadError.value = e instanceof Error ? e.message : t('filePreview.loadFailed')
  } finally {
    if (props.path === path) loading.value = false
  }
}

watch(
  () => [props.path, props.refreshKey],
  () => {
    void load(props.path)
  },
  { immediate: true },
)

function reveal() {
  void revealWorkspaceFile(props.path, useSessionStore().currentSessionId)
}

/** 下载：fetch 原件字节 → blob 触发浏览器下载（文件名取路径尾段） */
async function downloadFile() {
  try {
    const res = await fetch(rawFileUrl(props.path, useSessionStore().currentSessionId))
    if (!res.ok) return
    const blob = await res.blob()
    const url = URL.createObjectURL(blob)
    const a = document.createElement('a')
    a.href = url
    a.download = props.path.replace(/\\/g, '/').split('/').filter(Boolean).pop() ?? 'file'
    document.body.appendChild(a)
    a.click()
    a.remove()
    setTimeout(() => URL.revokeObjectURL(url), 4000)
  } catch {
    /* 下载失败静默（原件字节端点失败时 reveal/open 仍可用） */
  }
}

/** 从本地打开：系统默认程序打开工作区原件 */
function openLocal() {
  void openWorkspaceFile(props.path, useSessionStore().currentSessionId).catch(() => {})
}
</script>

<template>
  <div class="fp-root">
    <div class="fp-body">
      <div v-if="loading" class="fp-notice"><GIcon name="spinner" spin /><span>{{ t('common.loading') }}</span></div>
      <div v-else-if="loadError" class="fp-notice">
        <GIcon name="triangle-alert" /><span>{{ loadError }}</span>
      </div>
      <template v-else-if="info">
        <!-- HTML 渲染模式：iframe srcdoc -->
        <iframe
          v-if="isHtml && viewMode === 'render' && info.type === 'text'"
          class="fp-html-frame"
          :srcdoc="htmlSrcdoc"
          sandbox="allow-scripts allow-popups allow-popups-to-escape-sandbox"
        ></iframe>
        <!-- md 渲染模式：renderMarkdown + .mat-md 阅读态排版（全局类，与资料库同一套长文规格） -->
        <div
          v-else-if="isMd && viewMode === 'render' && info.type === 'text'"
          class="fp-md-view"
        >
          <!-- eslint-disable-next-line vue/no-v-html —— md 渲染经 renderMarkdown 统一出口（对齐聊天区） -->
          <div class="mat-md" v-html="mdHtml"></div>
        </div>
        <!-- text：行号列 + hljs 高亮（编辑模式） -->
        <template v-else-if="info.type === 'text'">
          <div class="fp-code-wrap">
            <div class="fp-gutter">{{ gutterText }}</div>
            <pre class="fp-code"><code class="hljs" v-html="codeHtml"></code></pre>
          </div>
          <div v-if="info.truncated" class="fp-truncated">
            <i class="fas fa-scissors"></i> {{ t('filePreview.truncated') }}
          </div>
        </template>
        <!-- image：raw 字节直出 -->
        <div v-else-if="info.type === 'image'" class="fp-imgwrap">
          <img :src="rawFileUrl(info.path, useSessionStore().currentSessionId)" :alt="info.name" />
        </div>
        <!-- pptx：pptx-preview 分页渲染（状态浮层盖在 host 上，host 常驻供库挂载） -->
        <div v-else-if="isPptx" class="fp-ppt-wrap">
          <div v-if="pptState === 'loading'" class="fp-ppt-status">
            <GIcon name="spinner" spin /><span>{{ t('common.loading') }}</span>
          </div>
          <div v-else-if="pptState === 'error'" class="fp-ppt-status">
            <GIcon name="triangle-alert" /><span>{{ t('filePreview.loadFailed') }}</span>
            <div class="fp-ppt-acts">
              <button class="fp-reveal" @click="renderPptx"><GIcon name="retry" />{{ t('common.retry') }}</button>
              <button class="fp-reveal" @click="reveal"><GIcon name="folder" />{{ t('filePreview.reveal') }}</button>
            </div>
          </div>
          <div ref="pptHost" class="fp-ppt-host"><div ref="pptScaler" class="fp-ppt-scaler"></div></div>
        </div>
        <!-- .ppt 旧格式：暂不支持页内渲染，元信息 + 资源管理器定位 -->
        <div v-else-if="isPptLegacy" class="fp-notice">
          <i class="fas fa-file-powerpoint"></i>
          <span>{{ t('filePreview.pptNotice') }}</span>
          <button class="fp-reveal" @click="reveal">
            <GIcon name="folder" />{{ t('filePreview.reveal') }}
          </button>
        </div>
        <!-- Excel：SheetJS 值网格（sheet 页签 + 行号表格；行/列超限截断提示） -->
        <div v-else-if="isExcel" class="fp-xlsx-wrap">
          <div v-if="excelState === 'loading'" class="fp-ppt-status">
            <GIcon name="spinner" spin /><span>{{ t('common.loading') }}</span>
          </div>
          <div v-else-if="excelState === 'error'" class="fp-ppt-status">
            <GIcon name="triangle-alert" /><span>{{ t('filePreview.loadFailed') }}</span>
            <div class="fp-ppt-acts">
              <button class="fp-reveal" @click="renderExcel"><GIcon name="retry" />{{ t('common.retry') }}</button>
            </div>
          </div>
          <template v-else>
            <div v-if="excelSheets.length > 1" class="fp-xlsx-tabs">
              <button
                v-for="(s, i) in excelSheets"
                :key="s.name"
                class="fp-xlsx-tab"
                :class="{ active: i === activeSheet }"
                @click="switchSheet(i)"
              >{{ s.name }}</button>
            </div>
            <div class="fp-xlsx-scroll">
              <table class="fp-xlsx-grid">
                <tbody>
                  <tr v-for="(row, r) in excelRows" :key="r">
                    <td class="fp-xlsx-num">{{ r + 1 }}</td>
                    <td v-for="(cell, c) in row" :key="c" class="fp-xlsx-cell">{{ cell }}</td>
                  </tr>
                </tbody>
              </table>
            </div>
            <div v-if="excelTruncated" class="fp-truncated">
              <i class="fas fa-scissors"></i> {{ t('filePreview.excelTruncated', { rows: EXCEL_MAX_ROWS, cols: EXCEL_MAX_COLS }) }}
            </div>
          </template>
        </div>
        <!-- Word：mammoth 转语义 HTML（.mat-md 阅读排版，与资料库 md 同规格） -->
        <div v-else-if="isDocx" class="fp-docx-wrap">
          <div v-if="docxState === 'loading'" class="fp-ppt-status">
            <GIcon name="spinner" spin /><span>{{ t('common.loading') }}</span>
          </div>
          <div v-else-if="docxState === 'error'" class="fp-ppt-status">
            <GIcon name="triangle-alert" /><span>{{ t('filePreview.loadFailed') }}</span>
            <div class="fp-ppt-acts">
              <button class="fp-reveal" @click="renderDocx"><GIcon name="retry" />{{ t('common.retry') }}</button>
              <button class="fp-reveal" @click="reveal"><GIcon name="folder" />{{ t('filePreview.reveal') }}</button>
            </div>
          </div>
          <!-- eslint-disable-next-line vue/no-v-html —— mammoth 输出为文档语义 HTML（标题/段落/列表/表格/内联图片） -->
          <div v-else class="fp-docx-view"><div class="mat-md" v-html="docxHtml"></div></div>
        </div>
        <!-- 文件操作条：下载 / 从本地打开 / 在文件夹中显示（全类型通用，挂预览层底部） -->
        <div v-if="info" class="fp-file-acts">
          <button class="fp-act" :title="t('filePreview.downloadTip')" @click="downloadFile">
            <GIcon name="download" />{{ t('filePreview.download') }}
          </button>
          <button class="fp-act" :title="t('filePreview.openLocalTip')" @click="openLocal">
            <GIcon name="external" />{{ t('filePreview.openLocal') }}
          </button>
          <button class="fp-act" :title="t('filePreview.reveal')" @click="reveal">
            <GIcon name="folder" />{{ t('filePreview.revealFolder') }}
          </button>
        </div>
        <!-- 其余二进制：不支持页内渲染，提示 + 资源管理器定位 -->
        <div v-else class="fp-notice">
          <i class="fas fa-file-circle-question"></i>
          <span>{{ t('filePreview.binary') }}</span>
          <button class="fp-reveal" @click="reveal">
            <GIcon name="folder" />{{ t('filePreview.reveal') }}
          </button>
        </div>
      </template>
    </div>
    <!-- 模式切换（html/md 专属）：编辑=行号源码 / 预览=渲染，归底部状态条 -->
    <div v-if="!props.sourceOnly && (isHtml || isMd) && info?.type === 'text'" class="fp-foot">
      <div class="fp-mode-toggle">
        <button
          class="fp-mode-btn"
          :class="{ active: viewMode === 'code' }"
          title="编辑"
          @click="viewMode = 'code'"
        ><GIcon name="code" /></button>
        <button
          class="fp-mode-btn"
          :class="{ active: viewMode === 'render' }"
          title="预览"
          @click="viewMode = 'render'"
        ><GIcon name="eye" /></button>
      </div>
    </div>
  </div>
</template>

<style>
/* 平移旧 FileViewer 预览半边样式（fp- 前缀全局，依赖页面 CSS 变量） */
.fp-root { flex: 1; min-height: 0; min-width: 0; display: flex; flex-direction: column; }
/* 底部状态条：仅模式切换钮（html/md），上边线与内容断开 */
.fp-foot { display: flex; align-items: center; padding: 5px 11px; border-top: 1px solid var(--border-color); flex-shrink: 0; min-width: 0; }

.fp-body { flex: 1; min-height: 0; display: flex; flex-direction: column; overflow: hidden; }
/* 拉伸对齐：短内容时代码区/行号列仍铺满预览层高度（align-items 默认 stretch） */
.fp-code-wrap { flex: 1; overflow: auto; display: flex; font-family: 'JetBrains Mono', 'Fira Code', 'Noto Sans SC Variable', 'Noto Sans SC', 'Microsoft YaHei', monospace; font-size: 13px; line-height: 1.6; }
/* 行号列钉左侧：背景必须不透明（内容从底下滑过），淡显只走文字色 color-mix——
   元素级 opacity 会让背景半透明，横向滚动时代码透出行号列=「内容与行号重叠」 */
.fp-gutter { position: sticky; left: 0; z-index: 1; flex-shrink: 0; padding: 9px 9px 9px 13px; text-align: right; color: color-mix(in srgb, var(--text-muted) 75%, transparent); white-space: pre; user-select: none; background: var(--bg-sidebar); border-right: 1px solid var(--border-color); }
.fp-code { margin: 0; padding: 9px 14px; }
.fp-code code { display: block; font-family: inherit; font-size: inherit; line-height: inherit; white-space: pre; background: transparent !important; padding: 0; }
.fp-truncated { flex-shrink: 0; padding: 5px 11px; border-top: 1px solid var(--border-color); color: var(--text-muted); font-size: 10.5px; }
.fp-truncated i { margin-right: 4px; }

/* 文件操作条：下载 / 从本地打开 / 在文件夹中显示（全类型通用，贴预览层底部） */
.fp-file-acts {
  flex-shrink: 0;
  display: flex;
  align-items: center;
  gap: 2px;
  padding: 4px 10px;
  border-top: 1px solid var(--border-color);
}
.fp-act {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  border: none;
  background: transparent;
  cursor: pointer;
  color: var(--text-muted);
  font-size: 11px;
  font-family: inherit;
  padding: 4px 9px;
  border-radius: 6px;
  transition: color 0.12s, background 0.12s;
}
.fp-act:hover { color: var(--text-primary); background: var(--bg-hover); }
.fp-act .g-icon { width: 11px; height: 11px; }

.fp-notice { flex: 1; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 9px; color: var(--text-muted); font-size: 11.5px; }
.fp-notice i { font-size: 20px; opacity: 0.6; }

/* pptx 预览：灰底画布竖排白纸片（对齐 docx 预览的纸面规格），状态浮层盖在 host 上 */
.fp-ppt-wrap { position: relative; flex: 1; min-height: 0; overflow: auto; display: flex; flex-direction: column; align-items: center; background: var(--bg-codeblock); }

/* ===== 办公文档纸面（xlsx/docx/pptx）：固定白底深字，不随主题翻黑（对齐 Office 阅读习惯）。
   变量作用域整面翻色：容器内所有规则与 .mat-md 排版自动落到纸面色板，日夜两主题同貌 ===== */
.fp-xlsx-wrap,
.fp-docx-wrap,
.fp-ppt-wrap {
    --text-primary: #1f2328;
    --text-secondary: #57657a;
    --text-muted: #8a94a3;
    --border-color: #e4e9ee;
    --bg-codeblock: #ffffff;
    --bg-sidebar: #f5f6f8;
    --bg-hover: #f0f2f5;
    --bg-active: #e8ebef;
    --mat-ink: #1c2128;
    --mat-ink-2: #3c4551;
    --mat-mut: #6b7480;
    --mat-faint: #8b949e;
    --mat-line: #e6ebf0;
    --mat-line-2: #eef1f4;
    --mat-accent: #3d5a80;
    --mat-accent-wash: rgba(61, 90, 128, 0.08);
    --mat-card: #ffffff;
    --mat-wash: #ffffff;
    --mat-wash-2: #f5f6f8;
    --mat-hair: rgba(31, 35, 40, 0.06);
    --mat-lift: 0 1px 2px rgba(31, 35, 40, 0.06), 0 8px 24px rgba(31, 35, 40, 0.10);
    background: #ffffff;
    color: #1f2328;
}

/* Excel 值网格：sheet 页签行 + 冻结首行行号列的滚动表格 */
.fp-xlsx-wrap { flex: 1; min-height: 0; display: flex; flex-direction: column; overflow: hidden; }

/* Word 阅读视图：mat-md 阅读排版容器（规格与资料库 md 一致），自身滚动 */
.fp-docx-wrap { flex: 1; min-height: 0; display: flex; flex-direction: column; overflow: hidden; background: var(--bg-codeblock); }
.fp-docx-view { flex: 1; min-height: 0; overflow: auto; padding: 18px 26px; }
.fp-docx-view .mat-md { max-width: 760px; margin: 0 auto; background: transparent; border: none; padding: 0; }
.fp-xlsx-tabs { flex-shrink: 0; display: flex; align-items: center; gap: 2px; padding: 5px 10px 0; overflow-x: auto; }
.fp-xlsx-tab {
  flex-shrink: 0;
  border: none;
  background: transparent;
  color: var(--text-secondary);
  font-size: 11.5px;
  font-family: inherit;
  padding: 4px 11px;
  border-radius: 7px 7px 0 0;
  cursor: pointer;
  transition: background 0.12s, color 0.12s;
}
.fp-xlsx-tab:hover { color: var(--text-primary); background: var(--bg-hover); }
.fp-xlsx-tab.active { color: var(--text-primary); background: var(--bg-active); }
.fp-xlsx-scroll { flex: 1; min-height: 0; overflow: auto; background: var(--bg-codeblock); }
.fp-xlsx-grid { border-collapse: collapse; font-size: 12px; line-height: 1.5; min-width: 100%; }
.fp-xlsx-grid td {
  border: 1px solid color-mix(in srgb, var(--border-color) 60%, transparent);
  padding: 3px 10px;
  color: var(--text-primary);
  white-space: pre-wrap;
  word-break: break-word;
  max-width: 340px;
}
/* 行号列钉左侧：不透明底 + 淡显（对齐 .fp-gutter 口径，横向滚动不重叠） */
.fp-xlsx-num {
  position: sticky;
  left: 0;
  background: var(--bg-sidebar);
  color: color-mix(in srgb, var(--text-muted) 75%, transparent);
  text-align: right;
  min-width: 38px;
  user-select: none;
}
.fp-ppt-host { width: 100%; display: flex; flex-direction: column; align-items: center; padding: 16px 12px 34px; }
.fp-ppt-scaler { width: 100%; display: flex; flex-direction: column; align-items: center; }
.fp-ppt-host .pptx-preview-wrapper { background: transparent; display: flex; flex-direction: column; align-items: center; gap: 14px; }
.fp-ppt-host .pptx-preview-wrapper > div { background: #ffffff; border: 1px solid var(--border-color); border-radius: 4px; box-shadow: 0 1px 2px rgba(31, 35, 40, 0.06), 0 8px 24px rgba(31, 35, 40, 0.07); overflow: hidden; }
.fp-ppt-status { position: absolute; inset: 0; z-index: 2; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 9px; background: var(--bg-codeblock); color: var(--text-muted); font-size: 11.5px; }
.fp-ppt-status i { font-size: 20px; opacity: 0.6; }
.fp-ppt-acts { display: flex; gap: 9px; }

.fp-imgwrap { flex: 1; overflow: auto; display: flex; align-items: center; justify-content: center; padding: 14px; }
.fp-imgwrap img { max-width: 100%; max-height: 100%; border-radius: 7px; }

/* HTML 模式切换按钮组 */
.fp-mode-toggle { margin-left: auto; display: flex; gap: 1px; background: var(--bg-hover); border-radius: 6px; padding: 2px; flex-shrink: 0; }
.fp-mode-btn { border: none; background: transparent; color: var(--text-muted); font-size: 10.5px; padding: 3px 7px; border-radius: 5px; cursor: pointer; transition: all 0.15s; display: inline-flex; align-items: center; }
.fp-mode-btn:hover { color: var(--text-primary); }
.fp-mode-btn.active { background: var(--bg-sidebar); color: var(--text-primary); box-shadow: 0 1px 3px rgba(0,0,0,0.08); }

/* md 预览：滚动容器 + 居中长文（排版走全局 .mat-md） */
.fp-md-view { flex: 1; min-height: 0; overflow-y: auto; padding: 24px 30px 52px; }
.fp-md-view .mat-md { max-width: 672px; margin: 0 auto; }

/* HTML iframe 渲染区 */
.fp-html-frame { flex: 1; border: none; width: 100%; background: #fff; }

/* PowerPoint 系列定位按钮 */
.fp-reveal {
  display: inline-flex; align-items: center; gap: 6px;
  background: var(--bg-hover); border: 1px solid var(--border-color); border-radius: 7px;
  color: var(--text-primary); font-size: 11px; padding: 5px 12px; cursor: pointer;
}
.fp-reveal:hover { background: var(--bg-active); }
.fp-reveal i { color: var(--text-muted); }
</style>
