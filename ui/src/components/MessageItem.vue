<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, toRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useChatStore } from '@/stores/chat'
import { useBrowserStore } from '@/stores/browser'
import { useSchedulesStore } from '@/stores/schedules'
import { useLightbox } from '@/composables/useLightbox'
import { useThrottledRef } from '@/composables/useThrottledRef'
import { extractThought } from '@/utils/steps'
import { parseWebSearch, WEB_SEARCH_SOURCES } from '@/utils/chip'
import { docIconMeta, nowTimeStr } from '@/utils/format'
import { fmtDuration, fmtRunTime } from '@/utils/schedule'
import { enhanceCodeBlocks, enhanceExternalLinks, renderMarkdown } from '@/utils/markdown'
import { splitSkillMessage } from '@/utils/skillSlash'
import { historyImageUrl } from '@/api/attachment'
import { continueSession, retrySession } from '@/composables/useChatStream'
import { useUiStore } from '@/stores/ui'
import ToolChip from '@/components/ToolChip.vue'
import ChipDetail from '@/components/ChipDetail.vue'
import ChangedFiles from '@/components/ChangedFiles.vue'
import type { AgentStep, ChatMessage, HistoryAttachment } from '@/types'

const props = defineProps<{ sid: string; msg: ChatMessage }>()

const chat = useChatStore()
/** 代码块预览 = 内联页：走面板浏览器签（快看不占聊天区） */
const browser = useBrowserStore()
const sched = useSchedulesStore()
const { t } = useI18n()
const { open: openLightbox } = useLightbox()

const stream = computed(() => chat.streamOf(props.sid))
/** 本条消息是否为当前活跃流的消息 */
const isLive = computed(() => chat.isProcessing(props.sid) && stream.value.msgId === props.msg.id)
/** 用户消息的技能指定改写头（命中则渲染为标签 + 正文） */
const userSkill = computed(() => (props.msg.role === 'user' ? splitSkillMessage(props.msg.content) : null))
/** 流式期间优先使用 store 中的实时步骤，消息对象在收尾时才是最终快照 */
const activeSteps = computed<AgentStep[]>(() => {
  if (isLive.value && stream.value.steps.length) return stream.value.steps
  return props.msg.steps ?? []
})
const hasSteps = computed(() => isLive.value || activeSteps.value.length > 0)
const timeStr = nowTimeStr()

// ===== 定时任务标注：执行记录按消息 id 精确匹配（user=虚线气泡+来源行，assistant=尾部摘要行） =====
const schedMark = computed(() => sched.markByMsgId[props.msg.id] ?? null)

// ===== markdown 渲染：SSE chunk 高频更新 → 16ms 节流后重渲 =====
const contentSource = toRef(() => props.msg.content)
const throttledContent = useThrottledRef(contentSource)
const answerHtml = computed(() => renderMarkdown(throttledContent.value))

const mdContainer = ref<HTMLElement | null>(null)
function enhance() {
  if (!mdContainer.value) return
  enhanceCodeBlocks(mdContainer.value, (html) => browser.openHtml(html))
  enhanceExternalLinks(mdContainer.value, (url) => browser.openUrl(url))
}
// 内容 + 容器 ref 一起 watch：历史消息挂载即有全文、无步骤↔有步骤分支切换时 ref 重绑，
// 仅 watch 内容会漏掉这两种首帧，pre code 不被包进 .code-wrap（渲染成无头部的裸代码块）。
// 流式期间跳过增强：裸 pre 骨架与 code-wrap 对齐（见 index.css 兕底样式），防每帧重建抖动，
// 流结束后（isLive→false）补一次高亮包装
watch([answerHtml, mdContainer], () => {
  void nextTick(() => {
    if (!isLive.value) enhance()
  })
})
watch(isLive, (live) => {
  if (!live) void nextTick(enhance)
})

