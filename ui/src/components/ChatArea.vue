<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { emptyStreamState, useChatStore } from '@/stores/chat'
import type { StreamState } from '@/stores/chat'
import { useSessionStore } from '@/stores/session'
import { useWorkspaceStore } from '@/stores/workspace'
import { useSettingsStore } from '@/stores/settings'
import { usePluginsStore } from '@/stores/plugins'
import { uiModules } from '@/modules'
import { useThrottledRef } from '@/composables/useThrottledRef'
import MessageItem from '@/components/MessageItem.vue'
import WelcomeHero from '@/components/WelcomeHero.vue'
import InputArea from '@/components/InputArea.vue'

const EMPTY_STREAM: StreamState = emptyStreamState()

const { t } = useI18n()
const chat = useChatStore()
const sessionStore = useSessionStore()
const ws = useWorkspaceStore()
// 整栏覆盖视图（设置/内置模块/外部界面型插件）打开时，聊天区悬浮舱（工作区展开按钮）随之隐藏——
// 工作区操作不属于这些页面（plugin-spec 坑位互斥口径）
const settingsStore = useSettingsStore()
const pluginsStore = usePluginsStore()
const fullBleedOpen = computed(
  () =>
    settingsStore.open ||
    pluginsStore.externalOpenId !== '' ||
    uiModules.some((m) => m.isOpen() && pluginsStore.isEnabled(m.id)),
)
const floatDockVisible = computed(() => ws.panelCollapsed && !fullBleedOpen.value)

const sid = computed(() => sessionStore.currentSessionId)
const messages = computed(() => (sid.value ? chat.messagesOf(sid.value) : []))
const stream = computed<StreamState>(() => (sid.value ? chat.streamOf(sid.value) : EMPTY_STREAM))

/** typing indicator 窗口 = 发送后到首个 step/answer 前（对齐旧版时序） */
const typingVisible = computed(() => stream.value.status === 'connecting')
/** 空会话（或未选会话）显示欢迎 Hero，输入框随 Teleport 移入 */
const welcome = computed(() => messages.value.length === 0)

// ===== 滚动跟随：消息数/流内容变化时跟随到底，用户上滚（距底 >80px）即暂停 =====
const messagesEl = ref<HTMLElement | null>(null)
const stick = ref(true)
const messageOverflow = ref(false)
const locatorHover = ref(false)
const hoveredMessageId = ref<string | null>(null)
const activeMessageId = ref<string | null>(null)
const locatorLockId = ref<string | null>(null)
let locatorSettleTimer: ReturnType<typeof setTimeout> | null = null
let messagesResizeObserver: ResizeObserver | null = null

type MessageStop = {
  id: string
  messageIndex: number
  position: number
  question: string
  answer: string
  label: string
}

function brief(text: string, max: number): string {
  const compact = text.replace(/\s+/g, ' ').trim()
  return compact.length > max ? compact.slice(0, max) + '…' : compact
}

const messageStops = computed<MessageStop[]>(() => {
  const source = messages.value
  const turns: MessageStop[] = []
  for (let i = 0; i < source.length; i += 1) {
    const question = source[i]
    if (!question || question.role !== 'user') continue
    const answerParts: string[] = []
    for (let j = i + 1; j < source.length && source[j]?.role !== 'user'; j += 1) {
      const reply = source[j]
      if (reply?.role === 'assistant' && reply.content.trim()) answerParts.push(reply.content)
    }
    const questionText = brief(question.content, 34) || '（空问题）'
    const answerText = brief(answerParts.join(' '), 42) || '等待回答…'
    turns.push({
      id: question.id,
      messageIndex: i,
      position: turns.length,
      question: questionText,
      answer: answerText,
      label: questionText,
    })
  }
  return turns
})

const activeMessageIndex = computed(() => {
  if (!messageStops.value.length) return -1
  const active = messageStops.value.findIndex((stop) => stop.id === activeMessageId.value)
  return active >= 0 ? active : 0
})

const locatorStop = computed(() => {
  if (hoveredMessageId.value) return messageStops.value.find((s) => s.id === hoveredMessageId.value) ?? null
  return messageStops.value[activeMessageIndex.value] ?? null
})

const locatorHeight = computed(() => Math.max(10, (messageStops.value.length - 1) * 10))

const locatorVisible = computed(() => messageOverflow.value && messageStops.value.length > 1)

function locatorTickStyle(index: number): Record<string, string> {
  const hoverIndex = hoveredMessageId.value
    ? messageStops.value.findIndex((stop) => stop.id === hoveredMessageId.value)
    : -1
  const distance = hoverIndex >= 0 ? Math.abs(index - hoverIndex) : Number.POSITIVE_INFINITY
  const falloff = Number.isFinite(distance) ? Math.max(0, 1 - distance / 4) : 0
  const strength = falloff * falloff
  return {
    top: (index / Math.max(1, messageStops.value.length - 1) * 100) + '%',
    '--tick-width': (6 + Math.round(strength * 22)) + 'px',
    '--tick-opacity': String(0.68 + strength * 0.32),
  }
}

