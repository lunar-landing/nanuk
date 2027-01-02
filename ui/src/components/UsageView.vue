<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { http } from '@/api/http'
import { getUsageEntries, type UsageEntry } from '@/api/usage'
import { listSessions, getArchivedOverview } from '@/api/chat'

/** 用量监控（设置 → 用量）：KPI / 节省横幅 / 每日趋势 SVG 图 / 会话明细九列表。数据仅存本机。 */
const { t, locale } = useI18n()

const entries = ref<UsageEntry[]>([])
const titles = ref<Record<string, string>>({})
const prices = ref<Map<string, number>>(new Map())
const loading = ref(true)
const loadError = ref('')
const range = ref<'today' | 'week' | 'month' | 'year'>('today')
const modelFilter = ref<string>('all')
const sessionSort = ref<'latest' | 'tokens'>('latest')
const ddOpen = ref(false)
let usageRefreshTimer: number | undefined

const RANGES = [
  { key: 'today', label: 'usage.rangeToday' },
  { key: 'week', label: 'usage.rangeWeek' },
  { key: 'month', label: 'usage.rangeMonth' },
  { key: 'year', label: 'usage.rangeYear' },
] as const

const DAY = 86_400_000
/** 各档均为自然历窗口：今日=当天 0 点起；本周=近 7 个自然日；本月=近 30 个自然日；本年=元旦起 */
function rangeStart(): number {
  const now = new Date()
  const midnight = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime()
  if (range.value === 'today') return midnight
  if (range.value === 'week') return midnight - 6 * DAY
  if (range.value === 'month') return midnight - 29 * DAY
  return new Date(now.getFullYear(), 0, 1).getTime()
}

const filtered = computed(() =>
  entries.value.filter(e => (modelFilter.value === 'all' || e.model === modelFilter.value) && e.ts >= rangeStart()),
)

const kpiSessions = computed(() => new Set(filtered.value.map(e => e.session)).size)
const kpiCalls = computed(() => filtered.value.reduce((s, x) => s + x.turns, 0))
const kpiTokens = computed(() => filtered.value.reduce((s, x) => s + x.promptTokens + x.completionTokens, 0))
const kpiCached = computed(() => filtered.value.reduce((s, x) => s + x.cachedTokens, 0))
const kpiWords = computed(() => Math.round(kpiTokens.value / 2))

/** 单价（¥/M）：按模型串与模型项名双键映射，GET /api/config 的 pricePerMtok */
function priceFor(model: string): number | undefined {
  return prices.value.get(model)
}
const kpiCost = computed(() =>
  filtered.value.reduce((s, x) => {
    const p = priceFor(x.model)
    return p ? s + ((x.promptTokens + x.completionTokens) / 1e6) * p : s
  }, 0),
)
const hasPrice = computed(() => filtered.value.some(x => priceFor(x.model)))

/** 节省口径：缓存命中全免 + 截断帽化每次约省 4.3 万 + 压缩每次约省 3 万 */
const savedCount = computed(() => filtered.value.reduce((s, x) => s + x.trunc + x.compact, 0))
const savedTokens = computed(() =>
  filtered.value.reduce((s, x) => s + x.cachedTokens + x.trunc * 43_000 + x.compact * 30_000, 0),
)
const savedCost = computed(() =>
  filtered.value.reduce((s, x) => {
    const p = priceFor(x.model)
    const sv = x.cachedTokens + x.trunc * 43_000 + x.compact * 30_000
    return p ? s + (sv / 1e6) * p : s
  }, 0),
)

const ddOptions = computed(() => {
  const ms = Array.from(new Set(entries.value.map(e => e.model)))
  return [{ key: 'all', label: t('usage.allModels') }, ...ms.map(m => ({ key: m, label: m }))]
})

const chartTitle = computed(() =>
  range.value === 'today' ? t('usage.trendHourly') : range.value === 'year' ? t('usage.trendMonthly') : t('usage.trendDaily'),
)

