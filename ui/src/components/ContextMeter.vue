<script setup lang="ts">
import { computed } from 'vue'
import type { ContextInfo } from '@/types'

/** 输入框里的轻量上下文指示，只保留占用条，不展开详情面板。 */
const props = defineProps<{ info: ContextInfo | null; busy?: boolean }>()

const DEFAULT_WINDOW = 128000
const windowTokens = computed(() => props.info?.contextWindow ?? DEFAULT_WINDOW)
const pct = computed(() => props.info
  ? Math.min(100, Math.round((props.info.usedTokens / windowTokens.value) * 100))
  : 0)
const triggerPct = computed(() => props.info?.triggerPct ?? 80)
</script>

<template>
  <div
    v-if="info && info.turnCount > 0"
    class="ctx-gauge"
    :class="{ busy, hot: pct >= triggerPct }"
    role="progressbar"
    :aria-valuenow="pct"
    aria-valuemin="0"
    aria-valuemax="100"
    :aria-label="`上下文占用 ${pct}%`"
  >
    <span class="cg-track">
      <i :style="{ width: pct + '%' }"></i>
      <span class="cg-tick" :style="{ left: triggerPct + '%' }"></span>
    </span>
  </div>
</template>
