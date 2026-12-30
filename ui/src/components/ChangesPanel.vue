<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useChatStore } from '@/stores/chat'
import { useSessionStore } from '@/stores/session'
import { useWorkspaceStore } from '@/stores/workspace'
import { getUndoMessageChangesStatus, readFileContent } from '@/api/config'
import { baseName, normPath } from '@/utils/steps'
import { reviewFiles } from '@/utils/autoPreview'

/**
 * 工作区「审查」面板（平移旧 changes-panel.js）：
 * 以「对话轮」为组聚合 edit/write/delete 变更，组头显示提问摘要，按时间倒序排列。
 * 数据从当前会话消息派生（chat store 单一数据源）——切会话/后台流自动跟随，
 * 消除旧版 beginGroup/record/rebuild 手动喂数据三件套。
 */
const { t } = useI18n()
const chat = useChatStore()
const sessionStore = useSessionStore()
const ws = useWorkspaceStore()

const LABEL_LIMIT = 40
// 徽标文案表：computed 包裹保证切语言后已挂载组件同步刷新
const BADGE_LABEL = computed<Record<string, string>>(() => ({
  edit: t('changes.edit'),
  write: t('changes.write'),
  delete: t('changes.delete'),
}))

interface ChangeGroup {
  /** 组 id 用消息 id（稳定：hist-{sid}-{i} / msg-*），展开状态以此记忆 */
  id: string
  seq: number
  label: string | null
  files: ReturnType<typeof reviewFiles>
}

interface DiffLine {
  kind: 'context' | 'delete' | 'insert'
  oldLine?: number
  newLine?: number
  text: string
}

function textLines(value: unknown): string[] {
  return typeof value === 'string' ? value.replace(/\r\n/g, '\n').split('\n') : []
}

/** 将一次 edit 转成统一 diff。工具只提供片段文本，行号按片段内相对位置展示。 */
function unifiedDiff(oldValue: unknown, newValue: unknown, lineStart?: number): DiffLine[] {
  const oldLines = textLines(oldValue)
  const newLines = textLines(newValue)
  const oldBase = lineStart
  const newBase = lineStart
  if (!oldLines.length) {
    return newLines.map((text, i) => ({ kind: 'insert', newLine: newBase === undefined ? undefined : newBase + i, text }))
  }
  if (!newLines.length) {
    return oldLines.map((text, i) => ({ kind: 'delete', oldLine: oldBase === undefined ? undefined : oldBase + i, text }))
  }

  // 大片段避免 O(n²) 矩阵占用，按删除后新增展示，仍保留逐行阅读结构。
  if (oldLines.length > 250 || newLines.length > 250) {
    return [
      ...oldLines.map((text, i) => ({ kind: 'delete' as const, oldLine: oldBase === undefined ? undefined : oldBase + i, text })),
      ...newLines.map((text, i) => ({ kind: 'insert' as const, newLine: newBase === undefined ? undefined : newBase + i, text })),
    ]
  }

  const dp = Array.from({ length: oldLines.length + 1 }, () => new Array<number>(newLines.length + 1).fill(0))
  for (let i = oldLines.length - 1; i >= 0; i--) {
    for (let j = newLines.length - 1; j >= 0; j--) {
      dp[i]![j] = oldLines[i] === newLines[j] ? dp[i + 1]![j + 1]! + 1 : Math.max(dp[i + 1]![j]!, dp[i]![j + 1]!)
    }
  }

  const out: DiffLine[] = []
  let i = 0
  let j = 0
  while (i < oldLines.length && j < newLines.length) {
    if (oldLines[i] === newLines[j]) {
      out.push({ kind: 'context', oldLine: oldBase === undefined ? undefined : oldBase + i, newLine: newBase === undefined ? undefined : newBase + j, text: oldLines[i] ?? '' })
      i++
      j++
    } else if (dp[i + 1]![j]! >= dp[i]![j + 1]!) {
      out.push({ kind: 'delete', oldLine: oldBase === undefined ? undefined : oldBase + i, text: oldLines[i] ?? '' })
      i++
    } else {
      out.push({ kind: 'insert', newLine: newBase === undefined ? undefined : newBase + j, text: newLines[j] ?? '' })
      j++
    }
  }
  while (i < oldLines.length) {
    out.push({ kind: 'delete', oldLine: oldBase === undefined ? undefined : oldBase + i, text: oldLines[i] ?? '' })
    i++
  }
  while (j < newLines.length) {
    out.push({ kind: 'insert', newLine: newBase === undefined ? undefined : newBase + j, text: newLines[j] ?? '' })
    j++
  }
  return out
}

