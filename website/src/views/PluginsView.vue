<script setup>
import BearArt from '../components/BearArt.vue'
import { computed, onMounted, ref } from 'vue'

const RELEASE_NOTE = 'https://github.com/lunar-landing/nanuk-plugins'
const year = new Date().getFullYear()

const SOURCES = [
  'https://raw.githubusercontent.com/lunar-landing/nanuk-plugins/main/index.json',
  'https://cdn.jsdelivr.net/gh/lunar-landing/nanuk-plugins@main/index.json',
]
const REPO_API = 'https://api.github.com/repos/lunar-landing/nanuk-plugins/releases/tags/market'


const list = ref([])
const dlMap = ref({})
const q = ref('')
const activeType = ref('')
const state = ref('正在拉取插件清单……')
const listFailed = ref(false)
const stPlugins = ref('–')
const stDl = ref('–')


const filtered = computed(() => {
  const kw = q.value.toLowerCase()
  return list.value.filter((p) => {
    if (kw && !(p.name + ' ' + p.description + ' ' + p.author + ' ' + p.id).toLowerCase().includes(kw)) return false
    if (activeType.value && !(p.types || []).includes(activeType.value)) return false
    return true
  })
})

const faceTitle = (t) => (t === 'tool' ? '声明了工具面（MCP）：AI 可调用' : '声明了界面面：导航入口 + 整栏视图')
const dlCount = (p) => (dlMap.value[p.id] != null ? dlMap.value[p.id] : p.downloads || 0)

const stateText = computed(() => {
  if (listFailed.value) return state.value
  if (!list.value.length) return state.value
  if (!filtered.value.length) return '没有匹配的插件——换个关键词试试。'
  return ''
})

async function fetchJson(sources) {
  let lastErr
  for (const src of sources) {
    try {
      const r = await fetch(src + '?_=' + Date.now(), { cache: 'no-store' })
      if (!r.ok) throw new Error(String(r.status))
      return await r.json()
    } catch (e) { lastErr = e }
  }
  throw lastErr
}

async function loadPlugins() {
  try {
    const data = await fetchJson(SOURCES)
    list.value = (data && data.plugins) || []
    stPlugins.value = list.value.length
    if (!list.value.length) state.value = '暂无已上架的插件。'
    listFailed.value = false
  } catch {
    listFailed.value = true
    state.value = '清单拉取失败：GitHub 访问异常，稍后刷新重试。'
    return
  }
  try {
    const rel = await fetchJson([REPO_API])
    let total = 0
    const map = {}
    ;(rel.assets || []).forEach((a) => {
      const m = /^(.+)-(\d+\.\d+\.\d+)\.zip$/.exec(a.name)
      if (m) { map[m[1]] = a.download_count; total += a.download_count || 0 }
    })
    dlMap.value = map
    stDl.value = total
  } catch { /* 限流时保持 index 快照值 */ }
}

onMounted(loadPlugins)
</script>

<template>
<div class="page-plugins">
<section class="wrap">
    <div class="warm-banner">
      <small>NANUK　/　PLUGINS</small>
      <h1>插件市场</h1>
      <p>为工作区添加新面板，或让 AI 调用更多工具。</p>
      <router-link to="/docs/plugin-market">安装与上架指南　→</router-link>
      <BearArt />
    </div>
    <div class="deck">
      <label class="search">

        <input v-model="q" type="search" aria-label="搜索插件" placeholder="搜索插件名称或功能…" autocomplete="off">
      </label>
      <div class="chips">
        <button class="chip" :class="{ on: activeType === '' }" @click="activeType = ''">全部</button>
        <button class="chip" :class="{ on: activeType === 'view' }" @click="activeType = 'view'">界面插件</button>
        <button class="chip" :class="{ on: activeType === 'tool' }" @click="activeType = 'tool'">MCP 工具</button>
      </div>
    </div>
</section>

<div class="wrap">
  <div class="count-row">
    <span class="count">{{ filtered.length }} / {{ stPlugins }} 个插件　·　{{ stDl }} 次下载</span>
  </div>
  <div class="grid">
    <details v-for="p in filtered" :key="p.id" class="card">
      <summary>
        <div class="head">
          <span class="plugin-icon" aria-hidden="true">{{ p.types?.includes('view') ? '▦' : '{ }' }}</span>
          <span v-for="t in p.types || []" :key="t" class="face" :title="faceTitle(t)">{{ t === 'tool' ? 'MCP 工具' : '界面插件' }}</span>
        </div>
        <h3>{{ p.name }}</h3>
        <p>{{ p.description }}</p>
        <b>查看详情　＋</b>
      </summary>
      <div class="foot">
        <span>{{ p.author }} · v{{ p.version }} · ↓ {{ dlCount(p) }}</span>
        <a class="btn" :href="p.downloadUrl">下载 zip ↓</a>
      </div>
    </details>
  </div>
  <div v-if="stateText" class="state">{{ stateText }}</div>

  <footer>
    <span>© {{ year }} NANUK AUTHORS · APACHE-2.0</span>
    <span><router-link to="/">首页</router-link> · <router-link to="/docs">文档中心</router-link> · <a :href="RELEASE_NOTE" target="_blank" rel="noopener">插件仓库</a></span>
  </footer>
</div>
</div>
</template>