/** 趋势分桶：今日=按小时，本周=近 7 天，本月=近 30 天，本年=按月；空档留位，时间轴封到当前时刻 */
const trend = computed(() => {
  const now = new Date()
  const midnight = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime()
  const tok = (x: UsageEntry) => x.promptTokens + x.completionTokens
  // 汇总到桶起点时间戳
  const sums = new Map<number, { total: number; cached: number }>()
  for (const x of filtered.value) {
    const d = new Date(x.ts)
    const ts = range.value === 'today'
      ? new Date(d.getFullYear(), d.getMonth(), d.getDate(), d.getHours()).getTime()
      : range.value === 'year'
        ? new Date(d.getFullYear(), d.getMonth(), 1).getTime()
        : new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime()
    const total = tok(x)
    const cached = Math.max(0, Math.min(x.cachedTokens, total))
    const sum = sums.get(ts) ?? { total: 0, cached: 0 }
    sum.total += total
    sum.cached += cached
    sums.set(ts, sum)
  }
  // 全量槽位
  const slots: { ts: number; key: string }[] = []
  const dayKey = (ts: number) => {
    const d = new Date(ts)
    return `${d.getMonth() + 1}/${d.getDate()}`
  }
  if (range.value === 'today') {
    const hourUnit = t('usage.hourUnit')
    for (let h = 0; h <= now.getHours(); h++) slots.push({ ts: new Date(now.getFullYear(), now.getMonth(), now.getDate(), h).getTime(), key: `${h}${hourUnit}` })
  } else if (range.value === 'week') {
    for (let i = 6; i >= 0; i--) { const ts = midnight - i * DAY; slots.push({ ts, key: dayKey(ts) }) }
  } else if (range.value === 'month') {
    for (let i = 29; i >= 0; i--) { const ts = midnight - i * DAY; slots.push({ ts, key: dayKey(ts) }) }
  } else {
    for (let m = 0; m <= now.getMonth(); m++) { const ts = new Date(now.getFullYear(), m, 1).getTime(); slots.push({ ts, key: `${m + 1}${t('usage.monthUnit')}` }) }
  }
  return slots.map(s => {
    const sum = sums.get(s.ts)
    return { key: s.key, total: sum?.total ?? 0, cached: sum?.cached ?? 0 }
  })
})

/** SVG 几何：900×240 视窗，L=70 B=40 T=16，柱宽 min(56, step*0.6)；标签/数值按密度抽稀 */
const W = 900, H = 240, L = 70, B = 40, T = 16
const IH = H - T - B
const chartBars = computed(() => {
  const groups = trend.value
  const max = Math.max(...groups.map(g => g.total), 1)
  const iw = W - L - 20
  const step = iw / Math.max(groups.length, 1)
  const bw = Math.min(56, step * 0.6)
  const labelEvery = groups.length <= 12 ? 1 : Math.ceil(groups.length / 12)
  const nonzero = groups.filter(g => g.total > 0).length
  const showVals = nonzero <= 12
  return groups.map((g, i) => {
    const cached = Math.max(0, Math.min(g.cached, g.total))
    const uncached = Math.max(g.total - cached, 0)
    const totalH = (g.total / max) * IH
    const cachedH = (cached / max) * IH
    const uncachedH = (uncached / max) * IH
    const x = L + i * step + (step - bw) / 2
    return {
      x: +x.toFixed(1),
      w: +bw.toFixed(1),
      cachedY: +(T + IH - totalH).toFixed(1),
      cachedH: +cachedH.toFixed(1),
      uncachedY: +(T + IH - uncachedH).toFixed(1),
      uncachedH: +uncachedH.toFixed(1),
      cx: +(x + bw / 2).toFixed(1),
      label: g.key,
      value: g.total >= 1000 ? (g.total / 1000).toFixed(1) + 'k' : String(g.total),
      title: `${g.key}: ${g.total.toLocaleString()} tokens · ${cached.toLocaleString()} cached · ${uncached.toLocaleString()} non-cached`,
      showLabel: i % labelEvery === 0 || i === groups.length - 1,
      showValue: showVals && g.total > 0,
    }
  })
})