// ===== 活动流分段：思考段与工具 chip 组按时间顺序交替（数据驱动等价旧 applyStepToActivity） =====
interface ThoughtSeg {
  kind: 'thought'
  key: string
  text: string
}
interface ChipItem {
  key: string
  step: AgentStep
  result: { ok: boolean; content: string; duration?: number } | null
}
interface ChipsSeg {
  kind: 'chips'
  key: string
  chips: ChipItem[]
}
type Seg = ThoughtSeg | ChipsSeg

const MODIFY_TOOLS = new Set(['write', 'edit', 'delete'])
const CHECK_TOOLS = new Set(['read', 'grep', 'glob', 'skill-loader', 'skill-reference-reader', 'skill-selector'])
const SEARCH_TOOLS = new Set(Object.keys(WEB_SEARCH_SOURCES))
const FETCH_TOOLS = new Set(['web_fetch'])

const segments = computed<Seg[]>(() => {
  const steps = activeSteps.value
  const out: Seg[] = []
  let chipsSeg: ChipsSeg | null = null
  // 一批工具调用会先连续收到多个 ACTION，再按顺序收到 OBSERVATION。
  // 用队列兼容旧数据，用 toolCallId 优先精确配对，避免只保存一个 pending 导致结果错配。
  const pending: ChipItem[] = []
  const pendingByToolCallId = new Map<string, ChipItem>()
  const takePending = (step: AgentStep): ChipItem | null => {
    const callId = step.toolCallId?.trim()
    if (callId) {
      const item = pendingByToolCallId.get(callId) ?? null
      if (!item) return null
      pendingByToolCallId.delete(callId)
      const index = pending.indexOf(item)
      if (index >= 0) pending.splice(index, 1)
      return item
    }
    return pending.shift() ?? null
  }
  steps.forEach((step, i) => {
    if (step.stepType === 'REASONING') return
    if (step.stepType === 'THOUGHT' || step.stepType === 'APPROVAL') {
      const text = extractThought(step).trim()
      if (text) {
        // 同一轮里模型可能重复发送完全相同的用户可见说明，只保留第一次。
        const previous = out[out.length - 1]
        if (previous?.kind === 'thought' && previous.text === text) return
        chipsSeg = null
        out.push({ kind: 'thought', key: 't' + i, text })
      }
    } else if (step.stepType === 'ACTION') {
      if (!chipsSeg) {
        chipsSeg = { kind: 'chips', key: 'c' + i, chips: [] }
        out.push(chipsSeg)
      }
      const item: ChipItem = { key: 's' + i, step, result: null }
      chipsSeg.chips.push(item)
      pending.push(item)
      const callId = step.toolCallId?.trim()
      if (callId) pendingByToolCallId.set(callId, item)
    } else if (step.stepType === 'OBSERVATION' || step.stepType === 'ERROR') {
      const item = takePending(step)
      if (item && item.result === null) {
        item.result = {
          ok: step.stepType === 'OBSERVATION',
          content: step.content || '',
          // 工具耗时：OBSERVATION 与 ACTION 时间差（历史消息与实时流同一口径）
          duration: Math.max(0, step.timestamp - item.step.timestamp),
        }
      }
    }
  })
  return out
})

const thoughtSegs = computed(() => segments.value.filter((s): s is ThoughtSeg => s.kind === 'thought'))
const lastThoughtKey = computed(() => thoughtSegs.value[thoughtSegs.value.length - 1]?.key ?? '')
const hasThought = computed(() => thoughtSegs.value.length > 0)
const chipCount = computed(() =>
  segments.value.reduce((n, s) => (s.kind === 'chips' ? n + s.chips.length : n), 0),
)

