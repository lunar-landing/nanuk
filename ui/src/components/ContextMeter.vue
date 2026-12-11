<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { fmtTokens } from '@/utils/format'
import type { ContextInfo } from '@/types'

/**
 * 上下文占用条（输入框工具行内，与模型选择并列，只读；原型 ctx 横条形态）：
 * 百分比 + 占用条（74px，绿色随占用增长）+ 已用/窗口 token 数；条上 70% 刻度 =
 * 压缩触发线（context.rs 高水位 0.7 同口径）。hover 浮层显示轮数、全会话 token
 * 总消耗与历史压缩节省。未配置 contextWindow 时按 128k 默认窗口估算。
 * busy：上下文压缩进行中，占用条呼吸脉冲提示占用正在被压缩回落；≥80% 整体转警示色。
 */
const props = defineProps<{ info: ContextInfo | null; busy?: boolean }>()

const { t } = useI18n()

/** 未配置窗口时的估算基准（业界常见上下文窗口），tooltip 中注明为估算 */
const DEFAULT_WINDOW = 128000

const windowTokens = computed(() => props.info?.contextWindow ?? DEFAULT_WINDOW)
const pct = computed(() =>
  props.info ? Math.min(100, Math.round((props.info.usedTokens / windowTokens.value) * 100)) : 0,
)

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
  <div v-if="info && info.turnCount > 0" class="ctx-gauge" :class="{ busy, hot: pct >= 80 }">
    <span class="cg-pct">{{ pct }}%</span>
    <span class="cg-track"><i :style="{ width: pct + '%' }"></i><span class="cg-tick"></span></span>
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
      <!-- 条上 70% 刻度的语义说明（与终端版 tooltip 同补一行） -->
      <div class="cg-tip-row cg-comp">{{ t('input.ctxTrigger') }}</div>
    </div>
  </div>
</template>