const modelColorCache = new Map<string, string>()
const PALETTE = ['#79c0ff', '#4aad80', '#d8b26a', '#e5695e', '#b48eff', '#6ee7d8']
function badgeStyle(model: string): { color: string; background: string } {
  if (!modelColorCache.has(model)) {
    let h = 0
    for (const c of model) h = (h * 31 + c.charCodeAt(0)) >>> 0
    modelColorCache.set(model, PALETTE[h % PALETTE.length] ?? '#79c0ff')
  }
  const c = modelColorCache.get(model)!
  return { color: 'color-mix(in srgb, var(--text-primary) 75%, ' + c + ')', background: c + '1a' }
}

// 会话明细固定取最近数据，不受上方趋势时间范围影响。趋势和 KPI 仍按时间范围计算。
const sessionEntries = computed(() => entries.value.filter(x => modelFilter.value === 'all' || x.model === modelFilter.value))

const sessions = computed(() => {
  const agg = new Map<string, {
    name: string; model: string; day: string; turns: number
    prompt: number; completion: number; cached: number; trunc: number; compact: number; lastTs: number
    modelTok: Map<string, number>
  }>()
  sessionEntries.value.forEach(x => {
    const d = new Date(x.ts)
    const day = `${d.getMonth() + 1}/${d.getDate()}`
    let a = agg.get(x.session)
    if (!a) {
      a = {
        name: titles.value[x.session] ?? x.session.slice(0, 8), model: x.model, day,
        turns: 0, prompt: 0, completion: 0, cached: 0, trunc: 0, compact: 0, lastTs: 0,
        modelTok: new Map<string, number>(),
      }
      agg.set(x.session, a)
    }
    a.turns += x.turns
    a.prompt += x.promptTokens
    a.completion += x.completionTokens
    a.cached += x.cachedTokens
    a.trunc += x.trunc
    a.compact += x.compact
    a.modelTok.set(x.model, (a.modelTok.get(x.model) ?? 0) + x.promptTokens + x.completionTokens)
    if (x.ts > a.lastTs) { a.lastTs = x.ts; a.day = day }
  })
  return [...agg.values()]
    .map(a => {
      // 主模型 = 该会话内累计消耗最大的模型（混合模型会话取主力）
      const dominant = [...a.modelTok.entries()].sort((p, q) => q[1] - p[1])[0]?.[0]
      const { modelTok: _mt, ...row } = a
      return { ...row, model: dominant ?? a.model }
    })
    .sort((p, q) => {
      if (sessionSort.value === 'tokens') {
        return (q.prompt + q.completion) - (p.prompt + p.completion) || q.lastTs - p.lastTs
      }
      return q.lastTs - p.lastTs || q.prompt - p.prompt
    })
    .slice(0, 10)
})

function fmtTok(n: number): string {
  if (n < 10_000) return n.toLocaleString()
  return locale.value.startsWith('zh') ? (n / 10_000).toFixed(1) + '万' : (n / 1000).toFixed(1) + 'k'
}
function hitPct(s: { cached: number; prompt: number }): string {
  return s.cached > 0 ? Math.round((s.cached / s.prompt) * 100) + '%' : '—'
}

