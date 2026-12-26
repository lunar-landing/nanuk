<script setup lang="ts">
// 交互停靠面板（输入框上方 dock）：审批卡（A1 条型）+ 反问卡（S2 序号行）。
// 从消息流内联卡迁入（MessageItem 退役同名卡）；数据源不变 = streamOf(sid).interaction，
// 应答仍 POST /api/chat/interact，后端零改动。样式参照 docs/perm-dock-board-v1.html。
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useChatStore } from '@/stores/chat'
import { useSessionStore } from '@/stores/session'
import { useConfigStore } from '@/stores/config'
import { useUiStore } from '@/stores/ui'
import { interact } from '@/api/chat'
import GIcon from '@/components/icons/GIcon.vue'
import type { InteractionRequest } from '@/types'

const { t } = useI18n()
const sessionStore = useSessionStore()
const chat = useChatStore()
const config = useConfigStore()
const ui = useUiStore()

const sid = computed(() => sessionStore.currentSessionId ?? '')
/** 当前会话挂起的交互（审批/反问；随会话切换自然隐藏，切回即恢复） */
const pending = computed<InteractionRequest | null>(() =>
  sid.value ? chat.streamOf(sid.value).interaction ?? null : null,
)

/** 全文浮窗（对象行单行截断，点「全文」展开） */
const showFull = ref(false)
/** 反问卡自由输入 */
const askFree = ref('')
watch(pending, () => {
  showFull.value = false
  askFree.value = ''
})

const isAsk = computed(() => pending.value?.kind === 'ask')
const isBash = computed(() => pending.value?.kind === 'bash')
const title = computed(() => {
  const cur = pending.value
  if (!cur) return ''
  if (cur.kind === 'bash') return t('input.permTitleBash')
  if (cur.tool === 'delete') return t('input.permTitleDelete')
  return t('input.permTitle')
})
const badge = computed(() => (isBash.value ? t('input.permObjCmd') : t('input.permObjFile')))
const fullPath = computed(() => {
  const cur = pending.value
  if (!cur) return ''
  return isBash.value ? cur.command || cur.path : cur.path
})

/** 应答：POST 后清空挂起状态（后端恢复循环，APPROVAL 步骤随之落位）；
 * resolved=false = 挂起已不在（轮已被停止/超时），弹提示不静默 */
async function answer(action: string) {
  const cur = pending.value
  if (!cur || !sid.value) return
  try {
    const r = await interact(sid.value, cur.id, action)
    if (r && r.resolved === false) ui.error(t('input.interactStale'))
  } catch (e) {
    ui.error(e instanceof Error ? e.message : String(e))
  }
  chat.streamOf(sid.value).interaction = null
}

/** 完全允许：切权限档并放行本步（语义沿用旧卡） */
function allowFull() {
  config.setPerm('full')
  answer('allow_full')
}

function submitAskFree() {
  const v = askFree.value.trim()
  if (!v || !pending.value) return
  answer(v)
  askFree.value = ''
}

/** 键盘直选（序号行暗示成真）：dock 挂起且焦点不在输入控件时，1-9 直选选项 */
function onKey(e: KeyboardEvent) {
  const cur = pending.value
  if (!cur || cur.kind !== 'ask') return
  const el = document.activeElement as HTMLElement | null
  if (el && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.isContentEditable)) return
  const idx = Number(e.key) - 1
  const options = cur.options ?? []
  const opt = Number.isInteger(idx) && idx >= 0 ? options[idx] : undefined
  if (typeof opt === 'string') {
    answer(opt)
  }
}
onMounted(() => window.addEventListener('keydown', onKey))
onBeforeUnmount(() => window.removeEventListener('keydown', onKey))
</script>

<template>
  <Transition name="ix-dock">
    <div v-if="pending" class="ix-dock" :class="{ ask: isAsk }">
      <!-- 反问卡（S2 序号行）：问题 + 竖排序号选项 + 自由输入 -->
      <template v-if="isAsk">
        <div class="ix-dock-head">
          <div class="ix-ask-question">
            <GIcon name="help-circle" class="ix-ask-icon" />
            <span>{{ pending.question }}</span>
          </div>
          <span class="ix-dock-meta">1–9</span>
        </div>
        <div class="ix-list">
          <button v-for="(opt, i) in pending.options" :key="opt" class="ix-opt" @click="answer(opt)">
            <span class="n">{{ i + 1 }}</span>
            <span class="tx">{{ opt }}</span>
            <GIcon name="chevron-right" class="ix-option-arrow" />
          </button>
        </div>
        <div class="ix-free">
          <input v-model="askFree" :placeholder="t('input.askFree')" @keydown.enter.prevent="submitAskFree" />
          <button
            class="ix-btn primary ix-send-icon"
            :disabled="!askFree.trim()"
            :title="t('input.askSend')"
            :aria-label="t('input.askSend')"
            @click="submitAskFree"
          >
            <GIcon name="send" />
          </button>
        </div>
      </template>

      <!-- 审批卡（A1 条型）：类型化标题 + 对象章/单行/全文浮窗 + 三级按钮 -->
      <template v-else>
        <div v-if="showFull" class="ix-pop">
          <div class="ix-pop-h">
            <span>{{ t('input.permPopTitle') }}</span>
            <span class="ix-pop-x" @click="showFull = false"><GIcon name="x" /></span>
          </div>
          <div class="ix-pop-b">{{ fullPath }}</div>
        </div>
        <div class="ix-dock-head">
          <div class="ix-title">
            <span class="ix-title-icon"><GIcon name="triangle-alert" /></span>
            <span>{{ title }}</span>
          </div>
          <span class="ix-dock-meta">{{ badge }}</span>
        </div>
        <div class="ix-obj">
          <span class="ix-path">{{ fullPath }}</span>
          <span class="ix-full" @click="showFull = !showFull">{{ t('input.permFullText') }}</span>
        </div>
        <div class="ix-acts">
          <button class="ix-btn primary" @click="answer('allow')">{{ t('input.permAllowOnce') }}</button>
          <button class="ix-btn ghost" @click="allowFull">{{ t('input.permAllowFull') }}</button>
          <span class="ix-hint">{{ t('input.permDenyHint') }}</span>
          <button class="ix-btn quiet" @click="answer('deny')">{{ t('input.permDeny') }}</button>
        </div>
      </template>
    </div>
  </Transition>
</template>
