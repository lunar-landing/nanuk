<script setup>
import BearArt from '../components/BearArt.vue'
import { computed, onMounted, ref } from 'vue'

const RELEASE_NOTE = 'https://github.com/lunar-landing/nanuk-resources'
const year = new Date().getFullYear()

const SOURCES = [
  'https://raw.githubusercontent.com/lunar-landing/nanuk-resources/main/index.json',
  'https://cdn.jsdelivr.net/gh/lunar-landing/nanuk-resources@main/index.json',
]
const REPO_API = 'https://api.github.com/repos/lunar-landing/nanuk-resources/releases/tags/market'


const list = ref([])
const dlMap = ref({})
const q = ref('')
const categories = { plugin: '插件', pet: '桌面宠物' }
const activeType = ref('')
const state = ref('正在拉取资源清单……')
const listFailed = ref(false)
const stResources = ref('–')
const stDl = ref('–')


const filtered = computed(() => {
  const kw = q.value.toLowerCase()
  return list.value.filter((p) => {
    if (kw && !(p.name + ' ' + p.description + ' ' + p.author + ' ' + p.id).toLowerCase().includes(kw)) return false
    if (activeType.value && p.category !== activeType.value) return false
    return true
  })
})

const dlCount = (p) => (dlMap.value[p.downloadUrl.split('/').pop()] != null ? dlMap.value[p.downloadUrl.split('/').pop()] : p.downloads || 0)

const stateText = computed(() => {
  if (listFailed.value) return state.value
  if (!list.value.length) return state.value
  if (!filtered.value.length) return '没有匹配的资源——换个关键词试试。'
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

async function loadResources() {
  try {
    const data = await fetchJson(SOURCES)
    list.value = [
      ...(data.plugins || []).map(p => ({ ...p, category: 'plugin' })),
      ...(data.pets || []).map(p => ({ ...p, category: 'pet' })),
    ]
    stDl.value = list.value.reduce((n,p) => n + (p.downloads || 0), 0)
    stResources.value = list.value.length
    if (!list.value.length) state.value = '暂无已上架的资源。'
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
      if (m) { map[a.name] = a.download_count; total += a.download_count || 0 }
    })
    dlMap.value = map
    stDl.value = total
  } catch { /* 限流时保持 index 快照值 */ }
}

onMounted(loadResources)
</script>

<template>
<div class="page-plugins">
<section class="wrap">
    <div class="warm-banner">
      <small>NANUK　/　RESOURCES</small>
      <h1>资源市场</h1>
      <p>在插件中心安装插件，或在「设置 → 桌面宠物」中导入宠物 ZIP。</p>
      <router-link to="/docs/plugin-market">插件指南　→</router-link>
      <a :href="RELEASE_NOTE + '/blob/main/PETS.md'">宠物制作指南　→</a>
      <BearArt />
    </div>
    <div class="deck">
      <label class="search">

        <input v-model="q" type="search" aria-label="搜索资源" placeholder="搜索资源名称或功能…" autocomplete="off">
      </label>
      <div class="chips">
        <button class="chip" :class="{ on: activeType === '' }" @click="activeType = ''">全部</button>
        <button v-for="(label, key) in categories" :key="key" class="chip" :class="{ on: activeType === key }" @click="activeType = key">{{ label }}</button>
      </div>
    </div>
</section>

<div class="wrap">
  <div class="count-row">
    <span class="count">{{ filtered.length }} / {{ stResources }} 个资源　·　{{ stDl }} 次下载</span>
  </div>
  <div class="grid">
    <details v-for="p in filtered" :key="p.downloadUrl" class="card">
      <summary>
        <div class="head">
          <img v-if="p.previewUrl" :src="p.previewUrl" :alt="p.name" width="110" height="110" loading="lazy" style="object-fit:contain">
          <span v-else class="plugin-icon" aria-hidden="true">{{ p.category === 'pet' ? '🐾' : '▦' }}</span>
          <span class="face">{{ categories[p.category] }}</span>
        </div>
        <h3>{{ p.name }}</h3>
        <p>{{ p.description }}</p>
        <small v-if="p.license">{{ p.author }} · {{ p.license }}</small>
        <b>查看详情　＋</b>
      </summary>
      <p v-if="p.source"><a :href="p.source">原作与许可</a> · 动画已转换为 Nanuk 格式</p>
      <div class="foot">
        <span>{{ p.author }} · v{{ p.version }} · ↓ {{ dlCount(p) }}</span>
        <a class="btn" :href="p.downloadUrl">下载 zip ↓</a>
      </div>
    </details>
  </div>
  <div v-if="stateText" class="state">{{ stateText }}</div>

  <footer>
    <span>© {{ year }} NANUK AUTHORS · 资源许可见各包</span>
    <span><router-link to="/">首页</router-link> · <router-link to="/docs">文档中心</router-link> · <a :href="RELEASE_NOTE" target="_blank" rel="noopener">资源仓库</a></span>
  </footer>
</div>
</div>
</template>