const locatorTipStyle = computed<Record<string, string>>(() => {
  const stop = locatorStop.value
  if (!stop) return { top: '0%', left: '0px' }
  const hoverIndex = hoveredMessageId.value
    ? messageStops.value.findIndex((item) => item.id === hoveredMessageId.value)
    : -1
  const distance = hoverIndex >= 0 ? Math.abs(stop.position - hoverIndex) : Number.POSITIVE_INFINITY
  const falloff = Number.isFinite(distance) ? Math.max(0, 1 - distance / 4) : 0
  const width = 6 + Math.round(falloff * falloff * 22)
  return {
    top: (stop.position / Math.max(1, messageStops.value.length - 1) * 100) + '%',
    left: (4 + width + 8) + 'px',
  }
})

function updateMessageMeasure() {
  const el = messagesEl.value
  if (!el) return
  const max = Math.max(0, el.scrollHeight - el.clientHeight)
  messageOverflow.value = max > 8
  if (locatorLockId.value) return
  const viewportTop = el.scrollTop + 24
  let currentId: string | null = messageStops.value[0]?.id ?? null
  for (const stop of messageStops.value) {
    const node = Array.from(el.querySelectorAll<HTMLElement>('[data-msg-id]')).find((item) => item.dataset.msgId === stop.id)
    if (!node) continue
    const top = node.getBoundingClientRect().top - el.getBoundingClientRect().top + el.scrollTop
    if (top <= viewportTop) currentId = stop.id
    else break
  }
  activeMessageId.value = currentId
}

function scheduleLocatorUnlock() {
  if (!locatorLockId.value) return
  if (locatorSettleTimer) clearTimeout(locatorSettleTimer)
  locatorSettleTimer = setTimeout(() => {
    locatorLockId.value = null
    locatorSettleTimer = null
    updateMessageMeasure()
  }, 180)
}

function onScroll() {
  const el = messagesEl.value
  if (!el) return
  stick.value = el.scrollHeight - el.scrollTop - el.clientHeight < 80
  updateMessageMeasure()
  scheduleLocatorUnlock()
}

function scrollToBottom() {
  const el = messagesEl.value
  if (el) el.scrollTop = el.scrollHeight
}

// 流式内容签名（16ms 节流）：消息数 + 步骤数 + 末条内容长度
const contentSig = useThrottledRef(
  computed(() => {
    const last = messages.value[messages.value.length - 1]
    return `${messages.value.length}|${stream.value.steps.length}|${last?.content.length ?? 0}`
  }),
)

watch([() => messages.value.length, contentSig], () => {
  void nextTick(() => {
    if (stick.value) scrollToBottom()
    updateMessageMeasure()
  })
})

// 切会话：懒加载历史 + 重置跟随并滚底（活跃流消息常驻 store，无需 restoreLiveMessage）
watch(
  sid,
  (s) => {
    stick.value = true
    locatorLockId.value = null
    activeMessageId.value = null
    if (s) void chat.ensureHistory(s)
    void nextTick(() => {
      scrollToBottom()
      updateMessageMeasure()
    })
  },
  { immediate: true },
)

function scrollToMessage(stop: MessageStop) {
  const el = messagesEl.value
  if (!el) return
  const target = Array.from(el.querySelectorAll<HTMLElement>('[data-msg-id]')).find((node) => node.dataset.msgId === stop.id)
  if (!target) return
  locatorLockId.value = stop.id
  activeMessageId.value = stop.id
  target.scrollIntoView({ behavior: 'smooth', block: 'start' })
  scheduleLocatorUnlock()
}

onMounted(() => {
  void nextTick(() => {
    updateMessageMeasure()
    if (messagesEl.value && typeof ResizeObserver !== 'undefined') {
      messagesResizeObserver = new ResizeObserver(updateMessageMeasure)
      messagesResizeObserver.observe(messagesEl.value)
    }
  })
})

onBeforeUnmount(() => {
  messagesResizeObserver?.disconnect()
  messagesResizeObserver = null
  if (locatorSettleTimer) clearTimeout(locatorSettleTimer)
})

// ===== 欢迎态输入框移入 Hero（对齐旧 showWelcome 的 DOM 移动：Teleport 动态挂载点） =====
const heroAnchor = ref<HTMLElement | null>(null)
watch(
  welcome,
  async () => {
    await nextTick()
    heroAnchor.value =
      welcome.value && messagesEl.value
        ? (messagesEl.value.querySelector('.hero-input-anchor') as HTMLElement | null)
        : null
  },
  { immediate: true },
)
</script>

