<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { compactSession, getSummaries } from '@/api/chat'
import { fmtTokens, relTime } from '@/utils/format'
import type { ContextInfo, SummaryInfo } from '@/types'

/**
 * 上下文占用条（输入框工具行内，与模型选择并列；原型 ctx 横条形态）：
 * 百分比 + 占用条（绿色随占用增长）+ 已用/窗口 token 数；条上刻度 =
 * 压缩触发线（后端下发生效值，缺省 80）。hover 弹层：轮数/总消耗/构成占比/
 * 压缩统计 + 手动压缩 + 压缩详情按钮（详情 = 大弹窗：完整统计 + 摘要列表）。
 * 未配置 contextWindow 时按 128k 默认窗口估算。
 * busy：上下文压缩进行中，占用条呼吸脉冲提示占用正在被压缩回落；超触发线整体转警示色。
 */
const props = defineProps<{ info: ContextInfo | null; busy?: boolean; sessionId?: string | null }>()
const emit = defineEmits<{ refresh: [] }>()

const { t } = useI18n()

/** 未配置窗口时的估算基准（业界常见上下文窗口），tooltip 中注明为估算 */
const DEFAULT_WINDOW = 128000

const windowTokens = computed(() => props.info?.contextWindow ?? DEFAULT_WINDOW)
const pct = computed(() =>
  props.info ? Math.min(100, Math.round((props.info.usedTokens / windowTokens.value) * 100)) : 0,
)
/** 触发线（预算百分比，后端生效值）：刻度位置 + 琥珀阈值共用 */
const triggerPct = computed(() => props.info?.triggerPct ?? 80)

/** 手动压缩 + 压缩详情弹窗状态（ContextMeter 自包含，父组件只管刷新占用数据） */
const compacting = ref(false)
const compactMsg = ref('')
const detailOpen = ref(false)
const summaries = ref<SummaryInfo[]>([])
const summariesLoading = ref(false)

/** 手动压缩：无视触发线立即执行；成功后刷新占用数据与详情列表 */
async function doCompact() {
  if (!props.sessionId || compacting.value) return
  compacting.value = true
  compactMsg.value = ''
  try {
    const r = await compactSession(props.sessionId)
    compactMsg.value = r.compressed
      ? t('input.ctxCompactDone', { from: fmtTokens(r.from ?? 0), to: fmtTokens(r.to ?? 0) })
      : t('input.ctxCompactNothing')
    emit('refresh')
    if (detailOpen.value) await loadSummaries()
  } catch (e) {
    compactMsg.value = e instanceof Error ? e.message : String(e)
  } finally {
    compacting.value = false
  }
}

/** 打开压缩详情弹窗并拉取摘要列表 */
async function openDetail() {
  detailOpen.value = true
  await loadSummaries()
}

async function loadSummaries() {
  if (!props.sessionId) return
  summariesLoading.value = true
  try {
    const r = await getSummaries(props.sessionId)
    summaries.value = r.summaries ?? []
  } catch {
    /* 静默：列表取数失败不提示 */
  } finally {
    summariesLoading.value = false
  }
}

/** 历史压缩节省率：摘要 token 合计 / 被压缩原始 token 合计（从未压缩时 0，行不渲染） */
const compPct = computed(() => {
  const from = props.info?.compressedFrom ?? 0
  const to = props.info?.compressedTo ?? 0
  return from > 0 ? Math.round((1 - to / from) * 100) : 0
})
const hasCompressed = computed(() => (props.info?.compressedBatches ?? 0) > 0 && compPct.value > 0)

/** 构成占比行（V1 行式，拍板 ctx-detail-board-all）：tokens 降序，名称 + 绿横条 + token·百分比 */
const breakdown = computed(() => [...(props.info?.breakdown ?? [])].sort((a, b) => b.tokens - a.tokens))
</script>