async function load() {
  loading.value = true
  loadError.value = ''
  try {
    const res = await getUsageEntries()
    entries.value = res.entries ?? []
  } catch (e) {
    loadError.value = e instanceof Error ? e.message : String(e)
  } finally {
    loading.value = false
  }
  // 会话名映射 + 单价表：失败不打扰主数据（名字回退 id 前缀，单价回退「—」）
  try {
    const [list, arch] = await Promise.all([listSessions(), getArchivedOverview()])
    const m: Record<string, string> = {}
    for (const s of list) m[s.id] = s.title
    for (const s of arch.sessions ?? []) m[s.id] = s.title
    titles.value = m
  } catch { /* 名字映射失败不阻塞 */ }
  try {
    const cfg = await http.get<{ models?: { model?: string; name?: string; pricePerMtok?: number }[] }>('/api/config')
    const pm = new Map<string, number>()
    for (const mm of cfg.models ?? []) {
      const p = Number(mm.pricePerMtok)
      if (p > 0) {
        if (mm.model) pm.set(mm.model, p)
        if (mm.name) pm.set(mm.name, p)
      }
    }
    prices.value = pm
  } catch { /* 单价缺失 → 花费显示 — */ }
}
onMounted(() => {
  load()
  document.addEventListener('click', closeDd)
  usageRefreshTimer = window.setInterval(async () => {
    if (loading.value || document.hidden) return
    try {
      const res = await getUsageEntries()
      entries.value = res.entries ?? []
    } catch {
      // 后台刷新失败不覆盖已有数据，手动刷新仍可重试
    }
  }, 15_000)
})
function closeDd() { ddOpen.value = false }
onUnmounted(() => {
  document.removeEventListener('click', closeDd)
  if (usageRefreshTimer !== undefined) window.clearInterval(usageRefreshTimer)
})
</script>