type FactFamily = 'check' | 'search' | 'modify' | 'fetch' | 'execute'
function factFamily(seg: ChipsSeg): FactFamily {
  const names = seg.chips.map((chip) => chip.step.toolName ?? '')
  if (names.length && names.every((name) => MODIFY_TOOLS.has(name))) return 'modify'
  if (names.length && names.every((name) => SEARCH_TOOLS.has(name))) return 'search'
  if (names.length && names.every((name) => FETCH_TOOLS.has(name))) return 'fetch'
  if (names.length && names.every((name) => CHECK_TOOLS.has(name))) return 'check'
  return 'execute'
}
function factRunning(seg: ChipsSeg): boolean {
  return isLive.value && seg.chips.some((chip) => chip.result === null)
}
function factCount(seg: ChipsSeg, family: FactFamily): number {
  if (family === 'search') {
    const resultCount = seg.chips.reduce((sum, chip) => {
      if (!chip.result) return sum
      return sum + (parseWebSearch(chip.result.content)?.items.length ?? 0)
    }, 0)
    return resultCount || seg.chips.length
  }
  return seg.chips.length
}
function factLabel(seg: ChipsSeg): string {
  const family = factFamily(seg)
  if (factRunning(seg)) {
    if (family === 'search') return t('chat.factSearching')
    if (family === 'fetch') return t('chat.factFetching')
    if (family === 'check') return t('chat.factChecking')
    if (family === 'modify') return t('chat.factModifying')
    return t('chat.factExecuting')
  }
  const count = factCount(seg, family)
  if (family === 'search') return t('chat.factSearched', { count })
  if (family === 'fetch') return t('chat.factFetched', { count })
  if (family === 'check') return t('chat.factChecked', { count })
  if (family === 'modify') return t('chat.factModified', { count })
  return t('chat.factExecuted', { count })
}
// 流式执行期间展开，回答完成后自动收起，用户仍可手动再次展开
const thoughtOpen = ref(false)
watch(
  isLive,
  (live) => {
    thoughtOpen.value = live
  },
  { immediate: true },
)
// 思考步骤级封顶（.think-text max-height）后步骤内滚：流式期间当前步骤新文本贴底可见；
// 两阶段都要跟：reasoningLive 增量（REASONING 步骤落位前）+ 末段文本增长（步骤接管后）
const thinkBody = ref<HTMLElement | null>(null)
watch(
  () => [
    stream.value.reasoningLive.length,
    thoughtSegs.value.length,
    thoughtSegs.value[thoughtSegs.value.length - 1]?.text.length ?? 0,
  ],
  () => {
    if (!isLive.value) return
    void nextTick(() => {
      const el = thinkBody.value?.querySelector('.think-text.current')
      if (el) el.scrollTop = el.scrollHeight
    })
  },
)
// ===== 长思考步骤折叠：完成态默认 5 行（.clamped），块下「展开/收起」钮切换整段（展开后仍封顶内滚）；
// 流式当前步不折叠（封顶贴底跟随）。是否「长」以真实渲染溢出判定（scrollHeight > clientHeight），
// 不用字符启发式：折叠态默认 display:none 测不准，开合/步骤变化/容器变宽（RO）时重测 =====
const expandedThoughts = ref(new Set<string>())
const longThoughts = ref(new Set<string>())
function thoughtClass(seg: ThoughtSeg) {
  const live = isLive.value && seg.key === lastThoughtKey.value
  const expanded = expandedThoughts.value.has(seg.key)
  return {
    current: live,
    clamped: !live && !expanded,
    'step-open': !live && expanded,
  }
}
function toggleThought(seg: ThoughtSeg) {
  const next = new Set(expandedThoughts.value)
  if (next.has(seg.key)) next.delete(seg.key)
  else next.add(seg.key)
  expandedThoughts.value = next
}
/** 逐步骤实测 5 行截断是否发生：溢出者才给「展开」钮；展开态不参与测量（保键防收起钮消失） */
function measureClamps() {
  const root = thinkBody.value
  if (!root || root.offsetParent === null) return // 折叠中 display:none 测不准，开合时经 watch/RO 重测
  const next = new Set(expandedThoughts.value)
  root.querySelectorAll<HTMLElement>('.think-text.clamped').forEach((el) => {
    if (el.scrollHeight - el.clientHeight > 2 && el.dataset.key) next.add(el.dataset.key)
  })
  longThoughts.value = next
}
watch([segments, thoughtOpen, isLive, expandedThoughts], () => {
  void nextTick(measureClamps)
})
let clampRO: ResizeObserver | null = null
onMounted(() => {
  void nextTick(measureClamps)
  if (thinkBody.value && typeof ResizeObserver !== 'undefined') {
    clampRO = new ResizeObserver(measureClamps)
    clampRO.observe(thinkBody.value)
  }
})
onBeforeUnmount(() => clampRO?.disconnect())

