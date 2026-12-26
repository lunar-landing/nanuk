<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { useUiStore } from '@/stores/ui'
import { useSessionStore } from '@/stores/session'
import { usePluginsStore } from '@/stores/plugins'
import { getNeedsMe, listSessions } from '@/api/chat'
import { relTime } from '@/utils/format'

/**
 * 需要我整栏视图（全会话 ask_user/审批事件聚合）：
 * 待处理（循环挂起等应答）与已完成（含答复）两态 Tab；
 * 待处理可「去处理」跳转对应会话在输入区应答。
 */
interface NeedItem {
  id: string
  sessionId: string
  kind: string
  tool: string
  detail: string
  answer: string
  status: string
  createdAt: number
}

const ui = useUiStore()
const sessionStore = useSessionStore()
const plugins = usePluginsStore()
const tab = ref<'pending' | 'completed'>('pending')
const items = ref<NeedItem[]>([])
const loading = ref(false)
const sessionTitles = ref<Record<string, string>>({})

async function load() {
  loading.value = true
  try {
    const r = await getNeedsMe()
    items.value = r.items ?? []
    try {
      const list = await listSessions()
      const map: Record<string, string> = {}
      for (const s of list) map[s.id] = s.title || '未命名会话'
      sessionTitles.value = map
    } catch {
      /* 会话标题拉取失败静默（退化显示 id 前缀） */
    }
  } finally {
    loading.value = false
  }
}

onMounted(load)
watch(
  () => ui.needsmeOpen,
  (open) => {
    if (open) load()
  },
)

const pendingItems = computed(() => items.value.filter((x) => x.status === 'pending'))
const doneItems = computed(() => items.value.filter((x) => x.status === 'completed'))
const shownItems = computed(() => (tab.value === 'pending' ? pendingItems.value : doneItems.value))

/** 工单队列风（方案 C）：类型标签 / 正文（审批旧账 detail 为空回落工具名）/ 状态推导 */
function kindLabel(kind: string) {
  return kind === 'ask' ? '反问' : kind === 'bash' ? '命令' : '文件'
}
function content(x: NeedItem) {
  return x.detail || x.tool
}
function statusText(x: NeedItem) {
  if (x.status === 'pending') return '待处理'
  if (x.answer.startsWith('allow')) return '已批准'
  if (x.answer.startsWith('deny')) return '已拒绝'
  return '已答复'
}

function sessionTitle(sid: string) {
  return sessionTitles.value[sid] || sid.slice(0, 8)
}

function goSession(sid: string) {
  sessionStore.switchTo(sid)
  ui.closeNeedsMe()
  // “需要我”也可能显示在插件中心的右侧内容区。切回会话时必须一起关闭
  // 插件中心，否则 hub-pane 会继续覆盖聊天区，而已关闭的 NeedsMeView
  // 在右侧留下整块空白遮罩。
  plugins.closeHub()
}
</script>

<template>
  <section v-if="ui.needsmeOpen" class="needsme-view">
    <header class="nm-head">
      <div class="nm-title-row">
        <h1>需要我</h1>
        <span class="nm-count">{{ pendingItems.length }} 待处理 · {{ doneItems.length }} 已完成</span>
        <span class="spring"></span>
        <button type="button" class="nm-refresh" @click="load">刷新</button>
      </div>
      <div class="nm-tabs">
        <button type="button" :class="{ active: tab === 'pending' }" @click="tab = 'pending'">
          待处理 ({{ pendingItems.length }})
        </button>
        <button type="button" :class="{ active: tab === 'completed' }" @click="tab = 'completed'">
          已完成 ({{ doneItems.length }})
        </button>
      </div>
    </header>

    <div class="nm-list">
      <div v-if="loading" class="nm-empty">加载中…</div>
      <div v-else-if="tab === 'pending' && !pendingItems.length" class="nm-empty">
        暂无待处理的反问与审批
      </div>
      <div v-else-if="tab === 'completed' && !doneItems.length" class="nm-empty">暂无已完成记录</div>
      <template v-else>
        <div v-for="(x, i) in shownItems" :key="x.id" class="nm-row">
          <div class="nm-rail">
            <span class="nm-dot" :class="[x.kind, { done: x.status !== 'pending' }]"></span>
            <span v-if="i < shownItems.length - 1" class="nm-line"></span>
          </div>
          <div class="nm-card">
            <div class="nm-top">
              <span class="nm-tag" :class="x.kind">{{ kindLabel(x.kind) }}</span>
              <span class="nm-id">#{{ x.id.slice(0, 8) }}</span>
              <span class="spring"></span>
              <span class="nm-time">{{ relTime(new Date(x.createdAt).toISOString()) }}</span>
            </div>
            <div class="nm-detail">{{ content(x) }}</div>
            <div v-if="x.status === 'completed' && x.answer" class="nm-answer">答复：{{ x.answer }}</div>
            <div class="nm-meta">
              <span class="nm-session" :title="x.sessionId">{{ sessionTitle(x.sessionId) }}</span>
              <span class="nm-sep">·</span>
              <span class="nm-st">{{ statusText(x) }}</span>
              <button
                type="button"
                class="nm-go"
                :class="{ ghost: x.status !== 'pending' }"
                @click="goSession(x.sessionId)"
              >
                {{ x.status === 'pending' ? '去处理' : '查看轮次' }}
              </button>
            </div>
          </div>
        </div>
      </template>
    </div>
  </section>
</template>