<template>
  <section class="chat-area">
    <!-- 聊天区右上角悬浮操作舱：工作区面板开关（仅面板收起且无整栏覆盖视图时展示，收起入口由面板自身头部承担） -->
    <div v-if="floatDockVisible" class="chat-float-actions">
      <button class="chat-float-btn" :title="t('chat.workspacePanel')" @click="ws.togglePanel()">
        <i class="fas fa-layer-group"></i>
      </button>
    </div>

    <div
      v-if="locatorVisible"
      class="chat-message-locator"
      :class="{ hovering: locatorHover }"
      :style="{ height: locatorHeight + 'px' }"
      @mouseenter="locatorHover = true"
      @mouseleave="locatorHover = false; hoveredMessageId = null"
    >
      <div class="chat-locator-track" aria-label="当前会话快速定位">
        <button
          v-for="(stop, i) in messageStops"
          :key="stop.id"
          type="button"
          class="chat-locator-stop"
          :class="{ active: i === activeMessageIndex, hovered: stop.id === hoveredMessageId }"
          :style="locatorTickStyle(i)"
          :aria-label="'定位到 ' + stop.label"
          @mouseenter="hoveredMessageId = stop.id"
          @click="scrollToMessage(stop)"
        ></button>
      </div>
      <div
        v-if="locatorStop"
        class="chat-locator-tip"
        :style="locatorTipStyle"
      >
        <div class="chat-locator-line">
          <span class="chat-locator-key question">问</span>
          <span>{{ locatorStop.question }}</span>
        </div>
        <div class="chat-locator-line answer">
          <span class="chat-locator-key">答</span>
          <span>{{ locatorStop.answer }}</span>
        </div>
      </div>
    </div>

    <!-- ===== MESSAGES ===== -->
    <div ref="messagesEl" class="messages" :class="{ 'new-session': welcome }" @scroll="onScroll">
      <WelcomeHero v-if="welcome" />
      <MessageItem v-for="m in messages" :key="m.id" :sid="sid ?? ''" :msg="m" />
      <div v-show="typingVisible" class="typing-indicator">
        <div class="typing-dots"><span></span><span></span><span></span></div>
      </div>
    </div>

    <!-- 输入区：欢迎态 Teleport 进 Hero，常态就地渲染于聊天区底部 -->
    <Teleport :to="heroAnchor ?? 'body'" :disabled="!heroAnchor">
      <div class="input-area">
        <InputArea />
      </div>
    </Teleport>
  </section>
</template>

<style scoped>
.chat-message-locator {
  position: absolute;
  z-index: 6;
  left: 11px;
  top: 50%;
  width: 24px;
  pointer-events: auto;
  transform: translateY(-50%);
}

.chat-locator-track {
  position: absolute;
  inset: 0 4px;
}

.chat-locator-stop {
  position: absolute;
  left: 4px;
  width: 14px;
  height: 12px;
  padding: 0;
  border: 0;
  border-radius: 3px;
  background: transparent;
  cursor: pointer;
  transform: translateY(-50%);
}

.chat-locator-stop::after {
  content: '';
  position: absolute;
  left: 4px;
  top: 5px;
  width: var(--tick-width, 6px);
  height: 2px;
  border-radius: 2px;
  opacity: var(--tick-opacity, .68);
  background: var(--text-muted);
  transition: width .18s ease, opacity .18s ease, background .18s ease;
}

.chat-locator-stop:hover::after,
.chat-locator-stop.hovered::after {
  width: var(--tick-width, 14px);
  opacity: 1;
  background: var(--text-primary);
}

.chat-locator-stop.active::after {
  width: var(--tick-width, 6px);
  background: var(--text-primary);
}

.chat-locator-tip {
  position: absolute;
  width: 220px;
  max-width: min(260px, calc(100vw - 70px));
  padding: 8px 10px;
  border: 1px solid color-mix(in srgb, var(--border-color) 80%, transparent);
  border-radius: 10px;
  background: var(--bg-card);
  box-shadow: 0 8px 22px rgba(0, 0, 0, .18);
  color: var(--text-primary);
  font-size: 11px;
  line-height: 1.35;
  overflow: hidden;
  transform: translateY(-50%);
  pointer-events: none;
}

.chat-locator-line {
  display: flex;
  align-items: flex-start;
  gap: 6px;
  min-width: 0;
  line-height: 1.4;
}

.chat-locator-line + .chat-locator-line {
  margin-top: 4px;
  color: var(--text-secondary);
}

.chat-locator-line > span:last-child {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.chat-locator-key {
  flex: none;
  min-width: 14px;
  color: var(--text-muted);
  font-size: 10px;
}

.chat-locator-key.question {
  color: var(--accent);
}

.chat-message-locator:not(.hovering) .chat-locator-tip {
  opacity: 0;
}

@media (max-width: 820px) {
  .chat-message-locator { left: 7px; }
  .chat-locator-tip { display: none; }
}
</style>
