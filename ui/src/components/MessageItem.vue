<script setup lang="ts">
import { computed, nextTick, ref, toRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useChatStore } from '@/stores/chat'
import { useBrowserStore } from '@/stores/browser'
import { useSchedulesStore } from '@/stores/schedules'
import { useLightbox } from '@/composables/useLightbox'
import { useThrottledRef } from '@/composables/useThrottledRef'
import { extractThought } from '@/utils/steps'
import { docIconMeta, nowTimeStr } from '@/utils/format'
import { fmtDuration, fmtRunTime } from '@/utils/schedule'
import { enhanceCodeBlocks, renderMarkdown } from '@/utils/markdown'
import { splitSkillMessage } from '@/utils/skillSlash'
import { historyImageUrl } from '@/api/attachment'
import { interact } from '@/api/chat'
import { continueSession, retrySession } from '@/composables/useChatStream'
import { useUiStore } from '@/stores/ui'
import { useConfigStore } from '@/stores/config'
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
const hasSteps = computed(() => (props.msg.steps?.length ?? 0) > 0)
const timeStr = nowTimeStr()

// ===== 定时任务标注：执行记录按消息 id 精确匹配（user=虚线气泡+来源行，assistant=尾部摘要行） =====
const schedMark = computed(() => sched.markByMsgId[props.msg.id] ?? null)

// ===== markdown 渲染：SSE chunk 高频更新 → 16ms 节流后重渲 =====
const contentSource = toRef(() => props.msg.content)
const throttledContent = useThrottledRef(contentSource)
const answerHtml = computed(() => renderMarkdown(throttledContent.value))