<template>
  <div class="uv">
    <div v-if="loading" class="uv-empty">{{ t('usage.loading') }}</div>
    <div v-else-if="loadError" class="uv-empty uv-err">
      <div>{{ t('usage.loadError') }}: {{ loadError }}</div>
      <button class="dd-t uv-empty-refresh" type="button" @click.stop="load">↻ {{ t('usage.refresh') }}</button>
    </div>
    <div v-else-if="entries.length === 0" class="uv-empty">
      <div>{{ t('usage.noData') }}</div>
      <button class="dd-t uv-empty-refresh" type="button" @click.stop="load">↻ {{ t('usage.refresh') }}</button>
    </div>
    <template v-else>
      <div class="uv-filters">
        <div class="fgroup">
          <span class="fl">{{ t('usage.time') }}</span>
          <div class="seg">
            <button v-for="rg in RANGES" :key="rg.key" :class="{ on: range === rg.key }" @click="range = rg.key">{{ t(rg.label) }}</button>
          </div>
        </div>
        <div class="fgroup">
          <span class="fl">{{ t('usage.model') }}</span>
          <div class="dd">
            <button class="dd-t" @click.stop="ddOpen = !ddOpen">
              {{ modelFilter === 'all' ? t('usage.allModels') : modelFilter }} <span class="dd-arr">▾</span>
            </button>
            <div v-if="ddOpen" class="dd-p">
              <button v-for="o in ddOptions" :key="o.key" class="dd-o" :class="{ on: modelFilter === o.key }" @click="modelFilter = o.key; ddOpen = false">{{ o.label }}</button>
              <div class="dd-more">{{ t('usage.ddMore') }}</div>
            </div>
          </div>
        </div>
        <button class="dd-t uv-refresh" type="button" :disabled="loading" @click.stop="load">↻ {{ t('usage.refresh') }}</button>
      </div>

      <div class="uv-kpis">
        <div class="kpi">
          <div class="v plain">{{ kpiSessions }}</div>
          <div class="l">{{ t('usage.sessionsKpi') }}</div>
          <div class="s">{{ t('usage.sessionsSub') }}</div>
        </div>
        <div class="kpi">
          <div class="v blue">{{ kpiCalls }}</div>
          <div class="l">{{ t('usage.turnsKpi') }}</div>
          <div class="s">{{ t('usage.callsSub') }}</div>
        </div>
        <div class="kpi">
          <div class="v plain">{{ fmtTok(kpiTokens) }}</div>
          <div class="l">{{ t('usage.tokensKpi') }}</div>
          <div class="s">≈ {{ kpiWords.toLocaleString() }} {{ t('usage.words') }}</div>
        </div>
        <div class="kpi">
          <div class="v ok">{{ hasPrice ? '¥' + kpiCost.toFixed(2) : '—' }}</div>
          <div class="l">{{ t('usage.costKpi') }}</div>
          <div class="s">{{ hasPrice ? t('usage.costSub') : t('usage.costNoPrice') }}</div>
        </div>
      </div>

      <div v-if="savedCount > 0" class="uv-save">
        <div class="sv-t">
          {{ hasPrice && savedCost > 0 ? t('usage.savedTitleCost', { cost: savedCost.toFixed(2) }) : t('usage.savedTitleTok', { tokens: fmtTok(savedTokens) }) }}
        </div>
        <p>{{ t('usage.savedBody', { cached: fmtTok(kpiCached), n: savedCount }) }}</p>
      </div>

      <div class="uv-panel">
        <h4>
          <span>{{ chartTitle }}</span>
          <span class="chart-meta">
            <span class="chart-legend"><i class="legend-swatch uncached" />{{ t('usage.uncachedLegend') }}</span>
            <span class="chart-legend"><i class="legend-swatch cached" />{{ t('usage.cachedLegend') }}</span>
            <span class="hint">{{ t('usage.chartHint') }}</span>
          </span>
        </h4>
        <svg viewBox="0 0 900 240" class="uv-svg" xmlns="http://www.w3.org/2000/svg">
          <line class="axis" :x1="L" :y1="T + IH" :x2="W - 10" :y2="T + IH" />
          <line class="grid" :x1="L" :y1="T + IH / 3" :x2="W - 10" :y2="T + IH / 3" />
          <line class="grid" :x1="L" :y1="T + (IH * 2) / 3" :x2="W - 10" :y2="T + (IH * 2) / 3" />
          <g v-for="b in chartBars" :key="b.label + b.x">
            <rect class="bar uncached" :x="b.x" :y="b.uncachedY" :width="b.w" :height="b.uncachedH">
              <title>{{ b.title }}</title>
            </rect>
            <rect class="bar cached" :x="b.x" :y="b.cachedY" :width="b.w" :height="b.cachedH">
              <title>{{ b.title }}</title>
            </rect>
            <text v-if="b.showLabel" class="lab" :x="b.cx" :y="T + IH + 16" text-anchor="middle" font-size="10.5">{{ b.label }}</text>
            <text v-if="b.showValue" class="lab val" :x="b.cx" :y="b.cachedY - 6" text-anchor="middle" font-size="10">{{ b.value }}</text>
          </g>
        </svg>
      </div>

      <div class="uv-panel uv-sess">
        <h4>
          <span>{{ t('usage.sessionDetail') }}</span>
          <span class="session-meta">
            <span class="session-sort">
              <button type="button" :class="{ on: sessionSort === 'latest' }" @click="sessionSort = 'latest'">{{ t('usage.sessionSortLatest') }}</button>
              <button type="button" :class="{ on: sessionSort === 'tokens' }" @click="sessionSort = 'tokens'">{{ t('usage.sessionSortTokens') }}</button>
            </span>
            <span class="hint">{{ t('usage.tableHint') }}</span>
          </span>
        </h4>
        <table class="uv-table">
          <thead>
            <tr>
              <th>{{ t('usage.sessionCol') }}</th><th>{{ t('usage.modelCol') }}</th><th>{{ t('usage.colDate') }}</th>
              <th>{{ t('usage.colTurns') }}</th><th>prompt</th><th>cached</th>
              <th>{{ t('usage.colHit') }}</th><th>{{ t('usage.colTrunc') }}</th><th>{{ t('usage.colCompact') }}</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="s in sessions" :key="s.name + s.day">
              <td class="uv-sname" :title="s.name">{{ s.name }}</td>
              <td><span class="badge" :style="badgeStyle(s.model)">{{ s.model }}</span></td>
              <td>{{ s.day }}</td>
              <td>{{ s.turns }}</td>
              <td>{{ s.prompt.toLocaleString() }}</td>
              <td>{{ s.cached ? s.cached.toLocaleString() : '—' }}</td>
              <td :class="s.cached > 0 ? 'hit-hi' : 'hit-no'">{{ hitPct(s) }}</td>
              <td>{{ s.trunc }}</td>
              <td>{{ s.compact }}</td>
            </tr>
            <tr v-if="sessions.length === 0"><td colspan="9" class="hit-no">{{ t('usage.emptyFiltered') }}</td></tr>
          </tbody>
        </table>
      </div>
    </template>
  </div>