<style scoped>
.needsme-view {
  position: absolute;
  inset: 0;
  z-index: 5;
  background: var(--bg-content, var(--bg-app, #12151c));
  display: flex;
  flex-direction: column;
  overflow: hidden;
}
.nm-head {
  padding: 26px 30px 0;
}
.nm-title-row {
  display: flex;
  align-items: flex-end;
  gap: 10px;
}
.nm-title-row h1 {
  margin: 0;
  font-size: 24px;
  font-weight: 650;
  letter-spacing: -0.02em;
  line-height: 1.2;
  color: var(--text-primary);
}
.nm-count {
  font-size: 12.5px;
  color: var(--text-muted);
}
.spring {
  flex: 1;
}
.nm-refresh {
  background: none;
  border: 1px solid var(--border-color);
  border-radius: 8px;
  color: var(--text-secondary);
  font-family: inherit;
  font-size: 12px;
  padding: 5px 12px;
  cursor: pointer;
}
.nm-refresh:hover {
  color: var(--text-primary);
  border-color: var(--text-secondary);
}
.nm-tabs {
  display: flex;
  gap: 6px;
  margin: 16px 0 0;
  border-bottom: 1px solid var(--border-color);
}
.nm-tabs button {
  background: none;
  border: none;
  border-bottom: 2px solid transparent;
  color: var(--text-muted);
  font-family: inherit;
  font-size: 13px;
  padding: 8px 14px;
  cursor: pointer;
}
.nm-tabs button.active {
  color: var(--text-primary);
  border-bottom-color: var(--text-primary);
  font-weight: 600;
}
.nm-list {
  flex: 1;
  overflow-y: auto;
  padding: 16px 24px 24px;
  display: flex;
  flex-direction: column;
}
.nm-empty {
  font-size: 12.5px;
  color: var(--text-muted);
  text-align: center;
  padding: 40px 0;
}
/* ===== 工单队列风（方案 C）：左时间线轨道（状态点 + 连线）+ 紧凑卡面 + 底部元信息行 ===== */
.nm-row {
  display: flex;
}
.nm-rail {
  width: 34px;
  flex-shrink: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
}
.nm-dot {
  width: 10px;
  height: 10px;
  border-radius: 50%;
  margin-top: 20px;
  flex-shrink: 0;
  border: 2px solid var(--text-primary);
  background: rgba(230, 237, 243, 0.25);
  box-shadow: 0 0 0 3px rgba(230, 237, 243, 0.08);
}
.nm-dot.ask {
  border-color: #7aa2ff;
  background: rgba(122, 162, 255, 0.25);
  box-shadow: 0 0 0 3px rgba(122, 162, 255, 0.08);
}
.nm-dot.bash {
  border-color: #fbbf24;
  background: rgba(251, 191, 36, 0.25);
  box-shadow: 0 0 0 3px rgba(251, 191, 36, 0.08);
}
.nm-dot.file {
  border-color: #7ddfb0;
  background: rgba(125, 223, 176, 0.25);
  box-shadow: 0 0 0 3px rgba(125, 223, 176, 0.08);
}
.nm-dot.done {
  border-color: var(--text-muted);
  background: rgba(79, 86, 107, 0.3);
  box-shadow: none;
}
.nm-line {
  width: 1px;
  flex: 1;
  margin-top: 6px;
  background: linear-gradient(180deg, var(--border-line-2), transparent);
}
.nm-card {
  flex: 1;
  min-width: 0;
  margin-bottom: 12px;
  background: rgba(255, 255, 255, 0.02);
  border: 1px solid var(--border-color);
  border-radius: 12px;
  padding: 11px 15px;
}
.nm-top {
  display: flex;
  align-items: center;
  gap: 9px;
  margin-bottom: 6px;
}
.nm-tag {
  font-size: 10.5px;
  font-weight: 650;
  letter-spacing: 0.06em;
  border: 1px solid var(--border-line-2);
  border-radius: 6px;
  padding: 1px 8px;
  color: var(--text-secondary);
}
.nm-tag.ask {
  color: #7aa2ff;
  border-color: rgba(122, 162, 255, 0.35);
}
.nm-tag.bash {
  color: #fbbf24;
  border-color: rgba(251, 191, 36, 0.35);
}
.nm-tag.file {
  color: #7ddfb0;
  border-color: rgba(125, 223, 176, 0.35);
}
.nm-id,
.nm-time {
  font-family: 'JetBrains Mono', 'Fira Code', monospace;
  font-size: 10.5px;
  color: var(--text-muted);
}
.nm-detail {
  font-size: 13px;
  color: var(--text-primary);
  white-space: pre-wrap;
  word-break: break-word;
}
.nm-answer {
  margin-top: 6px;
  font-size: 11.5px;
  color: var(--text-muted);
}
.nm-meta {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-top: 9px;
  font-size: 11px;
  color: var(--text-muted);
}
.nm-session {
  font-size: 11px;
  color: var(--text-secondary);
}
.nm-sep {
  opacity: 0.5;
}
.nm-go {
  margin-left: auto;
  background: var(--accent);
  border: none;
  border-radius: 7px;
  color: var(--accent-ink);
  font-family: inherit;
  font-size: 11px;
  font-weight: 600;
  padding: 3px 12px;
  cursor: pointer;
}
.nm-go:hover {
  opacity: 0.85;
}
.nm-go.ghost {
  background: transparent;
  border: 1px solid var(--border-color);
  color: var(--text-secondary);
  font-weight: 550;
}
</style>