interface TargetRange {
  start: number
  end: number
}

function findTargetRange(lines: string[], targetLines: string[]): TargetRange | null {
  if (!targetLines.length || !targetLines.some((line) => line.trim())) return null
  for (let i = 0; i <= lines.length - targetLines.length; i++) {
    if (targetLines.every((line, offset) => lines[i + offset] === line)) return { start: i, end: i + targetLines.length }
  }
  // 位置无法精确匹配时宁可不显示行号，也不拿单行锚点猜测多行片段的起点。
  return null
}

const fileContentCache = ref(new Map<string, string[] | null>())
const undoneGroups = ref(new Set<string>())

function stepDiffLines(step: ChangeGroup['files'][number]['steps'][number], path?: string): DiffLine[] {
  const args = step.toolArgs ?? {}
  const target = step.toolName === 'write' ? args.content : args.new_text
  const lines = path ? fileContentCache.value.get(path) : undefined
  const targetLines = typeof target === 'string' ? textLines(target) : []
  const start = lines && targetLines.length ? findTargetRange(lines, targetLines)?.start : undefined
  const lineStart = start === undefined ? undefined : start + 1
  if (step.toolName === 'write') return unifiedDiff('', args.content, lineStart)
  if (step.toolName === 'edit') return unifiedDiff(args.old_text, args.new_text, lineStart)
  return []
}

async function ensureFileContent(path: string): Promise<string[] | null> {
  const cached = fileContentCache.value.get(path)
  if (cached !== undefined) return cached
  let lines: string[] | null = null
  try {
    const result = await readFileContent(path, sessionStore.currentSessionId)
    lines = result.type === 'text' ? textLines(result.content) : null
  } catch {
    lines = null
  }
  const cache = new Map(fileContentCache.value)
  cache.set(path, lines)
  fileContentCache.value = cache
  return lines
}

const sid = computed(() => sessionStore.currentSessionId ?? '')

/** 从消息列表派生分组：user 消息记为最近提问，assistant 消息按变更工具聚合；无变更轮次不占 seq（对齐旧懒建组） */
const groups = computed<ChangeGroup[]>(() => {
  const out: ChangeGroup[] = []
  let lastQuestion: string | null = null
  let seq = 0
  for (const msg of chat.messagesOf(sid.value)) {
    if (msg.role === 'user') {
      lastQuestion = msg.content
      continue
    }
    const files = reviewFiles(msg.steps, msg.fsChanges)
    if (!files.length) continue
    seq++
    out.push({
      id: msg.undoMessageId ?? msg.id,
      seq,
      label: lastQuestion,
      files,
    })
  }
  return out
})

/** 最新一轮在最上 */
const displayGroups = computed(() => [...groups.value].reverse())

function isUndone(messageId: string): boolean {
  return undoneGroups.value.has(messageId)
}

async function refreshUndoStates() {
  const sessionId = sid.value
  if (!sessionId) {
    undoneGroups.value = new Set()
    return
  }
  const ids = groups.value.map((group) => group.id)
  const next = new Set<string>()
  await Promise.all(ids.map(async (messageId) => {
    try {
      const status = await getUndoMessageChangesStatus(sessionId, messageId)
      if (status.restored) next.add(messageId)
    } catch {
      // 状态读取失败时保留原始审查内容，不影响展开查看。
    }
  }))
  if (sid.value === sessionId) undoneGroups.value = next
}