</template>

<style scoped>
.uv{
  --uv-panel:var(--bg-card); --uv-panel2:var(--bg-input); --uv-hair:var(--border-color);
  --uv-tx:var(--text-primary); --uv-tx2:var(--text-secondary); --uv-tx3:var(--text-muted);
  --uv-ok:var(--success); --uv-bad:var(--error); --uv-uncached:#79c0ff;
  --uv-segbg:var(--bg-app); --uv-axis:var(--border-line-2); --uv-grid:var(--border-color);
  --uv-rowline:var(--border-color); --uv-hover:var(--bg-hover);
  --uv-ddb:var(--border-line-2); --uv-shadow:var(--shadow);
  --uv-mono:var(--mono, 'JetBrains Mono'), Consolas, monospace;
  color:var(--uv-tx);font-size:14px;line-height:1.6;
}

.uv-h{font-size:17px;font-weight:700}
.uv-d{color:var(--uv-tx2);font-size:12.5px;margin-top:4px}

/* 筛选面板 */
.uv-filters{display:flex;flex-wrap:wrap;gap:18px;align-items:center;background:var(--uv-panel);
  border:1px solid var(--uv-hair);border-radius:12px;padding:12px 16px;margin-bottom:14px}
.uv-refresh{margin-left:auto}
.uv-empty-refresh{margin-top:10px}
.fgroup{display:flex;align-items:center;gap:8px}
.fl{font-size:12px;color:var(--uv-tx3);flex-shrink:0}
.seg{display:flex;background:var(--uv-segbg);border-radius:8px;padding:3px;gap:2px}
.seg button{border:none;background:transparent;color:var(--uv-tx2);font-size:12px;
  padding:5px 13px;border-radius:6px;cursor:pointer;font-family:inherit;transition:all .15s}
.seg button.on{background:var(--bg-active);color:var(--accent-light);font-weight:600}
.dd{position:relative}
.dd-t{background:var(--uv-panel2);border:1px solid var(--uv-hair);color:var(--uv-tx);font-size:12px;
  padding:6px 14px;border-radius:8px;cursor:pointer;font-family:inherit;display:flex;align-items:center;gap:10px}
.dd-t:hover{border-color:var(--border-active)}
.dd-t:disabled{opacity:.5;cursor:default}
.dd-arr{color:var(--uv-tx3)}
.dd-p{position:absolute;top:calc(100% + 4px);left:0;min-width:180px;background:var(--uv-panel2);
  border:1px solid var(--uv-ddb);border-radius:9px;z-index:10;overflow:hidden;
  box-shadow:var(--uv-shadow)}
.dd-o{display:block;width:100%;text-align:left;background:transparent;border:none;color:var(--uv-tx2);
  font-size:12px;padding:8px 14px;cursor:pointer;font-family:inherit}
.dd-o:hover{background:var(--uv-hover)}
.dd-o.on{background:var(--bg-active);color:var(--accent-light);font-weight:600}
.dd-more{padding:6px 14px 8px;font-size:10.5px;color:var(--uv-tx3);border-top:1px solid var(--uv-hair)}

