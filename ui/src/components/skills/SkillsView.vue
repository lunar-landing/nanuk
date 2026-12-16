<script setup lang="ts">
import { computed, nextTick, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { getSkillDetail, installMarketSkill, revealSkillFolder, searchMarketSkills } from '@/api/config'
import { useSkillsStore } from '@/stores/skills'
import { useBrowserStore } from '@/stores/browser'
import { useUiStore } from '@/stores/ui'
import { enhanceCodeBlocks, escapeHtml, renderMarkdown } from '@/utils/markdown'
import type { MarketSkillInfo, SkillDetail, SkillInfo } from '@/types'

/**
 * 技能管理中心（V1 卡网格，任务中心同源的整栏覆盖视图）：
 * 页头 = 大标题 + 启用计数 + 重新扫描（手工建目录后的显式刷新）+ 凹槽分段（已安装/市场）+ 搜索；
 * 已安装 290px 定宽卡：名称 + 常驻开关 / 描述 3 行 / scripts·refs chips / hover 动作（打开文件夹·卸载）；
 * 点卡进详情二级页（V4 凹槽分段标签页：概览 / SKILL.md / 脚本 / 附属文档）；
 * 市场同款网格换卡尾（来源 + installs + 安装钮），未搜索时空态给热词直达。
 * 数据与开关在 skills store（与任务/资料视图互斥），市场态为组件级会话态。
 */
const skills = useSkillsStore()
/** 技能详情代码块预览 = 内联页：走面板浏览器签 */
const browser = useBrowserStore()
const { t } = useI18n()

const view = ref<'installed' | 'market'>('installed')

const totalCount = computed(() => skills.list.length)

// 已安装本地过滤：名称 + 描述，输入即滤（与任务卡搜索纪律一致）
const kw = ref('')
const filtered = computed(() => {
  const q = kw.value.trim().toLowerCase()
  if (!q) return skills.list
  return skills.list.filter((s) => `${s.name} ${s.description ?? ''}`.toLowerCase().includes(q))
})

const scriptsOf = (s: SkillInfo) => (s.scripts ?? []).filter(Boolean).length
const refsOf = (s: SkillInfo) => (s.references ?? []).filter(Boolean).length

// ===== 已安装动作 =====
async function onReveal(s: SkillInfo) {
  try {
    await revealSkillFolder(s.dir || s.name)
  } catch (e) {
    useUiStore().error(t('settings.openFolderFailed', { msg: e instanceof Error ? e.message : String(e) }))
  }
}
async function onUninstall(s: SkillInfo) {
  const ui = useUiStore()
  const ok = await ui.confirm({
    title: t('skills.uninstallConfirm', { name: s.name }),
    danger: true,
    confirmText: t('common.delete'),
  })
  if (!ok) return
  try {
    await skills.remove(s)
  } catch (e) {
    ui.error(t('settings.deleteFailed', { msg: e instanceof Error ? e.message : String(e) }))
  }
}

// ===== 详情二级页（双 tab）：SKILL.md 主文档独立成 tab；「文件」tab = 左树右预览的文件树阅读器 =====
// 结构约定（目录名/frontmatter/脚本自动注册）见 service::skills；阅读器只负责导航与预览
const detail = ref<SkillDetail | null>(null)
const detailLoading = ref(false)
const detailError = ref('')
const detailOpen = computed(() => detail.value !== null || detailLoading.value || detailError.value !== '')
/** 二级页 tab：md=SKILL.md 主文档；files=文件树阅读器 */
const kdTab = ref<'md' | 'files'>('md')
/** 文件树选中项：技能目录内相对路径（默认 SKILL.md；目录节点选中显示目录说明/写入指引） */
const kdSel = ref('SKILL.md')
/** 代码块增强作用域：选中项切换重建 DOM，需整段重扫（dataset.enhanced 防重） */
const kdRoot = ref<HTMLElement | null>(null)

interface TreeNode {
  path: string
  name: string
  isDir: boolean
  depth: number
}
/** 文件树节点：目录（含空目录）在前 + 文件，按路径排序；深度 = 路径段数-1 */
const treeNodes = computed<TreeNode[]>(() => {
  const d = detail.value
  if (!d) return []
  const nodes: TreeNode[] = [
    ...(d.dirs ?? []).map((p) => ({ path: p, name: p.replace(/\/$/, ''), isDir: true, depth: p.split('/').length - 1 })),
    ...(d.files ?? []).map((p) => ({ path: p, name: p.split('/').pop() ?? p, isDir: false, depth: p.split('/').length - 1 })),
  ]
  return nodes.sort((a, b) => a.path.localeCompare(b.path))
})
function isEmptyDir(path: string): boolean {
  return !(detail.value?.files ?? []).some((f) => f.startsWith(path))
}

/** SKILL.md 正文渲染 + 路径 linkify：技能内文件出现处注入跳转锚点（点击=树内选中该文件） */
const detailMd = computed(() => {
  const d = detail.value
  if (!d) return ''
  let html = renderMarkdown(d.content)
  const paths: string[] = [
    ...(d.references ?? []).map((r) => `references/${r.name}`),
    ...(d.scripts ?? []).map((s) => `scripts/${s.file}`),
  ]
    .sort((a, b) => b.length - a.length)
  for (const p of paths) {
    const safe = p.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
    html = html.replace(new RegExp(safe, 'g'), `<span class="kd-jump" data-path="${p}">${p}</span>`)
  }
  return html
})
/** 脚本扩展名 → hljs 语言类（未收录走 code 占位） */
const LANG_BY_EXT: Record<string, string> = {
  py: 'python',
  js: 'javascript',
  ts: 'typescript',
  sh: 'bash',
  ps1: 'powershell',
  rb: 'ruby',
  pl: 'perl',
}
const langOf = (file: string): string => LANG_BY_EXT[file.split('.').pop()?.toLowerCase() ?? ''] ?? 'code'

/** 选中项预览：SKILL.md / references 文档=Markdown；scripts=高亮源码；空目录=写入指引；其余=无预览提示 */
const selPreview = computed(() => {
  const d = detail.value
  const p = kdSel.value
  if (!d) return null
  if (p === 'SKILL.md') return { kind: 'md' as const, cap: 'SKILL.md', html: detailMd.value, note: '', hint: '' }
  const refDoc = (d.references ?? []).find((r) => `references/${r.name}` === p)
  if (refDoc) return { kind: 'md' as const, cap: p, html: renderMarkdown(refDoc.content), note: '', hint: '' }
  const sc = (d.scripts ?? []).find((s) => `scripts/${s.file}` === p)
  if (sc) {
    const html = `<pre><code class="language-${langOf(sc.file)}">${escapeHtml(sc.content)}</code></pre>`
    return { kind: 'code' as const, cap: sc.file, html, note: sc.description, hint: '' }
  }
  if ((d.dirs ?? []).includes(p)) {
    const dn = p.replace(/\/$/, '')
    const hint = dn === 'scripts' ? t('skills.emptyScripts') : dn === 'references' ? t('skills.emptyRefs') : ''
    return { kind: 'emptydir' as const, cap: p, html: '', note: '', hint }
  }
  return { kind: 'binary' as const, cap: p, html: '', note: '', hint: t('skills.noPreview') }
})
function selectNode(n: TreeNode) {
  // 目录仅作结构导航：点击不触发预览切换（预览只属于文件）
  if (n.isDir) return
  kdSel.value = n.path
}
/** SKILL.md 路径 linkify 点击：切到「文件」tab 并在树内选中该文件（.sel 高亮即导航反馈） */
function goToNode(path: string) {
  kdTab.value = 'files'
  kdSel.value = path
}
function fileIcon(f: string): string {
  const ext = f.split('.').pop()?.toLowerCase() ?? ''
  return ext === 'py' || ext === 'js' ? 'file-code' : 'file'
}
/** 详情页开关/卸载动作复用已安装逻辑，按详情数据构造 SkillInfo 视图 */
const detailAsSkill = computed<SkillInfo | null>(() =>
  detail.value
    ? {
        name: detail.value.name,
        dir: detail.value.dir,
        description: detail.value.description,
        source: 'global',
        enabled: true,
        scripts: [],
        references: [],
      }
    : null,
)
/** frontmatter 除 name/description/version 外的其余键值（license/author 等），正文已剥离故在标题行补位 */
const extraMeta = computed(() =>
  Object.entries(detail.value?.meta ?? {}).filter(([k]) => k !== 'name' && k !== 'description' && k !== 'version'),
)
/** 技能目录绝对路径（名称 tooltip 与 reveal 动作同源） */
const detailPath = computed(() => `~/.nanuk/skills/${detail.value?.dir ?? ''}`)

/** 过期响应守卫：连点/关闭后迟到的响应不再渲染 */
let detailSeq = 0
async function openDetail(s: SkillInfo) {
  const seq = ++detailSeq
  detail.value = null
  detailError.value = ''
  kdTab.value = 'md'
  kdSel.value = 'SKILL.md'
  detailLoading.value = true
  try {
    const d = await getSkillDetail(s.dir || s.name)
    if (seq === detailSeq) detail.value = d
  } catch (e) {
    if (seq === detailSeq) detailError.value = e instanceof Error ? e.message : String(e)
  } finally {
    if (seq === detailSeq) detailLoading.value = false
  }
}
function closeDetail() {
  detailSeq++
  detail.value = null
  detailError.value = ''
  detailLoading.value = false
}
// 详情载入与选中项/tab 切换后统一增强代码块（预览重建 DOM 需重绑）；SKILL.md 路径跳转锚点同步重挂
watch([detail, kdTab, kdSel], async () => {
  if (!detail.value) return
  await nextTick()
  if (kdRoot.value) {
    enhanceCodeBlocks(kdRoot.value, (html) => browser.openHtml(html))
    kdRoot.value.querySelectorAll('.kd-jump').forEach((el) => {
      el.addEventListener('click', (ev) => {
        ev.stopPropagation()
        const p = (el as HTMLElement).dataset.path
        if (p) goToNode(p)
      })
    })
  }
})
async function uninstallFromDetail() {
  const s = detailAsSkill.value
  if (!s) return
  await onUninstall(s)
  if (!skills.list.some((x) => x.name === s.name)) closeDetail()
}
// 挂载即拉数据（原 openView 语义：进设置技能页可见最新清单；重扫按钮共用 load）
onMounted(() => {
  void skills.load()
})

// ===== 技能市场（skills.sh 代理搜索 + GitHub 技能包安装） =====
const marketQuery = ref('')
const marketResults = ref<MarketSkillInfo[]>([])
const marketLoading = ref(false)
const marketError = ref('')
const marketSearched = ref(false)
const installingId = ref('')
/** 市场空态快捷词，点击直接搜索 */
const HOT_KEYWORDS = ['pdf', 'docx', 'frontend', 'testing', 'writing']
/** 结果预演空态的静态示例卡（中间卡可点，以 pdf 试搜真实结果） */
const PREVIEW_PANES = [
  { icon: 'fas fa-globe', name: 'web-scrape', src: 'commontools/web-scrape', installs: '1.2k' },
  { icon: 'fab fa-github', name: 'pdf-processing', src: 'anthropics/skills · pdf', installs: '18.2k' },
  { icon: 'fas fa-globe', name: 'ocr-scan', src: 'commontools/ocr-scan', installs: '3.4k' },
]

async function searchMarket(word?: string) {
  if (word !== undefined) marketQuery.value = word
  const q = marketQuery.value.trim()
  if (!q || marketLoading.value) return
  marketLoading.value = true
  marketError.value = ''
  try {
    marketResults.value = await searchMarketSkills(q)
    marketSearched.value = true
  } catch (e) {
    marketError.value = e instanceof Error ? e.message : String(e)
  } finally {
    marketLoading.value = false
  }
}
async function onInstall(m: MarketSkillInfo) {
  if (!m.installable || m.installed || installingId.value) return
  installingId.value = m.id
  try {
    await installMarketSkill(m.id)
    m.installed = true
    await skills.rescan() // 安装落盘后刷新已安装列表
  } catch (e) {
    useUiStore().error(t('settings.installFailed', { msg: e instanceof Error ? e.message : String(e) }))
  } finally {
    installingId.value = ''
  }
}
function formatInstalls(n: number): string {
  return n >= 1000 ? `${(n / 1000).toFixed(1).replace(/\.0$/, '')}k` : String(n)
}
</script>

<template>
  <section class="skills-view">
    <!-- ===== 详情二级页：SKILL.md 正文 + 脚本/附属文档清单，返回回列表 ===== -->
    <template v-if="detailOpen">
      <header class="kv-head">
        <button type="button" class="kv-back" @click="closeDetail">
          <i class="fas fa-arrow-left"></i>
          <span>{{ t('skills.back') }}</span>
        </button>
        <template v-if="detail">
          <div class="kd-title-row">
            <span class="kv-tile"><GIcon name="database" /></span>
            <h1 class="kd-name" :title="detailPath">{{ detail.name }}</h1>
            <span v-if="detail.meta.version" class="kv-chip kd-ver"><i class="fas fa-tag"></i>{{ detail.meta.version }}</span>
            <span v-for="[k, v] in extraMeta" :key="k" class="kv-chip">{{ k }}: {{ v }}</span>
            <span class="spring"></span>
            <button
              type="button"
              class="sv-switch"
              :class="{ on: skills.isEnabled(detailAsSkill!) }"
              :title="skills.isEnabled(detailAsSkill!) ? t('settings.disableTip') : t('settings.enableTip')"
              @click="skills.setEnabled(detail.name, !skills.isEnabled(detailAsSkill!))"
            >
              <span class="knob"></span>
            </button>
            <button type="button" class="kv-ia kd-act" :title="t('settings.openFolderTitle')" @click="onReveal(detailAsSkill!)">
              <GIcon name="folder" />
            </button>
            <button type="button" class="kv-ia danger kd-act" :title="t('settings.uninstallTitle')" @click="uninstallFromDetail">
              <GIcon name="trash" />
            </button>
          </div>
          <div v-if="detail.description" class="kd-desc">{{ detail.description }}</div>
          <!-- 凹槽分段（沿用列表页 .kv-seg 语言）：SKILL.md 主文档独立 tab；「文件」tab 带全量计数 -->
          <div class="kv-seg kd-seg">
            <button type="button" :class="{ on: kdTab === 'md' }" @click="kdTab = 'md'">
              <GIcon name="file" />SKILL.md
            </button>
            <button type="button" :class="{ on: kdTab === 'files' }" @click="kdTab = 'files'">
              <GIcon name="folder" />{{ t('skills.tabFiles') }}
              <span class="k">{{ (detail.files?.length ?? 0) + (detail.dirs?.length ?? 0) }}</span>
            </button>
          </div>
        </template>
      </header>
      <div ref="kdRoot" class="kv-body kd-body">
        <div v-if="detailLoading" class="kv-empty">
          <GIcon name="spinner" spin />
        </div>
        <div v-else-if="detailError" class="kv-empty">
          <GIcon name="triangle-alert" />
          <div class="kve-title">{{ t('skills.loadFailed') }}</div>
          <div class="kve-hint">{{ detailError }}</div>
        </div>
        <!-- SKILL.md 主文档 tab -->
        <div v-else-if="detail && kdTab === 'md'" class="kd-card">
          <div class="kd-cap"><GIcon name="file" /><span>SKILL.md</span></div>
          <!-- eslint-disable-next-line vue/no-v-html —— md 渲染经 renderMarkdown 统一出口（对齐聊天区）；路径跳转锚点点击切「文件」tab -->
          <div class="mat-md kd-md" v-html="detailMd"></div>
        </div>
        <!-- 文件树阅读器：左树=技能目录全量导航（空目录带「空」标），右栏=选中项预览 -->
        <div v-else-if="detail" class="kd-explorer">
          <div class="kd-tree-pane">
            <div class="kd-tree-cap">{{ detail.dir }}/</div>
            <div
              v-for="n in treeNodes"
              :key="n.path"
              class="kd-tree-row"
              :class="{ sel: kdSel === n.path, emptyDir: n.isDir && isEmptyDir(n.path) }"
              :style="{ paddingLeft: 10 + n.depth * 14 + 'px' }"
              :title="n.isDir && isEmptyDir(n.path) ? t('skills.emptyDir') : n.path"
              @click="selectNode(n)"
            >
              <GIcon :name="n.isDir ? 'folder' : fileIcon(n.path)" />
              <span>{{ n.name }}</span>
              <span v-if="n.isDir && isEmptyDir(n.path)" class="k-empty">{{ t('skills.emptyDir') }}</span>
            </div>
          </div>
          <div class="kd-preview">
            <template v-if="selPreview">
              <div class="kd-cap"><GIcon :name="selPreview.kind === 'code' ? 'file-code' : 'file'" /><span>{{ selPreview.cap }}</span></div>
              <div v-if="selPreview.note" class="kd-note">{{ selPreview.note }}</div>
              <!-- eslint-disable-next-line vue/no-v-html —— md 渲染/脚本源码均经统一转义出口 -->
              <div
                v-if="selPreview.kind === 'md' || selPreview.kind === 'code'"
                class="kd-md"
                :class="selPreview.kind === 'md' ? 'mat-md' : 'kd-src'"
                v-html="selPreview.html"
              ></div>
              <div v-else class="kd-empty-dir">
                <GIcon name="folder" />
                <div class="hint">{{ selPreview.hint || t('skills.noPreview') }}</div>
              </div>
            </template>
          </div>
        </div>
      </div>
    </template>

    <!-- ===== 列表页：页头 + 卡网格 ===== -->
    <template v-else>
    <!-- 页头：大标题式（sv-head 语言），已安装/市场分段与搜索框同行（分段右靠） -->
    <header class="kv-head">
      <div class="kv-title-row">
        <h1>{{ t('skills.title') }}</h1>
        <span class="kv-count">{{ skills.enabledCount }}/{{ totalCount }} {{ t('skills.enabled') }}</span>
        <span class="spring"></span>
        <!-- 重扫只留图标，语义走 title；关闭入口收回侧栏技能项（再点即收起） -->
        <button type="button" class="kv-icon" :title="t('skills.rescanHint')" @click="skills.rescan()">
          <i class="fas" :class="skills.loading ? 'fa-circle-notch fa-spin' : 'fa-rotate'"></i>
        </button>
      </div>
      <div class="kv-tools">
        <!-- 一框两用语义：已安装=本地即时过滤；市场=远端搜索（回车触发） -->
        <label v-if="view === 'installed'" class="kv-search">
          <GIcon name="search" />
          <input v-model="kw" type="text" :placeholder="t('skills.searchInstalled')" />
        </label>
        <label v-else class="kv-search">
          <GIcon name="search" />
          <input
            v-model="marketQuery"
            type="text"
            :placeholder="t('settings.marketSearchPlaceholder')"
            @keydown.enter="searchMarket()"
          />
        </label>
        <!-- 凹槽分段贴搜索行右端：双子视图切换与检索工具同层收进一行 -->
        <div class="kv-seg">
          <button type="button" :class="{ on: view === 'installed' }" @click="view = 'installed'">
            <i class="fas fa-puzzle-piece"></i>{{ t('settings.installedSkills') }}
            <span class="k">{{ totalCount }}</span>
          </button>
          <button type="button" :class="{ on: view === 'market' }" @click="view = 'market'">
            <i class="fas fa-store"></i>{{ t('settings.skillMarket') }}
          </button>
        </div>
      </div>
    </header>

    <div class="kv-body">
      <!-- ===== 已安装 ===== -->
      <template v-if="view === 'installed'">
        <div v-if="skills.loading && !totalCount" class="kv-empty">
          <GIcon name="spinner" spin />
        </div>
        <div v-else-if="!totalCount" class="kv-empty kv-empty-hero">
          <svg class="empty-art" viewBox="0 0 216 128" aria-hidden="true">
            <defs>
              <radialGradient id="sk-glow-g" cx="50%" cy="45%" r="55%"><stop offset="0%" stop-color="rgba(74,222,128,0.22)"/><stop offset="100%" stop-color="rgba(74,222,128,0)"/></radialGradient>
              <linearGradient id="sk-cube" x1="0" y1="0" x2="1" y2="1"><stop offset="0%" stop-color="rgba(74,222,128,0.34)"/><stop offset="100%" stop-color="rgba(74,222,128,0.1)"/></linearGradient>
            </defs>
            <ellipse cx="108" cy="72" rx="92" ry="44" fill="url(#sk-glow-g)" opacity="0.5"/>
            <path d="M108 76 L70 92 L108 108 L146 92 Z" style="fill: var(--art-fill); stroke: var(--art-line-2)"/>
            <path d="M108 62 L70 78 L108 94 L146 78 Z" style="fill: var(--art-fill); stroke: var(--art-line-3)"/>
            <path d="M108 46 L70 62 L108 78 L146 62 Z" fill="url(#sk-cube)" stroke="#4ade80"/>
            <path d="M84 76 L84 62 M132 76 L132 62 M108 92 L108 78" style="stroke: var(--art-line-4)"/>
          </svg>
          <div class="kve-title">{{ t('skills.emptyTitle') }}</div>
          <div class="kve-hint">{{ t('skills.emptyHint') }}</div>
          <button type="button" class="kve-btn" @click="skills.rescan()">
            <i class="fas fa-arrows-rotate"></i>{{ t('skills.rescan') }}
          </button>
        </div>
        <div v-else-if="!filtered.length" class="kv-empty">
          <GIcon name="search" />
          <div class="kve-title">{{ t('materials.filterEmpty') }}</div>
        </div>
        <ul v-else class="kv-grid">
          <li
            v-for="s in filtered"
            :key="s.name"
            class="kv-card kd-go"
            :class="{ off: !skills.isEnabled(s) }"
            @click="openDetail(s)"
          >
            <div class="kv-top">
              <span class="kv-tile"><GIcon name="database" /></span>
              <span class="kv-nm" :title="s.dir ? `~/.nanuk/skills/${s.dir}` : s.name">{{ s.name }}</span>
              <button
                type="button"
                class="sv-switch"
                :class="{ on: skills.isEnabled(s) }"
                :title="skills.isEnabled(s) ? t('settings.disableTip') : t('settings.enableTip')"
                @click.stop="skills.setEnabled(s.name, !skills.isEnabled(s))"
              >
                <span class="knob"></span>
              </button>
            </div>
            <div class="kv-desc" :title="s.description">{{ s.description || t('settings.noDesc') }}</div>
            <div class="kv-foot">
              <span class="kv-chip"><GIcon name="code" />{{ scriptsOf(s) }} {{ t('settings.scripts') }}</span>
              <span class="kv-chip"><GIcon name="book" />{{ refsOf(s) }} {{ t('settings.references') }}</span>
              <span class="kv-acts">
                <button type="button" class="kv-ia" :title="t('settings.openFolderTitle')" @click.stop="onReveal(s)">
                  <GIcon name="folder" />
                </button>
                <button type="button" class="kv-ia danger" :title="t('settings.uninstallTitle')" @click.stop="onUninstall(s)">
                  <GIcon name="trash" />
                </button>
              </span>
            </div>
          </li>
        </ul>
      </template>

      <!-- ===== 技能市场 ===== -->
      <template v-else>
        <div v-if="marketLoading" class="kv-empty">
          <GIcon name="spinner" spin />
        </div>
        <div v-else-if="marketError" class="kv-empty">
          <GIcon name="triangle-alert" />
          <div class="kve-title">{{ marketError }}</div>
        </div>
        <div v-else-if="!marketSearched" class="kv-empty kve-preview">
          <div class="kve-cap">{{ t('skills.previewCap') }}</div>
          <div class="kve-peek">
            <div
              v-for="(p, pi) in PREVIEW_PANES"
              :key="p.name"
              class="kv-card kve-pk"
              :class="pi === 1 ? 'mid' : 'ghost'"
              @click="pi === 1 && searchMarket('pdf')"
            >
              <div class="kv-top">
                <span class="kv-tile">
                  <i :class="p.icon"></i>
                </span>
                <span class="kv-nm">{{ p.name }}</span>
              </div>
              <div class="kv-src">{{ p.src }}</div>
              <div class="kv-foot">
                <span class="kv-chip"><GIcon name="download" />{{ p.installs }}</span>
                <!-- 中帧可点但执行的是试搜，按钮如实标为搜索；两侧纯展示帧保留安装外观 -->
                <span v-if="pi === 1" class="kv-inst"><GIcon name="search" />{{ t('skills.previewSearchBtn') }}</span>
                <span v-else class="kv-inst"><GIcon name="download" />{{ t('settings.installBtn') }}</span>
              </div>
            </div>
          </div>
          <div class="kve-hot">
            <button v-for="w in HOT_KEYWORDS" :key="w" type="button" class="kv-hot" @click="searchMarket(w)">
              {{ w }}
            </button>
          </div>
          <div class="kve-try">{{ t('skills.previewTry') }}</div>
        </div>
        <div v-else-if="!marketResults.length" class="kv-empty">
          <i class="fas fa-ghost"></i>
          <div class="kve-title">{{ t('settings.noMarketResults') }}</div>
        </div>
        <ul v-else class="kv-grid">
          <li v-for="m in marketResults" :key="m.id" class="kv-card">
            <div class="kv-top">
              <span class="kv-tile">
                <i :class="m.installable ? 'fab fa-github' : 'fas fa-globe'"></i>
              </span>
              <span class="kv-nm" :title="m.id">{{ m.name }}</span>
            </div>
            <div class="kv-src" :title="m.source">{{ m.source }}</div>
            <div class="kv-foot">
              <span class="kv-chip"><GIcon name="download" />{{ formatInstalls(m.installs) }}</span>
              <button
                v-if="m.installed"
                type="button"
                class="kv-inst done"
                disabled
              >
                <GIcon name="check" />{{ t('settings.installedTag') }}
              </button>
              <button
                v-else
                type="button"
                class="kv-inst"
                :class="{ off: !m.installable }"
                :disabled="!m.installable || installingId === m.id"
                :title="m.installable ? '' : t('settings.notInstallableTip')"
                @click="onInstall(m)"
              >
                <i :class="installingId === m.id ? 'fas fa-circle-notch fa-spin' : 'fas fa-download'"></i>
                {{ m.installable ? t('settings.installBtn') : t('settings.notInstallable') }}
              </button>
            </div>
          </li>
        </ul>
      </template>
    </div>
    </template>
  </section>
</template>

<style scoped>
/* ===== 设置弹窗内嵌面板（原整栏覆盖视图迁入「扩展 → 技能」；高度交 settings-body 的 flex 子项） ===== */
.skills-view {
  flex: 1;
  min-height: 0;
  position: relative; /* 详情二级页 absolute 覆盖的定位基准 */
  display: flex;
  flex-direction: column;
}

/* ===== 页头（大标题式，对齐 scheds-view sv-head 规格） ===== */
.kv-head {
  padding: 0;
  flex-shrink: 0;
}
.kv-title-row {
  display: flex;
  align-items: flex-end;
  gap: 10px;
  margin-bottom: 16px;
}
.kv-title-row h1 {
  margin: 0;
  font-size: 24px;
  font-weight: 650;
  letter-spacing: -0.02em;
  line-height: 1.2;
  color: var(--text-primary);
}
.kv-count {
  font-family: 'JetBrains Mono', 'Fira Code', monospace;
  font-size: 11.5px;
  color: var(--text-muted);
  margin-bottom: 5px;
}
.spring {
  flex: 1;
}
/* 返回（详情页头，图标 + 文字胶囊） */
.kv-back {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  height: 30px;
  padding: 0 13px;
  border: 1px solid var(--border-color);
  border-radius: 9px;
  background: transparent;
  color: var(--text-secondary);
  font-size: 12.5px;
  cursor: pointer;
  transition: background 0.15s ease, color 0.15s ease;
}
.kv-back:hover {
  background: var(--bg-hover);
  color: var(--text-primary);
}
/* 图标钮（列表页头重扫）：28px ghost，与卡角标 .kv-ia 同族语言 */
.kv-icon {
  width: 28px;
  height: 28px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border: none;
  border-radius: 8px;
  background: transparent;
  color: var(--text-muted);
  cursor: pointer;
  transition: background 0.15s ease, color 0.15s ease;
}
.kv-icon:hover {
  background: var(--bg-hover);
  color: var(--text-primary);
}
.kv-icon i {
  font-size: 12.5px;
}

/* 凹槽分段：已安装/市场（track 浅槽，active 浮起白片） */
.kv-seg {
  display: inline-flex;
  gap: 2px;
  padding: 3px;
  border-radius: 10px;
  background: var(--mat-wash);
  margin-bottom: 14px;
}
.kv-seg button {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  border: none;
  background: transparent;
  cursor: pointer;
  font-size: 12.5px;
  color: var(--text-secondary);
  padding: 6px 14px;
  border-radius: 8px;
  transition: background 0.15s ease, color 0.15s ease;
}
.kv-seg button:hover {
  color: var(--text-primary);
}
.kv-seg button.on {
  background: var(--bg-surface);
  color: var(--text-primary);
  font-weight: 600;
  box-shadow: 0 1px 3px rgba(0, 0, 0, 0.08);
}
.kv-seg .k {
  font-family: 'JetBrains Mono', 'Fira Code', monospace;
  font-size: 10.5px;
  color: var(--text-muted);
}

/* 搜索行：左检索框 + 右视图分段 */
.kv-tools {
  display: flex;
  align-items: center;
  gap: 10px;
  padding-bottom: 16px;
  border-bottom: 1px solid var(--border-color);
}
/* 分段落在搜索行右端：自身 14px 下边距归零（详情页 .kd-seg 仍依赖它，故不改基座），
   靠 margin-left:auto 顶到行尾，宽度不参与挤压搜索框 */
.kv-tools .kv-seg {
  margin-left: auto;
  margin-bottom: 0;
  flex-shrink: 0;
}
.kv-search {
  display: flex;
  align-items: center;
  gap: 8px;
  height: 30px;
  width: 100%;
  max-width: 320px;
  padding: 0 11px;
  border: 1px solid var(--border-color);
  border-radius: 8px;
  background: var(--bg-surface);
}
.kv-search i {
  font-size: 10.5px;
  color: var(--text-muted);
}
.kv-search input {
  flex: 1;
  min-width: 0;
  border: none;
  outline: none;
  background: transparent;
  font-size: 12px;
  color: var(--text-primary);
}
.kv-search input::placeholder {
  color: var(--text-muted);
}

/* ===== 主体与网格（定宽列，任务卡同规） ===== */
.kv-body {
  flex: 1;
  overflow-y: auto;
  /* 迁入设置页后左右内边距归零：与零边距页头（标题/搜索/分段）左缘对齐，外框间距由 settings-body 统一给 */
  padding: 18px 0 24px;
}
.kv-grid {
  list-style: none;
  margin: 0;
  padding: 0;
  display: grid;
  grid-template-columns: repeat(auto-fill, 290px);
  gap: 12px;
}

/* 卡骨架：与 gv-card 同规格（边框/圆角/hover 提亮），停用整卡降透明 */
.kv-card {
  display: flex;
  flex-direction: column;
  border: 1px solid var(--border-color);
  border-radius: 14px;
  background: var(--bg-surface);
  padding: 14px 16px 12px;
  transition: border-color 0.18s ease, box-shadow 0.18s ease;
}
.kv-card:hover {
  border-color: color-mix(in srgb, var(--text-muted) 55%, var(--border-color));
  box-shadow: 0 4px 14px rgba(0, 0, 0, 0.06);
}
.kv-card.off {
  opacity: 0.55;
}
.kv-top {
  display: flex;
  align-items: center;
  gap: 9px;
}
.kv-tile {
  width: 26px;
  height: 26px;
  border-radius: 7px;
  background: var(--mat-accent-wash);
  color: var(--mat-accent);
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: 11.5px;
  flex-shrink: 0;
}
.kv-nm {
  font-family: 'JetBrains Mono', 'Fira Code', monospace;
  font-size: 12.5px;
  font-weight: 650;
  color: var(--text-primary);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.kv-desc {
  font-size: 11.5px;
  color: var(--text-secondary);
  line-height: 1.65;
  margin: 9px 0 10px;
  display: -webkit-box;
  -webkit-line-clamp: 3;
  -webkit-box-orient: vertical;
  overflow: hidden;
  min-height: 57px;
}
/* 市场卡中段：来源仓库（描述字段市场不提供，占位等高保持网格整齐） */
.kv-src {
  font-family: 'JetBrains Mono', 'Fira Code', monospace;
  font-size: 11px;
  color: var(--text-muted);
  margin: 9px 0 10px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  min-height: 18px;
}
.kv-foot {
  display: flex;
  align-items: center;
  gap: 6px;
  border-top: 1px dashed var(--border-color);
  padding-top: 9px;
  margin-top: auto;
}
.kv-chip {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  font-family: 'JetBrains Mono', 'Fira Code', monospace;
  font-size: 10px;
  color: var(--text-muted);
  background: var(--mat-wash);
  border-radius: 5px;
  padding: 2px 7px;
}
.kv-chip i {
  font-size: 9px;
}
.kv-acts {
  margin-left: auto;
  display: flex;
  gap: 3px;
  opacity: 0;
  transition: opacity 0.15s ease;
}
.kv-card:hover .kv-acts {
  opacity: 1;
}
.kv-ia {
  width: 24px;
  height: 24px;
  border: none;
  border-radius: 6px;
  background: transparent;
  color: var(--text-muted);
  font-size: 10.5px;
  cursor: pointer;
}
.kv-ia:hover {
  background: var(--bg-hover);
  color: var(--text-primary);
}
.kv-ia.danger:hover {
  background: rgba(209, 73, 91, 0.12);
  color: var(--error);
}

/* 安装钮：市场卡尾右对齐 */
.kv-inst {
  margin-left: auto;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  border: none;
  cursor: pointer;
  font-size: 11px;
  padding: 5px 12px;
  border-radius: 7px;
  background: var(--text-primary);
  color: var(--bg-app);
  flex-shrink: 0;
}
.kv-inst:hover {
  opacity: 0.86;
}
.kv-inst.done,
.kv-inst:disabled {
  background: var(--mat-wash);
  color: var(--text-muted);
  cursor: default;
  opacity: 1;
}

/* 开关：沿用任务卡 sv-switch 视觉（30×17 胶囊 + knob），scoped 不复用类故本地补齐 */
.sv-switch {
  margin-left: auto;
  width: 30px;
  height: 17px;
  border: 1px solid var(--border-color);
  border-radius: 999px;
  background: var(--bg-hover);
  position: relative;
  cursor: pointer;
  padding: 0;
  flex-shrink: 0;
}
.sv-switch .knob {
  position: absolute;
  top: 1px;
  left: 1px;
  width: 13px;
  height: 13px;
  border-radius: 50%;
  background: var(--text-muted);
  transition: transform 0.18s ease, background 0.18s ease;
}
.sv-switch.on {
  background: color-mix(in srgb, var(--success) 22%, transparent);
  border-color: color-mix(in srgb, var(--success) 45%, transparent);
}
.sv-switch.on .knob {
  transform: translateX(13px);
  background: var(--success);
}

/* ===== 空态 ===== */
.kv-empty {
  /* 空态在头部以下剩余空间居中（四页统一口径）；盒高 -30px 补偿本页头带多一行分段/搜索 */
  min-height: calc(100% - 30px);
  padding: 24px;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  text-align: center;
  color: var(--text-muted);
  font-size: 12px;
  line-height: 1.9;
}
.kv-empty-hero .kve-title {
  font-size: 15px;
  font-weight: 600;
  color: var(--text-primary);
}
.kv-empty-hero .kve-hint {
  color: var(--text-secondary);
  font-size: 12.5px;
  line-height: 1.85;
  max-width: 400px;
  margin: 0 auto;
}
.kv-empty-hero .kve-btn {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  margin-top: 6px;
  height: 30px;
  padding: 0 13px;
  border: none;
  border-radius: 9px;
  background: var(--text-primary);
  color: var(--bg-app);
  font-size: 12.5px;
  font-weight: 600;
  cursor: pointer;
}
.kv-empty-hero .kve-btn:hover {
  opacity: 0.9;
}
.kv-empty > i {
  font-size: 20px;
  opacity: 0.55;
  margin-bottom: 8px;
}
.kve-title {
  color: var(--text-secondary);
}
.kve-hint {
  font-size: 11px;
  max-width: 380px;
  margin: 0 auto;
}
.kve-hot {
  display: flex;
  justify-content: center;
  gap: 7px;
  margin-top: 12px;
}
.kv-hot {
  border: 1px solid var(--border-color);
  background: var(--bg-surface);
  color: var(--text-secondary);
  font-family: 'JetBrains Mono', 'Fira Code', monospace;
  font-size: 11px;
  padding: 4px 12px;
  border-radius: 20px;
  cursor: pointer;
}
.kv-hot:hover {
  border-color: var(--mat-accent);
  color: var(--mat-accent);
}

/* ===== 市场空态 · 结果预演（I）：中帧实、两侧退晕，演示搜索后会得到什么 ===== */
.kve-preview {
  padding: 44px 0;
}
.kve-cap {
  color: var(--text-secondary);
  margin-bottom: 16px;
}
.kve-peek {
  display: flex;
  justify-content: center;
  align-items: stretch;
  gap: 10px;
}
.kve-pk {
  width: 232px;
  padding: 12px 14px 10px;
  cursor: default;
  transition: transform 0.18s ease, opacity 0.18s ease, box-shadow 0.18s ease;
}
.kve-pk.ghost {
  opacity: 0.45;
  transform: scale(0.94);
  pointer-events: none;
}
.kve-pk.mid {
  cursor: pointer;
}
.kve-pk.mid:hover {
  transform: translateY(-2px);
  box-shadow: 0 8px 22px rgba(0, 0, 0, 0.1);
}
.kve-try {
  margin-top: 12px;
  font-size: 10.5px;
  color: var(--text-muted);
}

/* ===== 详情二级页（kd-）：可点已安装卡 → SKILL.md 正文 + 脚本/附属文档清单 ===== */
.kd-go {
  cursor: pointer;
}
.kd-title-row {
  display: flex;
  align-items: center;
  gap: 10px;
  margin: 16px 0 6px;
}
.kd-title-row .kv-tile {
  width: 30px;
  height: 30px;
  font-size: 13px;
  border-radius: 8px;
}
.kd-name {
  margin: 0;
  font-family: 'JetBrains Mono', 'Fira Code', monospace;
  font-size: 19px;
  font-weight: 650;
  letter-spacing: -0.02em;
  color: var(--text-primary);
}
/* 版本徽章：frontmatter version 有值才出现，强调色底与卡内灰 chip 区分 */
.kd-ver {
  background: var(--mat-accent-wash);
  color: var(--mat-accent);
  font-size: 10.5px;
  padding: 3px 9px;
}
.kd-title-row .sv-switch {
  margin-left: 0;
}
.kd-act {
  width: 28px;
  height: 28px;
  font-size: 12px;
}
.kd-desc {
  font-size: 12.5px;
  color: var(--text-secondary);
  line-height: 1.7;
  margin-bottom: 0;
}
/* 详情分段：与列表页 .kv-seg 同款凹槽，上方留呼吸 */
.kd-seg {
  margin-top: 16px;
}
/* 间距全交给分段的 14px 下边距，不再叠加 */
.kd-body {
  padding-top: 0;
}
.kd-col {
  display: flex;
  flex-direction: column;
  gap: 14px;
}
.kd-card {
  border: 1px solid var(--border-color);
  border-radius: 14px;
  background: var(--bg-surface);
  padding: 18px 24px 20px;
}
.kd-cap {
  display: flex;
  align-items: center;
  gap: 7px;
  font-family: 'JetBrains Mono', 'Fira Code', monospace;
  font-size: 10.5px;
  font-weight: 600;
  letter-spacing: 0.08em;
  text-transform: uppercase;
  color: var(--text-muted);
  margin-bottom: 14px;
}
.kd-cap i {
  font-size: 10px;
}
.kd-md > :deep(*:first-child) {
  margin-top: 0;
}
.kd-md > :deep(*:last-child) {
  margin-bottom: 0;
}
/* 脚本卡描述行：紧跟 cap 下方 */
.kd-note {
  font-size: 12px;  color: var(--text-secondary);
  margin: -6px 0 10px;
}
/* SKILL.md 内文件路径跳转锚点（linkify 注入） */
.kd-jump {
  color: var(--terminal-success, #4aad80);
  cursor: pointer;
  text-decoration: underline dotted;
  text-underline-offset: 3px;
}
.kd-jump:hover {
  color: var(--text-primary);
}
/* 文件结构清单：目录行常显（空目录带「空」标），可预览文件行可点 */
.kd-tree {
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.kd-tree-row {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 10px;
  border-radius: 7px;
  font-family: 'JetBrains Mono', 'Fira Code', monospace;
  font-size: 12px;
  color: var(--text-secondary);
}
.kd-tree-row svg {
  width: 13px;
  height: 13px;
  flex: none;
  opacity: 0.75;
}
.kd-tree-row.jump {
  color: var(--text-primary);
  cursor: pointer;
}
.kd-tree-row.jump:hover {
  background: var(--bg-hover);
  color: var(--terminal-success, #4aad80);
}
.kd-tree-row .k-empty {
  margin-left: auto;
  font-size: 10.5px;
  color: var(--text-muted);
  font-family: inherit;
}
/* 空目录态：结构可见 + 写入指引（对齐引擎自动注册约定） */
.kd-empty-dir {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 6px;
  color: var(--text-muted);
}
.kd-empty-dir svg {
  width: 16px;
  height: 16px;
  opacity: 0.6;
}
.kd-empty-dir .t {
  font-family: 'JetBrains Mono', 'Fira Code', monospace;
  font-size: 12px;
  font-weight: 600;
  color: var(--text-secondary);
}
.kd-empty-dir .hint {
  font-size: 12px;
  color: var(--text-secondary);
  line-height: 1.7;
}
/* 路径跳转落地卡：短高亮提示落点 */
.kd-card.flash {
  animation: kd-flash 1.2s ease;
}
@keyframes kd-flash {
  0%, 55% {
    border-color: var(--terminal-success, #4aad80);
    background: color-mix(in srgb, var(--terminal-success, #4aad80) 7%, var(--bg-surface));
  }
}
/* 文件树阅读器：左树（技能目录导航）+ 右预览（选中项就地阅读）
   高度锁死在 kv-body 内、滚动收敛到两栏自身——预览再长文件树也不跟着滚 */
.kd-explorer {
  display: flex;
  align-items: stretch;
  gap: 12px;
  height: 100%;
  min-height: 0;
  overflow: hidden;
}
.kd-tree-pane {
  flex: none;
  width: 232px;
  overflow-y: auto;
  border: 1px solid var(--border-color);
  border-radius: 9px;
  background: var(--bg-input);
  padding: 8px 6px;
}
.kd-tree-cap {
  font-family: 'JetBrains Mono', 'Fira Code', monospace;
  font-size: 10.5px;
  font-weight: 600;
  letter-spacing: 0.08em;
  color: var(--text-muted);
  padding: 2px 8px 8px;
}
.kd-tree-row {
  display: flex;
  align-items: center;
  gap: 7px;
  padding: 6px 8px;
  border-radius: 6px;
  font-family: 'JetBrains Mono', 'Fira Code', monospace;
  font-size: 12px;
  color: var(--text-secondary);
  cursor: pointer;
  user-select: none;
}
.kd-tree-row svg {
  width: 13px;
  height: 13px;
  flex: none;
  opacity: 0.75;
}
.kd-tree-row span:not(.k-empty) {
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.kd-tree-row:hover {
  background: var(--bg-hover);
  color: var(--text-primary);
}
.kd-tree-row.sel {
  background: color-mix(in srgb, var(--terminal-success, #4aad80) 12%, transparent);
  color: var(--text-primary);
}
.kd-tree-row.sel svg {
  color: var(--terminal-success, #4aad80);
  opacity: 1;
}
.kd-tree-row.emptyDir {
  cursor: default;
}
.kd-tree-row.emptyDir span:first-of-type {
  color: var(--text-muted);
}
.kd-tree-row .k-empty {
  margin-left: auto;
  font-size: 10px;
  color: var(--text-muted);
}
.kd-preview {
  flex: 1;
  min-width: 0;
  min-height: 0;
  overflow-y: auto;
  border: 1px solid var(--border-color);
  border-radius: 9px;
  background: var(--bg-surface);
  padding: 16px 20px 20px;
  overflow-x: hidden;
}
.kd-preview .kd-md {
  font-size: 13px;
}
</style>