<template>
  <div v-if="info && info.turnCount > 0" class="ctx-gauge" :class="{ busy, hot: pct >= triggerPct }">
    <span class="cg-pct">{{ pct }}%</span>
    <span class="cg-track"><i :style="{ width: pct + '%' }"></i><span class="cg-tick" :style="{ left: triggerPct + '%' }"></span></span>
    <span class="cg-tok">{{ fmtTokens(info.usedTokens) }} / {{ fmtTokens(windowTokens) }}</span>
    <div class="cg-tip">
      <div class="cg-tip-row cg-tip-strong">{{ t('input.ctxTurns', { n: info.turnCount }) }}</div>
      <div class="cg-tip-row">{{ t('input.ctxTotal', { n: fmtTokens(info.sessionTotalTokens) }) }}</div>
      <!-- 构成占比：每类一行（名称 + 微型横条 + token·百分比），0% 类不渲染 -->
      <div v-if="breakdown.length" class="cg-bd">
        <div v-for="row in breakdown" :key="row.key" class="cg-bd-row">
          <span class="cg-bd-name">{{ t('input.bd_' + row.key) }}</span>
          <span class="cg-bd-bar"><i :style="{ width: row.pct + '%' }"></i></span>
          <span class="cg-bd-num">{{ fmtTokens(row.tokens) }} · {{ row.pct }}%</span>
        </div>
      </div>
      <div v-if="hasCompressed" class="cg-tip-row cg-comp">
        {{ t('input.ctxCompressed', { n: info.compressedBatches, from: fmtTokens(info.compressedFrom), to: fmtTokens(info.compressedTo), pct: compPct }) }}
      </div>
      <!-- 条上刻度的语义说明（与终端版 tooltip 同补一行）；位置 = 后端生效触发线 -->
      <div class="cg-tip-row cg-comp">{{ t('input.ctxTrigger', { n: triggerPct }) }}</div>
      <!-- 手动压缩 + 压缩详情：压缩自包含在本组件内（调 API），成功后 emit('refresh') 让父级刷新占用数据 -->
      <div class="cg-tip-row cg-compact-row">
        <div class="cg-compact-btns">
          <button class="cg-compact-btn" :disabled="compacting" @click.stop="doCompact">
            <i v-if="compacting" class="fas fa-circle-notch fa-spin"></i>
            {{ compacting ? t('input.ctxCompactRunning') : t('input.ctxCompactNow') }}
          </button>
          <button class="cg-compact-btn cg-compact-ghost" @click.stop="openDetail">
            {{ t('input.ctxDetail') }}
          </button>
        </div>
        <span v-if="compactMsg" class="cg-compact-msg">{{ compactMsg }}</span>
      </div>
    </div>
  </div>
  <!-- 压缩详情大弹窗：完整统计 + 手动压缩 + 历史摘要列表（Teleport 到 body 防裁剪） -->
  <Teleport to="body">
    <div v-if="detailOpen" class="ctx-dlg-mask" @click.self="detailOpen = false">
      <div class="ctx-dlg">
        <div class="ctx-dlg-head">
          <span class="ctx-dlg-title">{{ t('input.ctxDetail') }}</span>
          <button class="ctx-dlg-x" @click="detailOpen = false">✕</button>
        </div>
        <div v-if="info" class="ctx-dlg-stats">
          {{ pct }}% · {{ fmtTokens(info.usedTokens) }} / {{ fmtTokens(windowTokens) }} ·
          {{ t('input.ctxTurns', { n: info.turnCount }) }} ·
          {{ t('input.ctxTrigger', { n: triggerPct }) }}
        </div>
        <div class="ctx-dlg-sec">{{ t('input.ctxSummaries') }}</div>
        <div class="ctx-dlg-list">
          <div v-if="summariesLoading" class="ctx-dlg-empty">{{ t('input.ctxCompactRunning') }}</div>
          <div v-else-if="!summaries.length" class="ctx-dlg-empty">{{ t('input.ctxSummariesEmpty') }}</div>
          <div v-for="(s, i) in summaries" :key="s.createdAt" class="ctx-sum">
            <div class="ctx-sum-head">
              <span>#{{ summaries.length - i }} · {{ relTime(new Date(s.createdAt).toISOString()) }}</span>
              <span>{{ t('input.ctxCoverage', { n: s.coverage, from: fmtTokens(s.originalTokens), to: fmtTokens(s.summaryTokens) }) }}</span>
            </div>
            <div class="ctx-sum-body">{{ s.summary }}</div>
          </div>
        </div>
      </div>
    </div>
  </Teleport>
</template>