/* KPI */
.uv-kpis{display:grid;grid-template-columns:repeat(4,1fr);gap:12px;margin-bottom:14px}
.kpi{background:var(--uv-panel);border:1px solid var(--uv-hair);border-radius:10px;padding:14px 16px;
  transition:border-color .15s;min-width:0}
.kpi:hover{border-color:var(--border-active)}
.kpi .v{font-family:var(--uv-mono);font-size:21px;font-weight:700}
.kpi .v.plain{color:var(--uv-tx)}
.kpi .v.blue{color:var(--uv-tx)}
.kpi .v.ok{color:var(--uv-ok)}
.kpi .l{font-size:11.5px;color:var(--uv-tx2);margin-top:2px}
.kpi .s{font-size:10.5px;color:var(--uv-tx3);margin-top:2px;font-family:var(--uv-mono)}

/* 节省横幅 */
.uv-save{background:var(--uv-panel);border:1px solid var(--uv-hair);border-radius:12px;padding:14px 18px;margin-bottom:14px}
.uv-save .sv-t{color:var(--uv-ok);font-weight:700;font-size:14.5px}
.uv-save p{color:var(--uv-tx2);font-size:13px;margin:5px 0 0}
.uv-save b{color:var(--uv-tx)}

/* 面板 */
.uv-panel{background:var(--uv-panel);border:1px solid var(--uv-hair);border-radius:12px;padding:14px 16px;margin-bottom:14px}
.uv-panel h4{font-size:12.5px;color:var(--uv-tx2);font-weight:600;margin:0 0 10px;
  display:flex;justify-content:space-between;align-items:center}
.uv-panel .hint{color:var(--uv-tx3);font-weight:400;font-size:11px}
.session-meta{display:flex;align-items:center;gap:10px}
.session-sort{display:inline-flex;gap:3px}
.session-sort button{border:1px solid var(--uv-hair);background:transparent;color:var(--uv-tx3);font-size:10.5px;padding:3px 7px;border-radius:5px;cursor:pointer;font-family:inherit}
.session-sort button.on{background:var(--bg-active);border-color:var(--border-active);color:var(--accent-light);font-weight:600}
.chart-meta{display:flex;align-items:center;gap:12px}
.chart-legend{display:inline-flex;align-items:center;gap:4px;color:var(--uv-tx2);font-size:11px;font-weight:400}
.legend-swatch{display:inline-block;width:8px;height:8px;border-radius:2px}
.legend-swatch.uncached{background:var(--uv-uncached)}
.legend-swatch.cached{background:var(--uv-ok)}
.uv-svg{width:100%;height:auto;display:block}
.uv-svg .axis{stroke:var(--uv-axis)}
.uv-svg .grid{stroke:var(--uv-grid)}
.uv-svg .bar{opacity:.88}
.uv-svg .bar.uncached{fill:var(--uv-uncached)}
.uv-svg .bar.cached{fill:var(--uv-ok)}
.uv-svg .lab{fill:var(--uv-tx2);font-family:Consolas,monospace}

/* 明细表 */
.uv-table{width:100%;border-collapse:collapse;font-size:12px;font-family:var(--uv-mono)}
.uv-table th{background:transparent;color:var(--uv-tx3);padding:7px 10px;text-align:left;font-size:11px;font-weight:600}
.uv-table td{padding:7px 10px;border-top:1px solid var(--uv-rowline);color:var(--uv-tx2)}
.uv-table td:first-child{color:var(--uv-tx)}
.uv-table tr:hover td{background:var(--uv-hover)}
.uv-sname{max-width:220px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.hit-hi{color:var(--uv-ok)}
.hit-no{color:var(--uv-tx3)}
.badge{font-size:10px;padding:1px 7px;border-radius:8px;font-family:inherit;white-space:nowrap}

.uv-empty{color:var(--uv-tx3);padding:24px 0;text-align:center}
.uv-err{color:var(--uv-bad)}
</style>