watch(
  () => `${sid.value}|${groups.value.map((group) => group.id).join(',')}`,
  () => void refreshUndoStates(),
  { immediate: true },
)

function onUndoState(event: Event) {
  const detail = (event as CustomEvent<{ sessionId?: string; messageId?: string; restored?: boolean }>).detail
  if (!detail || detail.sessionId !== sid.value || !detail.messageId) return
  const next = new Set(undoneGroups.value)
  if (detail.restored) next.add(detail.messageId)
  else next.delete(detail.messageId)
  undoneGroups.value = next
}

onMounted(() => window.addEventListener('nanuk-undo-state', onUndoState))
onBeforeUnmount(() => window.removeEventListener('nanuk-undo-state', onUndoState))

// 展开状态：key 为 `${组id}|${路径}`；会话切换时清空（对齐旧 rebuild 行为）
const expanded = ref(new Set<string>())
watch(sid, () => {
  expanded.value = new Set()
  fileContentCache.value = new Map()
})

const listEl = ref<HTMLElement | null>(null)

// 同一文件可能被多轮修改，卡片必须定位到点击的那条消息。仅文件树入口按路径匹配。
watch(
  () => ws.pendingChangeFocus,
  async (focus) => {
    if (!focus) return
    ws.pendingChangeFocus = null
    let selector = ''
    if ('messageId' in focus) {
      const group = groups.value.find((g) => g.id === focus.messageId)
      if (!group) return
      for (const file of group.files) {
        expanded.value.add(group.id + '|' + file.path)
        void ensureFileContent(file.path)
      }
      selector = `[data-group="${CSS.escape(group.id)}"]`
    } else {
      const norm = normPath(focus.path)
      if (!norm) return
      for (const group of displayGroups.value) {
        const file = group.files.find((f) => f.path === norm) ?? group.files.find(
          (f) => f.path.endsWith('/' + norm) || norm.endsWith('/' + f.path),
        )
        if (file) {
          const key = group.id + '|' + file.path
          expanded.value.add(key)
          void ensureFileContent(file.path)
          selector = `[data-key="${CSS.escape(key)}"]`
          break
        }
      }
    }
    if (!selector) return
    await nextTick()
    listEl.value?.querySelector(selector)?.scrollIntoView({ block: 'start', behavior: 'smooth' })
  },
)

async function toggleFile(key: string, path: string) {
  const next = new Set(expanded.value)
  if (next.has(key)) {
    next.delete(key)
  } else {
    next.add(key)
    expanded.value = next
    // 先读取完整文件，diff 使用同一份真实行号。
    await ensureFileContent(path)
    return
  }
  expanded.value = next
}

function truncate(s: unknown, n: number): string {
  const t = String(s ?? '')
  return t.length > n ? t.slice(0, n) + '…' : t
}

</script>

