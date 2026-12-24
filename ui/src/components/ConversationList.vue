<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useSessionStore, DEFAULT_SESSION_TITLE } from '@/stores/session'
import { useChatStore } from '@/stores/chat'
import { useSchedulesStore } from '@/stores/schedules'
import { useUiStore } from '@/stores/ui'
import { useWorkspaceStore } from '@/stores/workspace'
import { sessionRowTime } from '@/utils/format'
import { exportSessionMarkdown } from '@/utils/exportMd'
import { useSessionGroupMode } from '@/composables/sessionGroupMode'
import type { ChatSession } from '@/types'

const sessionStore = useSessionStore()
const chat = useChatStore()
const sched = useSchedulesStore()
const wsStore = useWorkspaceStore()
const { t } = useI18n()
const { mode: groupMode } = useSessionGroupMode()

/** 置顶匹配的路径归一（对齐后端 key() 口径：分隔符折叠+不分大小写） */
function pinAtOf(wsPath: string): string {
  const norm = (p: string) => p.replace(/\//g, '\\').toLowerCase()
  return wsStore.pins.find((r) => norm(r.path) === norm(wsPath))?.pinnedAt ?? ''
}

type Row =
  | { kind: 'group'; key: string; label: string; tip?: string; gkey?: string; folded?: boolean; hasUnread?: boolean; n?: number; pinned?: boolean }
  | { kind: 'session'; key: string; id: string; title: string; active: boolean; streaming: boolean; unread: boolean; time: string; schedCron?: string }

// ===== 工作空间分组折叠（编码模式）：组头点击收起/展开；折叠态持久化；展开即全量 =====
const FOLD_KEY = 'codex-ws-folded'
const foldedGroups = ref<Set<string>>(new Set())

function persistFold() {
  try {
    localStorage.setItem(FOLD_KEY, JSON.stringify([...foldedGroups.value]))
  } catch { /* 存储失败仅内存生效 */ }
}

function restoreFold() {
  try {
    const raw = localStorage.getItem(FOLD_KEY)
    if (raw) foldedGroups.value = new Set(JSON.parse(raw) as string[])
  } catch { /* 坏数据弃用，回默认全展开 */ }
}

function toggleFold(gkey?: string) {
  if (!gkey) return
  if (foldedGroups.value.has(gkey)) foldedGroups.value.delete(gkey)
  else foldedGroups.value.add(gkey)
  persistFold()
}

onMounted(() => {
  restoreFold()
  void wsStore.loadPins()
})

/** 拍板⑤：新会话入未绑定组时若该组折叠，自动展开一次（不对已绑定组的建会行为做隐式展开） */
const knownIds = new Set<string>()
watch(() => sessionStore.sessions, (list) => {
  if (knownIds.size) {
    for (const s of list) {
      if (!knownIds.has(s.id) && !s.workspace && foldedGroups.value.has('none')) {
        foldedGroups.value.delete('none')
        persistFold()
      }
    }
  }
  for (const s of list) knownIds.add(s.id)
}, { immediate: true })

/** 时间桶固定顺序（组头出现顺序） */
const BUCKETS = ['today', 'yesterday', 'week', 'older'] as const
type Bucket = (typeof BUCKETS)[number]

const BUCKET_LABEL: Record<Bucket, string> = {
  today: 'conversation.groupToday',
  yesterday: 'conversation.groupYesterday',
  week: 'conversation.groupWeek',
  older: 'conversation.groupOlder',
}

/** 时间分桶：今天 / 昨天 / 7 天内 / 更早（createdAt 实为会话文件最后修改时间 = 最近活跃） */
function bucketOf(ts: number): Bucket {
  const dayStart = (x: Date) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime()
  const diffDays = Math.round((dayStart(new Date()) - dayStart(new Date(ts))) / 86400000)
  if (diffDays <= 0) return 'today'
  if (diffDays === 1) return 'yesterday'
  if (diffDays < 7) return 'week'
  return 'older'
}

/** 工作区分组名：路径取尾段（正反斜杠归一），全路径作组头悬浮提示；未绑定独立归组 */
function wsGroupOf(ws: string | null | undefined): { key: string; label: string; tip?: string } {
  if (!ws) return { key: 'none', label: t('conversation.groupNoWorkspace') }
  const norm = ws.replace(/\\/g, '/')
  const base = norm.split('/').filter(Boolean).pop() ?? ws
  return { key: ws, label: base, tip: ws }
}

/** 分组计算：通用=时间线（今天/昨天/7天内/更早，组内沿用后端时间倒序）；
    编码=按绑定工作空间归堆，组序=组内最近活跃（遍历序即后端倒序，Map 保序） */
const rows = computed<Row[]>(() => {
  const sessionRow = (s: ChatSession): Row => ({
    kind: 'session',
    key: s.id,
    id: s.id,
    title: s.title,
    active: s.id === sessionStore.currentSessionId,
    streaming: chat.isProcessing(s.id),
    unread: !!chat.unreadBySession[s.id],
    time: sessionRowTime(s.createdAt),
    // 任务运行会话：行首图标换时钟，周期文本作悬浮提示（未命中索引为 undefined）
    schedCron: sched.runSessionById[s.id]?.def.cronText,
  })
  if (groupMode.value === 'workspace') {
    const groups = new Map<string, { meta: { key: string; label: string; tip?: string }; rows: Row[]; hasUnread: boolean }>()
    for (const s of sessionStore.sessions) {
      const g = wsGroupOf(s.workspace)
      const bucket = groups.get(g.key) ?? { meta: g, rows: [], hasUnread: false }
      bucket.rows.push(sessionRow(s))
      if (chat.unreadBySession[s.id]) bucket.hasUnread = true
      groups.set(g.key, bucket)
    }
    const out: Row[] = []
    // 置顶组浮顶：pinnedAt 降序（后置顶者更靠前），其余保持组内最近活跃序
    const entries = [...groups.entries()]
    const pinnedEntries = entries.filter(([k]) => pinAtOf(k))
    const restEntries = entries.filter(([k]) => !pinAtOf(k))
    pinnedEntries.sort((a, b) => (pinAtOf(b[0]) ?? '').localeCompare(pinAtOf(a[0]) ?? ''))
    for (const [, { meta, rows: list, hasUnread }] of [...pinnedEntries, ...restEntries]) {
      const folded = foldedGroups.value.has(meta.key)
      out.push({
        kind: 'group', key: `gw-${meta.key}`, label: meta.label, tip: meta.tip, gkey: meta.key,
        folded, hasUnread, n: list.length, pinned: !!pinAtOf(meta.key),
      })
      if (folded) continue
      out.push(...list)
    }
    return out
  }
  const buckets = new Map<Bucket, Row[]>()
  for (const s of sessionStore.sessions) {
    const b = bucketOf(s.createdAt)
    const arr = buckets.get(b)
    if (arr) arr.push(sessionRow(s))
    else buckets.set(b, [sessionRow(s)])
  }
  const out: Row[] = []
  for (const b of BUCKETS) {
    const list = buckets.get(b)
    if (!list) continue
    out.push({ kind: 'group', key: `g-${b}`, label: t(BUCKET_LABEL[b]) })
    out.push(...list)
  }
  return out
})

/** 刷新新增行：session.refreshSessions 记录的 freshIds（软色落位动画的消费端） */
const freshSet = computed(() => new Set(sessionStore.freshIds))

type TransitionDone = () => void

type SessionRow = Extract<Row, { kind: 'session' }>
type GroupRow = Extract<Row, { kind: 'group' }>

type WorkspaceGroup = GroupRow & { sessions: SessionRow[] }

/** 编码模式用完整分组作为动画单位。把会话行包在同一个容器里，折叠时整体收起，
 * 避免 TransitionGroup 逐行离场造成列表被压扁、下方内容跳动。 */
const workspaceGroups = computed<WorkspaceGroup[]>(() => {
  if (groupMode.value !== 'workspace') return []
  const out: WorkspaceGroup[] = []
  for (const row of rows.value) {
    if (row.kind === 'group') out.push({ ...row, sessions: [] })
    else out[out.length - 1]?.sessions.push(row)
  }
  return out
})

function clearConversationTransition(node: HTMLElement) {
  node.style.transition = ''
  node.style.maxHeight = ''
  node.style.opacity = ''
  node.style.overflow = ''
  node.style.paddingTop = ''
  node.style.paddingBottom = ''
  node.style.marginBottom = ''
}

function runConversationTransition(node: HTMLElement, done: TransitionDone) {
  let finished = false
  let timer = 0
  const finish = () => {
    if (finished) return
    finished = true
    window.clearTimeout(timer)
    node.removeEventListener('transitionend', onEnd)
    clearConversationTransition(node)
    done()
  }
  const onEnd = (event: TransitionEvent) => {
    if (event.target === node && event.propertyName === 'max-height') finish()
  }
  node.addEventListener('transitionend', onEnd)
  timer = window.setTimeout(finish, 320)
  return finish
}

function beforeConversationEnter(el: Element) {
  const node = el as HTMLElement
  const naturalHeight = node.offsetHeight
  const styles = window.getComputedStyle(node)
  node.dataset.transitionHeight = String(naturalHeight)
  node.dataset.transitionPaddingTop = styles.paddingTop
  node.dataset.transitionPaddingBottom = styles.paddingBottom
  node.dataset.transitionMarginBottom = styles.marginBottom
  node.style.overflow = 'hidden'
  node.style.maxHeight = '0px'
  node.style.opacity = '0'
  node.style.paddingTop = '0px'
  node.style.paddingBottom = '0px'
  node.style.marginBottom = '0px'
}

function enterConversation(el: Element, done: TransitionDone) {
  const node = el as HTMLElement
  const finish = runConversationTransition(node, done)
  const height = node.dataset.transitionHeight || String(node.scrollHeight)
  const paddingTop = node.dataset.transitionPaddingTop || '0px'
  const paddingBottom = node.dataset.transitionPaddingBottom || '0px'
  const marginBottom = node.dataset.transitionMarginBottom || '0px'
  node.style.transition = 'max-height .24s cubic-bezier(.22,1,.36,1), opacity .18s ease, padding .24s cubic-bezier(.22,1,.36,1), margin .24s cubic-bezier(.22,1,.36,1)'
  requestAnimationFrame(() => {
    node.style.maxHeight = `${height}px`
    node.style.opacity = '1'
    node.style.paddingTop = paddingTop
    node.style.paddingBottom = paddingBottom
    node.style.marginBottom = marginBottom
  })
  return finish
}

function beforeConversationLeave(el: Element) {
  const node = el as HTMLElement
  node.style.overflow = 'hidden'
  node.style.maxHeight = `${node.offsetHeight}px`
}

function leaveConversation(el: Element, done: TransitionDone) {
  const node = el as HTMLElement
  const finish = runConversationTransition(node, done)
  node.style.transition = 'max-height .24s cubic-bezier(.22,1,.36,1), opacity .18s ease, padding .24s cubic-bezier(.22,1,.36,1), margin .24s cubic-bezier(.22,1,.36,1)'
  requestAnimationFrame(() => {
    node.style.maxHeight = '0px'
    node.style.opacity = '0'
    node.style.paddingTop = '0px'
    node.style.paddingBottom = '0px'
    node.style.marginBottom = '0px'
  })
  return finish
}

// ===== 右键菜单（会话：重命名/导出/归档/删除；工作区组头：置顶/归档项目） =====
const menu = ref({ open: false, x: 0, y: 0, sid: '', kind: 'session' as 'session' | 'workspace', wsPath: '', wsLabel: '', wsPinned: false })

function placeMenu(e: MouseEvent, mh: number) {
  const mw = 160
  let x = e.clientX
  let y = e.clientY
  if (x + mw > window.innerWidth) x = window.innerWidth - mw - 8
  if (y + mh > window.innerHeight) y = window.innerHeight - mh - 8
  return { x, y }
}

function openMenu(e: MouseEvent, sid: string) {
  e.preventDefault()
  const { x, y } = placeMenu(e, 150)
  menu.value = { open: true, x, y, sid, kind: 'session', wsPath: '', wsLabel: '', wsPinned: false }
}

/** 工作区组头右键（编码模式，未绑定组除外）：置顶/取消置顶 + 归档整个项目 */
function openWsMenu(e: MouseEvent, gkey: string | undefined, label: string) {
  if (!gkey || gkey === 'none') return
  e.preventDefault()
  const { x, y } = placeMenu(e, 92)
  menu.value = { open: true, x, y, sid: '', kind: 'workspace', wsPath: gkey, wsLabel: label, wsPinned: !!pinAtOf(gkey) }
}

function closeMenu() {
  menu.value.open = false
  menu.value.sid = ''
}

function onMenuAction(act: string) {
  const { sid, kind, wsPath, wsLabel } = menu.value
  closeMenu()
  if (kind === 'workspace') {
    if (act === 'archiveWs') void archiveWorkspace(wsPath, wsLabel)
    if (act === 'pinWs') void togglePin(wsPath, true)
    if (act === 'unpinWs') void togglePin(wsPath, false)
    return
  }
  if (!sid) return
  if (act === 'rename') startRename(sid)
  if (act === 'delete') removeSession(sid)
  if (act === 'export') exportSession(sid)
  if (act === 'archive') archiveSession(sid)
}

/** 置顶/取消置顶项目：workspaces.json 持久化（桌面与浏览器通道共享），浮顶即时生效 */
async function togglePin(path: string, pinned: boolean) {
  try {
    await wsStore.setPinned(path, pinned)
    useUiStore().success(t(pinned ? 'conversation.pinnedToast' : 'conversation.unpinnedToast'))
  } catch (e) {
    useUiStore().error(e instanceof Error ? e.message : String(e))
  }
}

/** 导出会话为 Markdown（右键菜单）：内容来自服务端历史，Blob 下载 */
async function exportSession(sid: string) {
  try {
    const session = sessionStore.sessions.find((s) => s.id === sid)
    await exportSessionMarkdown(sid, session?.title || DEFAULT_SESSION_TITLE)
    useUiStore().success(t('conversation.exported'))
  } catch (e) {
    useUiStore().error(e instanceof Error ? e.message : String(e))
  }
}

async function removeSession(sid: string) {
  const ok = await useUiStore().confirm({
    title: t('conversation.deleteConfirm'),
    danger: true,
    confirmText: t('common.delete'),
  })
  if (!ok) return
  void sessionStore.removeSession(sid)
}

/** 归档会话：非破坏式，免确认，toast 指路恢复入口 */
async function archiveSession(sid: string) {
  try {
    await sessionStore.archiveSession(sid)
    useUiStore().success(t('conversation.archivedToast'))
  } catch (e) {
    useUiStore().error(e instanceof Error ? e.message : String(e))
  }
}

/** 归档项目：影响整组会话，给一次非危险确认；数据保留，设置 → 归档可恢复 */
async function archiveWorkspace(path: string, label: string) {
  const ok = await useUiStore().confirm({
    title: t('conversation.archiveProjectConfirm', { name: label }),
    confirmText: t('conversation.archive'),
  })
  if (!ok) return
  try {
    await useWorkspaceStore().archiveWorkspace(path)
    await sessionStore.reloadAndPrune()
    useUiStore().success(t('conversation.projectArchivedToast', { name: label }))
  } catch (e) {
    useUiStore().error(e instanceof Error ? e.message : String(e))
  }
}

// ===== 行内重命名（Enter/失焦提交，Esc 取消，最长 50 字符） =====
const renaming = ref('')
const renameValue = ref('')
const renameInput = ref<HTMLInputElement | null>(null)

function startRename(sid: string) {
  const session = sessionStore.sessions.find((s) => s.id === sid)
  if (!session) return
  renaming.value = sid
  renameValue.value = session.title
  void nextTick(() => {
    renameInput.value?.focus()
    renameInput.value?.select()
  })
}

function cancelRename() {
  renaming.value = ''
}

async function commitRename() {
  const sid = renaming.value
  if (!sid) return
  const session = sessionStore.sessions.find((s) => s.id === sid)
  const current = session?.title ?? ''
  const title = renameValue.value.trim()
  renaming.value = ''
  if (!title || title === current) return
  await sessionStore.renameSession(sid, title).catch(() => undefined)
}

function onRenameKeydown(e: KeyboardEvent) {
  e.stopPropagation()
  if (e.key === 'Enter') renameInput.value?.blur()
  if (e.key === 'Escape') cancelRename()
}

function onGlobalClick() {
  closeMenu()
}

function onGlobalKeydown(e: KeyboardEvent) {
  if (e.key === 'Escape') closeMenu()
}

onMounted(() => {
  document.addEventListener('click', onGlobalClick)
  document.addEventListener('keydown', onGlobalKeydown)
})

onBeforeUnmount(() => {
  document.removeEventListener('click', onGlobalClick)
  document.removeEventListener('keydown', onGlobalKeydown)
})
</script>

<template>
  <div class="conv-wrap">
    <ul v-if="groupMode === 'workspace'" class="conversation-list workspace-conversation-list">
      <li v-for="group in workspaceGroups" :key="group.key" class="conv-workspace-group-block">
        <div
          class="conv-group foldable"
          :class="{ folded: group.folded }"
          :title="group.tip"
          @click="toggleFold(group.gkey)"
          @contextmenu="openWsMenu($event, group.gkey, group.label)"
        >
          <svg class="fg-chev" viewBox="0 0 24 24"><path d="m7 10 5 5 5-5"/></svg>
          <span class="cg-name">{{ group.label }}</span>
          <span v-if="group.pinned" class="fg-pin" :title="t('conversation.pinnedTip')"><GIcon name="pin" /></span>
          <span v-if="group.hasUnread" class="fg-dot" :title="t('conversation.unreadInGroup')"></span>
          <span class="fg-count">{{ group.n }}</span>
        </div>
        <Transition name="conversation-collapse">
          <ul v-if="!group.folded" class="conv-group-sessions">
            <li
              v-for="row in group.sessions"
              :key="row.key"
              :data-id="row.id"
              :class="{ active: row.active, streaming: row.streaming, 'row-fresh': freshSet.has(row.id) }"
              @click="sessionStore.switchTo(row.id)"
              @contextmenu="openMenu($event, row.id)"
            >
              <span v-if="row.streaming" class="streaming-dot" :title="t('conversation.streaming')"></span>
              <span v-else-if="row.unread" class="unread-dot" :title="t('conversation.completed')"></span>
              <GIcon
                v-else
                :name="row.schedCron ? 'clock' : 'chat'"
                :title="row.schedCron ? t('conversation.schedSession', { cron: row.schedCron }) : undefined"
              />
              <input
                v-if="renaming === row.id"
                ref="renameInput"
                v-model="renameValue"
                type="text"
                class="session-rename"
                maxlength="50"
                @keydown="onRenameKeydown"
                @click.stop
                @blur="commitRename"
              />
              <span v-else class="session-title">{{ row.title }}</span>
              <span class="session-time">{{ row.time }}</span>
            </li>
          </ul>
        </Transition>
      </li>
    </ul>
    <TransitionGroup
      v-else
      tag="ul"
      class="conversation-list"
      :css="false"
      @before-enter="beforeConversationEnter"
      @enter="enterConversation"
      @before-leave="beforeConversationLeave"
      @leave="leaveConversation"
    >
      <li
        v-for="row in rows"
        :key="row.key"
        :data-id="row.kind === 'session' ? row.id : undefined"
        :class="row.kind === 'group'
          ? ['conv-group']
          : { active: row.active, streaming: row.streaming, 'row-fresh': freshSet.has(row.id) }"
        :title="row.kind === 'group' ? row.tip : undefined"
        @click="row.kind === 'session' && sessionStore.switchTo(row.id)"
        @contextmenu="row.kind === 'group'
          ? undefined
          : openMenu($event, row.id)"
      >
        <template v-if="row.kind === 'group'">
          <span class="cg-name">{{ row.label }}</span>
          <span v-if="row.pinned" class="fg-pin" :title="t('conversation.pinnedTip')"><GIcon name="pin" /></span>
        </template>
        <template v-else>
          <span v-if="row.streaming" class="streaming-dot" :title="t('conversation.streaming')"></span>
          <span v-else-if="row.unread" class="unread-dot" :title="t('conversation.completed')"></span>
          <GIcon
            v-else
            :name="row.schedCron ? 'clock' : 'chat'"
            :title="row.schedCron ? t('conversation.schedSession', { cron: row.schedCron }) : undefined"
          />
          <input
            v-if="renaming === row.id"
            ref="renameInput"
            v-model="renameValue"
            type="text"
            class="session-rename"
            maxlength="50"
            @keydown="onRenameKeydown"
            @click.stop
            @blur="commitRename"
          />
          <span v-else class="session-title">{{ row.title }}</span>
          <span class="session-time">{{ row.time }}</span>
        </template>
      </li>
    </TransitionGroup>
  </div>

  <Teleport to="body">
    <div v-show="menu.open" class="session-menu open" :style="{ left: menu.x + 'px', top: menu.y + 'px' }">
      <template v-if="menu.kind === 'workspace'">
        <button @click.stop="onMenuAction(menu.wsPinned ? 'unpinWs' : 'pinWs')"><GIcon name="pin" />{{ menu.wsPinned ? t('conversation.unpinProject') : t('conversation.pinProject') }}</button>
        <button @click.stop="onMenuAction('archiveWs')"><GIcon name="archive" />{{ t('conversation.archiveProject') }}</button>
      </template>
      <template v-else>
        <button @click.stop="onMenuAction('rename')"><GIcon name="pen" />{{ t('common.rename') }}</button>
        <button @click.stop="onMenuAction('export')"><GIcon name="download" />{{ t('conversation.export') }}</button>
        <button @click.stop="onMenuAction('archive')"><GIcon name="archive" />{{ t('conversation.archive') }}</button>
        <button class="danger" @click.stop="onMenuAction('delete')"><GIcon name="trash" />{{ t('common.delete') }}</button>
      </template>
    </div>
  </Teleport>
</template>