/** 摘要条角标 = 思考段数 + 工具次数 */
const summaryCount = computed(() => thoughtSegs.value.length + chipCount.value)

// ===== 终态摘要条（旧 finalizeActivity/collapseActivity）——已并入思考折叠头（Qoder 式布局），此块退役 =====

/** 附件图片 src：实时消息用 dataUrl/blob 预览，历史消息走会话回显接口 */
function imageSrc(att: HistoryAttachment): string {
  return att.dataUrl || historyImageUrl(props.sid, att.name)
}

// ===== 详情展开：每 chip 独立 toggle（多开支持）；默认全部收起，点击注脚行展开/收起 =====
const openChips = ref(new Set<string>())
function toggleChip(key: string) {
  const next = new Set(openChips.value)
  if (next.has(key)) next.delete(key)
  else next.add(key)
  openChips.value = next
}
const openFacts = ref(new Set<string>())
function toggleFact(key: string) {
  const next = new Set(openFacts.value)
  if (next.has(key)) next.delete(key)
  else next.add(key)
  openFacts.value = next
}

// ===== 消息操作条：复制正文 + 失败重试（悬浮显示；错误气泡/末条失败轮常驻重试） =====
const ui = useUiStore()
const copied = ref(false)
let copiedTimer: ReturnType<typeof setTimeout> | null = null

/** 复制消息正文：clipboard API 优先，被拒（无激活/失焦）回落 execCommand，双双失败才报错 */
async function copyContent() {
  const text = props.msg.content
  if (!text) return
  const legacyCopy = (): boolean => {
    try {
      const ta = document.createElement('textarea')
      ta.value = text
      ta.style.position = 'fixed'
      ta.style.opacity = '0'
      document.body.appendChild(ta)
      ta.select()
      const ok = document.execCommand('copy')
      ta.remove()
      return ok
    } catch {
      return false
    }
  }
  try {
    if (navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(text)
    } else if (!legacyCopy()) {
      ui.error(t('chat.copyFailed'))
      return
    }
  } catch {
    // 权限/激活拒绝 → execCommand 兜底（桌面 WebView2 失焦等场景 clipboard API 会拒）
    if (!legacyCopy()) {
      ui.error(t('chat.copyFailed'))
      return
    }
  }
  copied.value = true
  if (copiedTimer) clearTimeout(copiedTimer)
  copiedTimer = setTimeout(() => (copied.value = false), 1600)
}

/** 重试入口：错误气泡常驻；末条助手消息在会话处于 error 终态时显示（失败轮部分产出也重跑） */
const isErrorMsg = computed(() => props.msg.error === true)
const isLastMsg = computed(() => {
  const list = chat.messagesOf(props.sid)
  return list.length > 0 && list[list.length - 1]!.id === props.msg.id
})
const showRetry = computed(
  () => props.msg.role === 'assistant' && !isLive.value && (isErrorMsg.value || (isLastMsg.value && stream.value.status === 'error')),
)

/** 停止标记：steps 含 STOPPED 步骤（服务端停止收尾落盘/实时帧双通道同构） */
const isStopped = computed(() => (props.msg.steps ?? []).some((s) => s.stepType === 'STOPPED'))

