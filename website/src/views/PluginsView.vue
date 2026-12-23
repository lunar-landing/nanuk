<script setup>
import { computed, onMounted, onUnmounted, ref } from 'vue'

const RELEASE_NOTE = 'https://github.com/lunar-landing/nanuk-plugins'
const year = new Date().getFullYear()

const SOURCES = [
  'https://raw.githubusercontent.com/lunar-landing/nanuk-plugins/main/index.json',
  'https://cdn.jsdelivr.net/gh/lunar-landing/nanuk-plugins@main/index.json',
]
const REPO_API = 'https://api.github.com/repos/lunar-landing/nanuk-plugins/releases/tags/market'
const PROMPT_SOURCES = [
  'https://raw.githubusercontent.com/lunar-landing/nanuk-plugins/main/PROMPT.md',
  'https://cdn.jsdelivr.net/gh/lunar-landing/nanuk-plugins@main/PROMPT.md',
]

const list = ref([])
const dlMap = ref({})
const q = ref('')
const activeType = ref('')
const state = ref('正在拉取插件清单……')
const listFailed = ref(false)
const stPlugins = ref('–')
const stDl = ref('–')
const promptText = ref('')
const promptFailed = ref(false)
const copyOk = ref(false)
const copyState = ref('')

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

async function fetchText(sources) {
  let lastErr
  for (const src of sources) {
    try {
      const r = await fetch(src + '?_=' + Date.now(), { cache: 'no-store' })
      if (!r.ok) throw new Error(String(r.status))
      return await r.text()
    } catch (e) { lastErr = e }
  }
  throw lastErr
}

async function loadPlugins() {
  try {
    const data = await fetchJson(SOURCES)
    list.value = (data && data.plugins) || []
    stPlugins.value = list.value.length
    if (!list.value.length) state.value = '货架暂时是空的——点上方仓库链接来当 pioneer。'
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

let copyTimer = 0
async function copyPrompt() {
  if (!promptText.value) return
  let ok = false
  try {
    if (navigator.clipboard && navigator.clipboard.writeText) {
      await navigator.clipboard.writeText(promptText.value)
      ok = true
    } else throw new Error('no clipboard')
  } catch {
    const ta = document.createElement('textarea')
    ta.value = promptText.value
    document.body.appendChild(ta)
    ta.select()
    ok = document.execCommand('copy')
    document.body.removeChild(ta)
  }
  copyOk.value = ok
  copyState.value = ok ? 'copied' : 'copy failed'
  clearTimeout(copyTimer)
  copyTimer = setTimeout(() => { copyState.value = ''; copyOk.value = false }, 2200)
}

onMounted(() => {
  loadPlugins()
  fetchText(PROMPT_SOURCES)
    .then((t) => { promptText.value = String(t).trim() })
    .catch(() => { promptFailed.value = true })
})
onUnmounted(() => clearTimeout(copyTimer))
</script>

<template>
<div class="page-plugins">
<section class="hero">
  <div class="hero-bg"></div>
  <div class="wrap">
    <div class="top">
      <div class="copy">
        <span class="badge"><i></i>MARKETPLACE · COMMUNITY</span>
        <h1>插件<span class="gd">市场</span></h1>
        <p class="lead">社区插件的官方货架：向 <a :href="RELEASE_NOTE" target="_blank" rel="noopener">nanuk-plugins</a> 仓库提交 PR，审核 merge 即自动打包上架。<router-link to="/docs/plugin-market">上架指引 →</router-link></p>
      </div>
      <div class="stats">
        <div class="st"><div class="n">{{ stPlugins }}</div><div class="l">个插件</div></div>
        <div class="st"><div class="n g">{{ stDl }}</div><div class="l">次下载</div></div>
        <div class="st"><div class="n">100%</div><div class="l">审核上架</div></div>
      </div>
    </div>
    <div class="deck">
      <label class="search">
        <svg viewBox="0 0 24 24"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/></svg>
        <input v-model="q" type="search" placeholder="搜索名称 / 描述 / 作者" autocomplete="off">
      </label>
      <div class="chips">
        <button class="chip" :class="{ on: activeType === '' }" @click="activeType = ''">全部</button>
        <button class="chip" :class="{ on: activeType === 'view' }" @click="activeType = 'view'">界面</button>
        <button class="chip" :class="{ on: activeType === 'tool' }" @click="activeType = 'tool'">工具</button>
      </div>
    </div>
  </div>
</section>

<div class="wrap">
  <div class="count-row">
    <span class="count">{{ filtered.length }} / {{ list.length }}</span>
  </div>
  <div class="grid">
    <div v-for="p in filtered" :key="p.id" class="card">
      <div class="head">
        <b>{{ p.name }}</b><span class="ver">v{{ p.version }}</span>
        <span v-for="t in p.types || []" :key="t" class="face" :title="faceTitle(t)">{{ t === 'tool' ? '工具' : '界面' }}</span>
      </div>
      <p class="desc">{{ p.description }}</p>
      <div class="foot">
        <span class="dl">↓ <b>{{ dlCount(p) }}</b></span>
        <a class="btn" :href="p.downloadUrl">下载 zip ↓</a>
      </div>
    </div>
  </div>
  <div v-if="stateText" class="state">{{ stateText }}</div>

  <div class="panel">
    <div class="p-label">How to install · 安装</div>
    <div class="how-row">
      <div class="how-cell"><span class="step">01</span>点卡片「下载 zip」</div>
      <div class="how-cell"><span class="step">02</span>打开 Nanuk <b>插件中心 → 安装插件 → zip 安装</b></div>
      <div class="how-cell"><span class="step">03</span>选中 zip，<b>即装即用</b>。上架指引见 <router-link to="/docs/plugin-market">文档</router-link></div>
    </div>
  </div>

  <div class="panel ai-block">
    <div class="p-label">AI Prompt · 一句话上架</div>
    <p>把整段提示词复制给任意编码智能体（<b>Nanuk / Claude Code / Cursor</b>…），它会照规范创建插件、本地实测并向货架提交 PR——你只剩审核 merge 这一步。<button class="copy-btn" :class="{ ok: copyOk }" :disabled="!promptText" @click="copyPrompt">复制上架提示词</button><span class="copy-state">{{ copyState }}</span></p>
    <pre>{{ promptFailed ? '提示词加载失败——直接到货架仓库查看 PROMPT.md。' : (promptText || '加载中…') }}</pre>
  </div>

  <footer>
    <span>© {{ year }} NANUK AUTHORS · APACHE-2.0</span>
    <span><router-link to="/">首页</router-link> · <router-link to="/docs">文档中心</router-link> · <a :href="RELEASE_NOTE" target="_blank" rel="noopener">货架仓库</a></span>
  </footer>
</div>
</div>
</template>