<template>
  <div ref="listEl" class="cp-list">
    <div v-if="displayGroups.length === 0" class="empty-steps">
      <i class="fas fa-code-commit"></i>
      <span>{{ t('changes.empty') }}</span>
    </div>
    <template v-else>
      <div v-for="g in displayGroups" :key="g.id" class="cp-group" :class="{ 'is-undone': isUndone(g.id) }" :data-group="g.id">
        <div class="cp-group-head" :title="g.label ?? ''">
          <span class="cp-group-seq">#{{ g.seq }}</span>
          <span class="cp-group-label">{{ g.label ? truncate(g.label, LABEL_LIMIT) : t('changes.round', { n: g.seq }) }}</span>
          <span class="cp-group-count">{{ t('changes.fileCount', { n: g.files.length }) }}</span>
          <span v-if="isUndone(g.id)" class="cp-undo-state">{{ t('changes.undone') }}</span>
        </div>
        <div
          v-for="f in g.files"
          :key="f.path"
          class="cp-file"
          :class="{ open: expanded.has(g.id + '|' + f.path) }"
          :data-key="g.id + '|' + f.path"
        >
          <div class="cp-head" :title="f.path" @click="toggleFile(g.id + '|' + f.path, f.path)">
            <GIcon name="chevron-right" class="cp-caret" />
            <span class="cp-badge" :class="f.op">{{ BADGE_LABEL[f.op] }}</span>
            <span class="cp-name">{{ baseName(f.path) }}</span>
            <span v-if="f.steps.length" class="cp-count">{{ t('changes.times', { n: f.steps.length }) }}</span>
            <span v-if="isUndone(g.id)" class="cp-file-undo-state">{{ t('changes.undone') }}</span>
          </div>
          <div v-if="expanded.has(g.id + '|' + f.path)" class="cp-diffs">
            <div v-if="!f.steps.length" class="cp-no-diff">{{ t('changes.noTextDiff') }}</div>
            <div v-for="(s, i) in f.steps" :key="i" class="cp-step">
              <!-- delete：红色删除标记 -->
              <template v-if="s.toolName === 'delete'">
                <div class="cp-diff">
                  <div class="cp-line delete">
                    <span class="cp-line-no">—</span>
                    <span class="cp-line-mark">−</span>
                    <span class="cp-line-text">{{ t('changes.fileDeleted') }}</span>
                  </div>
                </div>
              </template>
              <!-- edit：旧文本(红) / 新文本(绿) 对照 -->
              <template v-else-if="s.toolName === 'edit'">
                <div v-if="s.toolArgs?.old_text || s.toolArgs?.new_text" class="cp-diff">
                  <div v-for="(line, lineIndex) in stepDiffLines(s, f.path)" :key="lineIndex" class="cp-line" :class="line.kind">
                    <span class="cp-line-no">{{ line.newLine ?? line.oldLine ?? '' }}</span>
                    <span class="cp-line-mark">{{ line.kind === 'delete' ? '−' : line.kind === 'insert' ? '+' : ' ' }}</span>
                    <span class="cp-line-text">{{ line.text || ' ' }}</span>
                  </div>
                </div>
                <div v-else class="cp-no-diff">{{ t('changes.noTextDiff') }}</div>
              </template>
              <!-- write：全绿 + 写入模式标注 -->
              <template v-else>
                <div v-if="typeof s.toolArgs?.content === 'string'" class="cp-diff">
                  <div v-for="(line, lineIndex) in stepDiffLines(s, f.path)" :key="lineIndex" class="cp-line" :class="line.kind">
                    <span class="cp-line-no">{{ line.newLine ?? line.oldLine ?? '' }}</span>
                    <span class="cp-line-mark">+</span>
                    <span class="cp-line-text">{{ line.text || ' ' }}</span>
                  </div>
                </div>
                <div v-else class="cp-no-diff">{{ t('changes.noTextDiff') }}</div>
              </template>
            </div>
          </div>
        </div>
      </div>
    </template>
  </div>
</template>

<style>
/* 平移旧 changes-panel.js 自注入样式（cp- 前缀全局，依赖页面 CSS 变量与 .empty-steps 空态类） */
.cp-list {
  flex: 1;
  overflow-y: auto;
  padding: 11px;
  display: flex;
  flex-direction: column;
  gap: 13px;
}
.cp-list::-webkit-scrollbar { width: 3px; }
.cp-list::-webkit-scrollbar-thumb { background: var(--scrollbar-thumb); border-radius: 2px; }