/** 继续按钮：末条停止消息（停止轮专属动作，普通消息不显示） */
const showContinue = computed(() => props.msg.role === 'assistant' && !isLive.value && isStopped.value && isLastMsg.value)

/** 摘要行仅提供当前执行状态，展开后的思考正文与步骤内容保持原样 */
const summaryLabel = computed(() => {
  if (isLive.value) return summaryCount.value > 0 ? t('chat.executingStep', { step: summaryCount.value }) : t('chat.thinking')
  if (showRetry.value) return t('chat.executionInterrupted')
  if (isStopped.value) return t('chat.stopped')
  return t('chat.executionDone')
})
const summaryElapsed = computed(() => {
  const timestamps = activeSteps.value.map((step) => step.timestamp).filter((ts) => Number.isFinite(ts))
  if (timestamps.length < 2) return ''
  const elapsed = Math.max(0, Math.max(...timestamps) - Math.min(...timestamps))
  return elapsed > 0 ? fmtDuration(elapsed) : ''
})
const summaryMeta = computed(() => {
  if (!summaryCount.value) return ''
  const count = t('chat.stepCount', { count: summaryCount.value })
  return summaryElapsed.value ? `${count} · ${summaryElapsed.value}` : count
})

/** 审批/反问应答逻辑已迁 InteractionDock（输入框上方停靠面板） */

// ===== 编辑重发：仅末条用户消息（后端按用户消息序号截断，本地/后端用户序列 1:1 对齐） =====
const isLastUser = computed(() => {
  let last: ChatMessage | undefined
  for (const m of chat.messagesOf(props.sid)) {
    if (m.role === 'user') last = m
  }
  return last?.id === props.msg.id
})
const showEdit = computed(() => props.msg.role === 'user' && !chat.isProcessing(props.sid) && isLastUser.value)

/** 编辑重发：只回填原文进输入框并记录待截断目标（发送时才真正截断历史，误点不毁史） */
function editResend() {
  if (chat.isProcessing(props.sid)) return
  let userIndex = 0
  for (const m of chat.messagesOf(props.sid)) {
    if (m.id === props.msg.id) break
    if (m.role === 'user') userIndex++
  }
  ui.beginEdit(props.sid, props.msg.id, userIndex)
  ui.prefill(props.sid, props.msg.content)
}
</script>