const mdContainer = ref<HTMLElement | null>(null)
function enhance() {
  if (mdContainer.value) enhanceCodeBlocks(mdContainer.value, (html) => browser.openHtml(html))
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

const segments = computed<Seg[]>(() => {
  const steps = props.msg.steps ?? []
  const out: Seg[] = []
  let chipsSeg: ChipsSeg | null = null
  let pending: ChipItem | null = null
  steps.forEach((step, i) => {
    if (step.stepType === 'THOUGHT' || step.stepType === 'REASONING' || step.stepType === 'APPROVAL') {
      const text = extractThought(step)
      if (text) {
        chipsSeg = null
        out.push({ kind: 'thought', key: `t${i}`, text })
      }
    } else if (step.stepType === 'ACTION') {
      if (!chipsSeg) {
        chipsSeg = { kind: 'chips', key: `c${i}`, chips: [] }
        out.push(chipsSeg)
      }
      const item: ChipItem = { key: `s${i}`, step, result: null }
      chipsSeg.chips.push(item)
      pending = item
    } else if (step.stepType === 'OBSERVATION' || step.stepType === 'ERROR') {
      if (pending && pending.result === null) {
        pending.result = {
          ok: step.stepType === 'OBSERVATION',
          content: step.content || '',
          // 工具耗时：OBSERVATION 与 ACTION 时间差（历史消息与实时流同一口径）
          duration: Math.max(0, step.timestamp - pending.step.timestamp),
        }
      }
      pending = null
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
// live 展开流式、完成自动收起（Qoder 口径）；手动开合在完成后生效
const thoughtOpen = ref(false)
watch(isLive, (live) => {
  thoughtOpen.value = live ? true : false
})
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

// ===== 消息操作条：复制正文 + 失败重试（悬浮显示；错误气泡/末条失败轮常驻重试） =====
const ui = useUiStore()
const configStore = useConfigStore()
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

/** 审批卡应答：POST 后清空挂起状态（后端恢复循环，APPROVAL 步骤随之落位） */
function answerPermAllowFull() {
  const it = stream.value.interaction;
  if (!it) return
  configStore.setPerm('full')
  answerPerm('allow_full')
}

async function answerPerm(action: string) {
  const it = stream.value.interaction
  if (!it) return
  try {
    await interact(props.sid, it.id, action)
  } catch (e) {
    ui.error(e instanceof Error ? e.message : String(e))
  }
  chat.streamOf(props.sid).interaction = null
}

/** 反问卡自由输入 */
const askFree = ref('')
function submitAskFree() {
  const v = askFree.value.trim()
  if (!v) return
  askFree.value = ''
  answerPerm(v)
}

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
  <div v-if="msg.role === 'user'" class="msg user" :class="{ 'sched-user': schedMark?.kind === 'user' }">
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
            v-if="att.type === 'IMAGE'"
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
  <div v-else-if="!hasSteps && msg.content" class="msg codex">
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
      <!-- 过程折叠区：思考段落与工具执行按时间序交错；live=展开流式，完成=自动收起 -->
      <div class="think-block">
        <div class="think-head" :class="{ open: isLive || thoughtOpen }" @click="thoughtOpen = !thoughtOpen">
          <GIcon v-if="isLive" name="spinner" spin class="th-spin" />
          <GIcon v-else name="chevron-right" class="th-chevron" />
          <span class="th-label">{{ isLive ? t('chat.thinking') : t('chat.thoughtProcess') }}</span>
          <span class="th-count">· {{ summaryCount }}</span>
        </div>
        <div v-show="isLive || thoughtOpen" class="think-body">
          <template v-for="seg in segments" :key="seg.key">
            <div
              v-if="seg.kind === 'thought'"
              class="think-text"
              :class="{ current: isLive && seg.key === lastThoughtKey }"
            >{{ seg.text }}</div>
            <div v-else class="think-chips">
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
          </template>
          <!-- 深度思考流式增量（reasoning_delta）：REASONING 步骤落位后由步骤接管 -->
          <div v-if="isLive && stream.reasoningLive" class="think-text current">{{ stream.reasoningLive }}</div>
        </div>
      </div>

      <!-- 反问卡（kind=ask）：问题 + 选项按钮 + 自由输入；点选/提交后 POST 应答恢复循环 -->
      <div v-if="isLive && stream.interaction && stream.interaction.kind === 'ask'" class="perm-card ask-card">
        <div class="pc-head"><GIcon name="help-circle" />{{ t('input.askTitle') }}</div>
        <div class="pc-path">{{ stream.interaction.question }}</div>
        <div class="pc-btns">
          <button v-for="opt in stream.interaction.options" :key="opt" class="pc-btn once" @click="answerPerm(opt)">{{ opt }}</button>
        </div>
        <div class="ask-free">
          <input v-model="askFree" :placeholder="t('input.askFree')" @keydown.enter.prevent="submitAskFree" />
          <button class="pc-btn once" :disabled="!askFree.trim()" @click="submitAskFree">{{ t('input.askSend') }}</button>
        </div>
      </div>

      <!-- 审批卡：交互挂起（文件写入/bash），点选后 POST 应答恢复循环 -->
      <div v-else-if="isLive && stream.interaction" class="perm-card" :class="{ bash: stream.interaction.kind === 'bash' }">
        <div class="pc-head"><i class="fas fa-triangle-exclamation"></i>{{ stream.interaction.kind === 'bash' ? t('input.permTitleBash') : t('input.permTitle') }}</div>
        <div class="pc-path">{{ stream.interaction.kind === 'bash' ? stream.interaction.command : stream.interaction.path }}</div>
        <div class="pc-meta">{{ stream.interaction.tool }} · {{ stream.interaction.op === 'write' ? t('changes.write') : stream.interaction.op === 'execute' ? t('tool.bash') : t('changes.read') }}</div>
        <div class="pc-btns">
          <button class="pc-btn once" @click="answerPerm('allow')">{{ t('input.permAllowOnce') }}</button>
          <button class="pc-btn session" @click="answerPermAllowFull()">{{ t('input.permAllowFull') }}</button>
          <button class="pc-btn deny" @click="answerPerm('deny')">{{ t('input.permDeny') }}</button>
        </div>
      </div>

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

      <!-- 消息尾部变更清单：从 steps 派生 + 回合快照 diff 合并，点预览走整面板层 -->
      <ChangedFiles :steps="msg.steps ?? []" :fs-changes="msg.fsChanges ?? []" />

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