/* 对话轮分组 */
.cp-group {
  flex-shrink: 0;
  display: flex;
  flex-direction: column;
  gap: 7px;
}
.cp-group-head {
  display: flex;
  align-items: center;
  gap: 5px;
  padding: 0 2px;
  font-size: 10.5px;
  color: var(--text-muted);
  min-width: 0;
}
.cp-group-seq {
  flex-shrink: 0;
  font-family: 'JetBrains Mono', monospace;
  font-weight: 700;
}
.cp-group-label {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.cp-group-count { margin-left: auto; flex-shrink: 0; }
.cp-undo-state,
.cp-file-undo-state { flex-shrink: 0; color: var(--text-muted); font-size: 10px; font-weight: 700; }
.cp-file-undo-state { margin-left: auto; }
.cp-group.is-undone .cp-file { opacity: 0.78; }

/* 文件行 */
.cp-file {
  flex-shrink: 0;
  border: 1px solid var(--border-color);
  border-radius: 9px;
  overflow: hidden;
}
.cp-head {
  display: flex;
  align-items: center;
  gap: 7px;
  padding: 8px 11px;
  font-size: 11px;
  cursor: pointer;
  user-select: none;
  min-width: 0;
  /* 柔和中性底，与工作区面板底色拉开层次（同 skill-chip 双主题模式） */
  background: rgba(255, 255, 255, 0.08);
}
body.light-theme .cp-head { background: #e4e9ee; }
.cp-head:hover { background: rgba(255, 255, 255, 0.13); }
body.light-theme .cp-head:hover { background: #dde3e9; }
.cp-caret {
  flex-shrink: 0;
  font-size: 10px;
  color: var(--text-muted);
  transition: transform 0.15s;
}
.cp-file.open .cp-caret { transform: rotate(90deg); }
.cp-badge {
  flex-shrink: 0;
  font-size: 9.5px;
  font-weight: 700;
  padding: 1px 6px;
  border-radius: 100px;
}
.cp-badge.edit { color: #f59e0b; background: rgba(245, 158, 11, 0.13); }
.cp-badge.write { color: #34d399; background: rgba(52, 211, 153, 0.13); }
.cp-badge.delete { color: #f87171; background: rgba(248, 113, 113, 0.13); }
body.light-theme .cp-badge.edit { color: #b45309; background: rgba(180, 83, 9, 0.10); }
body.light-theme .cp-badge.write { color: #059669; background: rgba(5, 150, 105, 0.10); }
body.light-theme .cp-badge.delete { color: #b91c1c; background: rgba(185, 28, 28, 0.10); }
.cp-name {
  font-family: 'JetBrains Mono', monospace;
  color: var(--text-primary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.cp-count {
  margin-left: auto;
  flex-shrink: 0;
  font-size: 10.5px;
  color: var(--text-muted);
}

/* diff 展开层 */
.cp-diffs {
  display: flex;
  flex-direction: column;
  gap: 0;
  padding: 3px 0;
  border-top: 1px solid var(--border-color);
}
.cp-no-diff { color: var(--text-muted); font-size: 12px; }
.cp-step {
  min-width: 0;
  padding-bottom: 8px;
}
.cp-step + .cp-step {
  margin-top: 8px;
  padding-top: 8px;
  border-top: 1px solid var(--border-color);
}
.cp-diff {
  display: flex;
  flex-direction: column;
  border-top: 1px solid var(--border-color);
  border-bottom: 1px solid var(--border-color);
  border-left: 0;
  border-right: 0;
  border-radius: 0;
  font-family: 'JetBrains Mono', monospace;
  font-size: 10.5px;
  line-height: 1.65;
}
.cp-line {
  display: grid;
  grid-template-columns: 28px 16px minmax(0, 1fr);
  width: max-content;
  min-width: 100%;
  min-height: 26px;
  white-space: pre-wrap;
  word-break: break-word;
}
.cp-line-no {
  padding: 4px 0;
  color: var(--text-muted);
  text-align: center;
  user-select: none;
  opacity: 0.8;
}
.cp-line-mark {
  padding: 4px 0;
  color: var(--text-muted);
  text-align: center;
  user-select: none;
}
.cp-line-text {
  min-width: max-content;
  padding: 4px 11px 4px 0;
  white-space: pre;
  word-break: normal;
}
.cp-line.context {
  color: var(--text-secondary);
  background: transparent;
}
.cp-line.delete {
  color: var(--error);
  background: color-mix(in srgb, var(--error) 11%, transparent);
}
.cp-line.delete .cp-line-mark { color: var(--error); }
.cp-line.insert {
  color: var(--success);
  background: color-mix(in srgb, var(--success) 11%, transparent);
}
.cp-line.insert .cp-line-mark { color: var(--success); }
.cp-line + .cp-line {
  border-top: 1px solid color-mix(in srgb, var(--border-color) 55%, transparent);
}
</style>