<template>
  <!-- 用户消息：技能指定渲染为标签 + 正文，普通消息纯文本 + 附件卡片组（气泡与时间戳之间）；
       定时轮次：来源行注明任务与触发时间，气泡转虚线弱化 -->
  <div v-if="msg.role === 'user'" class="msg user" :class="{ 'sched-user': schedMark?.kind === 'user' }" :data-msg-id="msg.id">
    <div>
      <div v-if="schedMark?.kind === 'user'" class="sched-origin">
        <GIcon name="clock" />
        <span>{{ t('sched.origin', { title: schedMark.def.title, time: fmtRunTime(schedMark.run.runAt) }) }}</span>
      </div>
      <div class="bubble">
        <template v-if="userSkill">
          {{ userSkill.prefix }}
          <span v-for="n in userSkill.names" :key="n" class="skill-chip"><GIcon name="bolt" />{{ n }}</span>
          {{ userSkill.rest }}
        </template>
        <template v-else>{{ msg.content }}</template>
      </div>
      <div v-if="msg.attachments?.length" class="msg-attach">
        <template v-for="att in msg.attachments" :key="att.name">
          <img
            v-if="att.type?.toLowerCase() === 'image'"
            class="history-image"
            :src="imageSrc(att)"
            :alt="'🖼 ' + att.name"
            loading="lazy"
            @click="openLightbox(imageSrc(att))"
          />
          <div v-else class="attach-card doc">
            <div class="doc-body"><i class="fas" :class="[docIconMeta(att.name).icon, docIconMeta(att.name).cls]"></i></div>
            <div class="doc-foot">
              <div class="n" :title="att.name">{{ att.name }}</div>
              <div class="s">{{ docIconMeta(att.name).ext }}</div>
            </div>
          </div>
        </template>
      </div>
      <div class="msg-foot user-foot" :class="{ 'has-retry': showEdit }">
        <div class="msg-actions">
          <button v-if="showEdit" class="ma-btn" type="button" @click="editResend">
            <GIcon name="pen" />
            <span>{{ t('chat.edit') }}</span>
          </button>
        </div>
        <div class="time">{{ timeStr }}</div>
      </div>
    </div>
  </div>

  <!-- 助手消息（无步骤）：普通气泡；流式占位在首帧内容到达前不渲染，等待期由 typing 点独占，避免空壳显示在加载点上方 -->
  <div v-else-if="!hasSteps && msg.content" class="msg codex" :data-msg-id="msg.id">
    <div>
      <div ref="mdContainer" class="bubble" v-html="answerHtml"></div>
      <div v-if="isStopped" class="msg-stopped"><GIcon name="stop" /><span>{{ t('chat.stopped') }}</span></div>
      <div class="msg-foot" :class="{ 'has-retry': showRetry }">
        <div class="time">{{ timeStr }}</div>
        <div class="msg-actions">
          <button class="ma-btn" type="button" @click="copyContent">
            <GIcon :name="copied ? 'check' : 'copy'" />
            <span>{{ copied ? t('chat.copied') : t('chat.copy') }}</span>
          </button>
          <button v-if="showRetry" class="ma-btn" type="button" @click="retrySession(props.sid)">
            <GIcon name="retry" />
            <span>{{ t('common.retry') }}</span>
          </button>
          <button v-if="showContinue" class="ma-btn" type="button" @click="continueSession(props.sid)">
            <GIcon name="send" />
            <span>{{ t('chat.continue') }}</span>
          </button>
        </div>
      </div>
      <div v-if="schedMark?.kind === 'assistant'" class="sched-summary" :class="schedMark.run.status">
        <i class="fas" :class="schedMark.run.status === 'error' ? 'fa-circle-xmark' : 'fa-circle-check'"></i>
        <span>{{ schedMark.run.status === 'error' ? t('sched.runFail') : t('sched.runOk') }}</span>
        <span class="ss-sep">·</span>
        <span>{{ fmtDuration(schedMark.run.durationMs) }}</span>
        <template v-if="schedMark.run.summary">
          <span class="ss-sep">·</span>
          <span class="ss-text" :title="schedMark.run.summary">{{ schedMark.run.summary }}</span>
        </template>
      </div>
    </div>
  </div>

  <!-- 助手消息（有步骤）：Qoder 式 = 过程折叠区（思考与执行按时序交错，收起一行头）+ 回答 -->
  <div v-else-if="hasSteps" class="msg codex" :data-msg-id="msg.id">
    <div class="act-col">
      <!-- 过程折叠区：摘要默认展开，思考段落与工具执行按时间序交错 -->
      <div class="think-block">
        <div class="think-head" :class="{ open: thoughtOpen, running: isLive, failed: showRetry }" @click="thoughtOpen = !thoughtOpen">
          <span class="th-status" aria-hidden="true"></span>
          <span class="th-label">{{ summaryLabel }}</span>
          <span class="th-meta">{{ summaryMeta }}</span>
          <GIcon name="chevron-right" class="th-chevron" />
        </div>
        <Transition name="think-collapse">
        <div v-if="thoughtOpen" ref="thinkBody" class="think-body">
          <template v-for="seg in segments" :key="seg.key">
            <template v-if="seg.kind === 'thought'">
              <div class="fact-thought">
                <div class="think-text" :class="thoughtClass(seg)" :data-key="seg.key">{{ seg.text }}</div>
              </div>
              <button v-if="longThoughts.has(seg.key)" class="tt-toggle" type="button" @click="toggleThought(seg)">
                <GIcon name="chevron-down" class="tt-tri" :class="{ open: expandedThoughts.has(seg.key) }" />
                <span>{{ expandedThoughts.has(seg.key) ? t('chat.collapse') : t('chat.expand') }}</span>
              </button>
            </template>
            <div v-else class="fact-result-row">
              <button
                class="fact-result"
                :class="{ running: factRunning(seg), active: openFacts.has(seg.key) }"
                type="button"
                @click.stop="toggleFact(seg.key)"
              >
                <span>{{ factLabel(seg) }}</span>
                <!-- 运行中也保留展开入口，是否查看详情由用户决定 -->
                <GIcon name="chevron-right" class="fact-result-chevron" />
              </button>
              <Transition name="fact-detail">
              <div v-if="openFacts.has(seg.key)" class="fact-detail-list">
                <template v-for="chip in seg.chips" :key="chip.key">
                  <ToolChip
                    :step="chip.step"
                    :result="chip.result"
                    :live="isLive"
                    :active="openChips.has(chip.key)"
                    :duration="chip.result?.duration"
                    @toggle="toggleChip(chip.key)"
                  />
                  <div v-show="openChips.has(chip.key)" class="tc-detail">
                    <ChipDetail :step="chip.step" :result="chip.result" />
                  </div>
                </template>
              </div>
              </Transition>
            </div>
          </template>
        </div>
        </Transition>
      </div>

      <!-- 审批/反问卡已迁输入框上方停靠面板（InteractionDock，2026-12-13 拍板 A1+S2） -->

      <template v-if="msg.content">
        <div ref="mdContainer" class="bubble" v-html="answerHtml"></div>
        <div class="msg-foot" :class="{ 'has-retry': showRetry }">
          <div class="time">{{ timeStr }}</div>
          <div class="msg-actions">
            <button class="ma-btn" type="button" @click="copyContent">
              <GIcon :name="copied ? 'check' : 'copy'" />
              <span>{{ copied ? t('chat.copied') : t('chat.copy') }}</span>
            </button>
            <button v-if="showRetry" class="ma-btn" type="button" @click="retrySession(props.sid)">
              <GIcon name="retry" />
              <span>{{ t('common.retry') }}</span>
            </button>
            <button v-if="showContinue" class="ma-btn" type="button" @click="continueSession(props.sid)">
              <GIcon name="send" />
              <span>{{ t('chat.continue') }}</span>
            </button>
          </div>
        </div>
      </template>

      <!-- 停止标记：steps 含 STOPPED 步骤时渲染（实时停止帧与历史重载同构） -->
      <div v-if="isStopped" class="msg-stopped"><GIcon name="stop" /><span>{{ t('chat.stopped') }}</span></div>

      <ChangedFiles
        v-if="!isLive"
        :message-id="msg.undoMessageId ?? msg.id"
        :steps="msg.steps ?? []"
        :fs-changes="msg.fsChanges ?? []"
      />

      <!-- 定时轮次执行摘要：成败 + 耗时 + 结论首行（数据来自 schedules store 执行记录） -->
      <div v-if="schedMark?.kind === 'assistant'" class="sched-summary" :class="schedMark.run.status">
        <i class="fas" :class="schedMark.run.status === 'error' ? 'fa-circle-xmark' : 'fa-circle-check'"></i>
        <span>{{ schedMark.run.status === 'error' ? t('sched.runFail') : t('sched.runOk') }}</span>
        <span class="ss-sep">·</span>
        <span>{{ fmtDuration(schedMark.run.durationMs) }}</span>
        <template v-if="schedMark.run.summary">
          <span class="ss-sep">·</span>
          <span class="ss-text" :title="schedMark.run.summary">{{ schedMark.run.summary }}</span>
        </template>
      </div>
    </div>
  </div>
</template>
