<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useWorkspaceStore } from '@/stores/workspace'
import { useSessionStore } from '@/stores/session'
import { usePreviewStore } from '@/stores/preview'
import { readFileContent } from '@/api/config'
import { useTheme } from '@/composables/theme'
import { buildMarkdownPage, isMarkdownFile } from '@/utils/markdownPage'
import { baseName, changeKeyOf } from '@/utils/steps'
import { fileTypeMeta, type FileTypeMeta } from '@/utils/fileMeta'
import type { AgentStep } from '@/types'

/**
 * 消息尾部变更清单（汇总条 + 折叠行式清单，对照板 D 形态）：
 * 从本条消息 steps 派生 edit/write/delete 变更，按文件聚合去重。
 * 默认收起为一条文字链触发器（对照板 v3 A3：完全去壳，正文色弱一档，
 * hover 才起面提亮；op 计数保留、分隔点随壳一起去掉），
 * 点开展开为分组行式清单（对照板 v2 B2 形态）：按 写入→修改→删除 归堆，
 * 组头 = op 色「动作 · N」小标题 + 通栏细线（行内 op 字随组头退场，非零组才显），
 * 组内一文件一行（30px）：类型色块 + 目录面包屑（>3 段折叠中段）+ 文件名 + 预览文字链；
 * 删除行删线、无预览、降透明。
 * 「预览」按类型路由到聊天位预览签（FileTabsView）：html 渲染效果（srcdoc）、
 * md 转阅读页、其余文件走 FilePreview 代码/图片预览；删除行无预览。
 */
const props = defineProps<{ steps: AgentStep[] }>()
const { t } = useI18n()
const ws = useWorkspaceStore()
const previewStore = usePreviewStore()
const { isLight } = useTheme()

/** 清单展开态（每条消息各自记忆，默认收起只显汇总条） */
const expanded = ref(false)

const OP_LABEL = computed<Record<string, string>>(() => ({
  write: t('changes.write'),
  edit: t('changes.edit'),
  delete: t('changes.delete'),
}))

interface ChangedFile {
  path: string
  op: 'write' | 'edit' | 'delete'
  /** 类型色块（label + .icon-* 取色类），派生时一次算好避免渲染期间重复求值 */
  tile: FileTypeMeta
}

/** 文件终态 op（对齐审查面板 fileState）：末步 delete > 含 edit > write */
function opOf(steps: AgentStep[]): ChangedFile['op'] {
  if (steps[steps.length - 1]?.toolName === 'delete') return 'delete'
  return steps.some((s) => s.toolName === 'edit') ? 'edit' : 'write'
}

/** 按路径聚合本条消息的变更步骤（同文件多次操作合并为一条） */
const files = computed<ChangedFile[]>(() => {
  const byPath = new Map<string, AgentStep[]>()
  for (const s of props.steps) {
    const key = changeKeyOf(s)
    if (!key) continue
    const list = byPath.get(key)
    if (list) list.push(s)
    else byPath.set(key, [s])
  }
  return [...byPath].map(([path, steps]) => ({ path, op: opOf(steps), tile: fileTypeMeta(path) }))
})

/** 汇总条分段：按 写入/修改/删除 计数，只显非零段（避免「删除 0」噪音） */
const segments = computed(() =>
  (['write', 'edit', 'delete'] as const)
    .map((op) => ({ op, n: files.value.filter((f) => f.op === op).length }))
    .filter((s) => s.n > 0),
)

/** 分组清单（B2）：按 写入→修改→删除 归堆，只显非零组；组内按路径排序 */
const groups = computed(() =>
  (['write', 'edit', 'delete'] as const)
    .map((op) => ({
      op,
      items: files.value
        .filter((f) => f.op === op)
        .sort((a, b) => a.path.localeCompare(b.path)),
    }))
    .filter((g) => g.items.length > 0),
)

/**
 * 目录面包屑（行内目录段）：去掉文件末段，' › ' 连接；
 * >3 段折叠中段为 …，根级文件显「工作区根」（折叠规则对齐 BrowserPane 地址栏）
 */
function dirCrumb(path: string): string {
  const segs = path.split('/').filter(Boolean).slice(0, -1)
  if (!segs.length) return t('changes.wsRoot')
  if (segs.length > 3) return [segs[0], '…', segs[segs.length - 1]].join(' › ')
  return segs.join(' › ')
}

/** 预览路由：html/md → 读内容走浏览器 Tab（md 转阅读页）；读取失败回落预览层；其余文件直接预览层 */
async function open(f: ChangedFile) {
  const htmlLike = /\.html?$/i.test(f.path)
  const mdLike = isMarkdownFile(f.path)
  if (!htmlLike && !mdLike) {
    ws.openFilePreview(f.path)
    return
  }
  try {
    const res = await readFileContent(f.path, useSessionStore().currentSessionId)
    if (res.type === 'text') {
      const content = String(res.content ?? '')
      // 第三参传文件语义路径：浏览器 Tab 地址栏显示面包屑并解锁 reveal 等文件动作
      previewStore.openHtml(
        mdLike ? buildMarkdownPage(content, isLight.value) : content,
        baseName(f.path),
        f.path,
      )
      return
    }
  } catch {
    // 读取失败回落文件预览层（其内有加载错误态 UI）
  }
  ws.openFilePreview(f.path)
}
</script>

<template>
  <div v-if="files.length" class="cfd">
    <!-- 汇总条：默认收起，只报总数与各 op 计数；chevron 指向展开方向（open 转 90°） -->
    <button
      class="cfd-sum"
      :class="{ open: expanded }"
      type="button"
      :title="t('changes.summary', { n: files.length })"
      @click="expanded = !expanded"
    >
      <GIcon name="chevron-right" class="cfd-chev" />
      <span class="cfd-sum-n">{{ t('changes.summary', { n: files.length }) }}</span>
      <template v-for="seg in segments" :key="seg.op">
        <span class="cfd-sum-c" :class="seg.op">{{ OP_LABEL[seg.op] }} {{ seg.n }}</span>
      </template>
    </button>
    <!-- 分组清单（B2）：按 写入→修改/删除 归堆，组头带计数+通栏细线；删除行删线无预览 -->
    <div v-show="expanded" class="cfd-list">
      <div v-for="g in groups" :key="g.op" class="cfd-grp">
        <div class="cfd-grp-h">
          <span class="cfd-grp-n" :class="g.op">{{ OP_LABEL[g.op] }} · {{ g.items.length }}</span>
          <span class="cfd-grp-line"></span>
        </div>
        <div v-for="f in g.items" :key="f.path" class="cfd-row" :class="f.op" :title="f.path">
          <span class="cfd-tt" :class="f.tile.cls">{{ f.tile.label }}</span>
          <span class="cfd-dir">{{ dirCrumb(f.path) }} ›</span>
          <span class="cfd-name">{{ baseName(f.path) }}</span>
          <button v-if="f.op !== 'delete'" class="cfd-pv" @click="open(f)">
            {{ t('changes.preview') }}
            <i class="fas fa-arrow-up-right-from-square"></i>
          </button>
        </div>
      </div>
    </div>
  </div>
</template>

<style>
/* 消息尾部变更清单（cfd- 前缀全局；汇总条 + 折叠行式清单，op 色仅用于文字） */
.cfd {
  margin-top: 2px;
}
/* 触发器（对照板 v3 A3 文字链）：完全去壳——无填充无描边无发丝线，
   正文色弱一档，hover 才起微染面并提亮；夜间不再需要 #131820 防透光处理 */
.cfd-sum {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  padding: 3px 6px;
  margin-left: -6px; /* 文字与内容左缘齐平，hover 面外扩补偿 */
  border-radius: 6px;
  cursor: pointer;
  user-select: none;
  text-align: left;
  font-family: inherit;
  background: transparent;
  border: none;
  transition: background 0.12s;
}
.cfd-sum:hover { background: var(--bg-hover); }
.cfd-chev {
  color: var(--text-muted);
  font-size: 9px;
  transition: transform 0.15s;
}
.cfd-sum.open .cfd-chev { transform: rotate(90deg); }
.cfd-sum-n {
  font-size: 11.5px;
  font-weight: 600;
  color: var(--text-secondary);
  transition: color 0.12s;
}
.cfd-sum:hover .cfd-sum-n { color: var(--text-primary); }
.cfd-sum-c { font-size: 10.5px; }
.cfd-sum-c.write { color: #34d399; }
.cfd-sum-c.edit { color: #f59e0b; }
.cfd-sum-c.delete { color: var(--text-muted); }
body.light-theme .cfd-sum-c.write { color: #059669; }
body.light-theme .cfd-sum-c.edit { color: #b45309; }

/* 展开清单：无框行式，hover 起面 */
.cfd-list { margin-top: 4px; }
.cfd-row {
  display: flex;
  align-items: center;
  gap: 8px;
  height: 30px;
  padding: 0 10px;
  border-radius: 8px;
  transition: background 0.12s;
}
.cfd-row:hover { background: var(--bg-hover); }
/* 类型块：底色由 .icon-* 的 currentColor 派生，不逐类补底色 */
.cfd-tt {
  flex-shrink: 0;
  width: 16px;
  height: 16px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border-radius: 4px;
  background: color-mix(in srgb, currentColor 14%, transparent);
  font-family: 'JetBrains Mono', monospace;
  font-size: 7.5px;
  font-weight: 700;
  letter-spacing: -0.3px;
}
.cfd-dir {
  font-family: 'JetBrains Mono', monospace;
  font-size: 10.5px;
  color: var(--text-muted);
  flex: 0 1 auto;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.cfd-name {
  font-family: 'JetBrains Mono', monospace;
  font-size: 11.5px;
  font-weight: 600;
  color: var(--text-primary);
  flex: 0 1 auto;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
/* 组头（B2）：op 色「动作 · N」+ 通栏细线；组间 8px，行内 op 字随组头退场 */
.cfd-grp + .cfd-grp { margin-top: 8px; }
.cfd-grp-h {
  display: flex;
  align-items: center;
  gap: 7px;
  height: 22px;
  padding: 0 10px;
  font-size: 10.5px;
}
.cfd-grp-n { font-weight: 600; }
.cfd-grp-n.write { color: #34d399; }
.cfd-grp-n.edit { color: #f59e0b; }
.cfd-grp-n.delete { color: var(--text-muted); }
body.light-theme .cfd-grp-n.write { color: #059669; }
body.light-theme .cfd-grp-n.edit { color: #b45309; }
.cfd-grp-line { flex: 1; height: 1px; background: var(--line); }
/* 删除行：降透明 + 名称删除线表「已移除」，无预览动作故无 hover 面 */
.cfd-row.delete { opacity: 0.78; }
.cfd-row.delete .cfd-name {
  color: var(--text-muted);
  text-decoration: line-through;
}
.cfd-row.delete:hover { background: transparent; }
/* 预览：行尾无边框文字链，避免框中框挤占行宽 */
.cfd-pv {
  margin-left: auto;
  flex-shrink: 0;
  display: inline-flex;
  align-items: center;
  gap: 4px;
  cursor: pointer;
  border: none;
  background: transparent;
  padding: 0;
  color: var(--text-secondary);
  font-size: 10.5px;
  transition: color 0.12s;
}
.cfd-pv:hover { color: var(--text-primary); }
.cfd-pv i { font-size: 8.5px; }
</style>
