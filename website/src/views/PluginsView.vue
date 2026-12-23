<script setup>
import BearArt from '../components/BearArt.vue'
import { computed, onMounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import ResourceDetail from '../components/ResourceDetail.vue'

const route = useRoute()
const router = useRouter()
const marketBase = import.meta.env.BASE_URL + 'market/'
const introductions = {
  'plugin/hello-view': '在一个面板里查看本地模块清单，了解哪些模块正在运行，哪些已停用。',
  'pet/desk-otter': '戴着眼镜、穿着蓝衬衫的像素小水獭，陪你一起在桌前工作。',
  'pet/diandian': '点点是一只睡眼惺忪的狸花白猫，喜欢蜷起身子，安静地陪在你身边。',
}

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
const activeType = computed(() => route.params.category || (route.query.kind === 'pet' ? 'pet' : 'plugin'))
const selected = computed(() => list.value.filter(p => p.category === activeType.value))
const detail = computed(() => selected.value.find(p => p.id === route.params.id))
watch(detail, item => {
  if (item) document.title = item.name + ' · ' + categories[item.category] + ' · Nanuk'
})
const state = ref('正在拉取资源清单……')
const listFailed = ref(false)
const filtered = computed(() => {
  const kw = q.value.trim().toLowerCase()
  return selected.value.filter(p => [p.name, p.description, p.author, p.id].join(' ').toLowerCase().includes(kw))
})

function selectCategory(key) {
  if (activeType.value === key) return
  router.replace({ name: 'plugins', query: key === 'pet' ? { kind: 'pet' } : {} })
  q.value = ''
}

const dlCount = (p) => (dlMap.value[p.downloadUrl.split('/').pop()] != null ? dlMap.value[p.downloadUrl.split('/').pop()] : p.downloads || 0)

const downloads = computed(() => selected.value.reduce((sum, p) => sum + dlCount(p), 0))

const stateText = computed(() => {
  if (listFailed.value) return state.value
  if (!list.value.length) return state.value
  if (!selected.value.length) return '暂无已上架的' + categories[activeType.value] + '。'
  if (!filtered.value.length) return '没有匹配的' + categories[activeType.value] + '，换个关键词试试。'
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

const snapshots = new Map()
function display(data) {
  list.value = ['plugin', 'pet'].flatMap(category => (data[category + 's'] || []).map(p => {
    const local = snapshots.get(p.sha256)
    return {
      ...p, category,
      description: introductions[category + '/' + p.id] || p.description,
      previewUrl: local ? marketBase + p.sha256 + '/' + local : p.previewUrl,
      assetBase: local ? marketBase + p.sha256 + '/' : p.previewUrl?.replace(/[^/]+$/, ''),
    }
  }))
}

async function loadResources() {
  try {
    const snapshot = await fetchJson([import.meta.env.BASE_URL + 'market.json'])
    for (const p of snapshot.pets || []) if (p.localPreview) snapshots.set(p.sha256, p.localPreview)
    display(snapshot)
  } catch { /* Local development can use the live index alone. */ }
  try {
    display(await fetchJson(SOURCES))
    if (!list.value.length) state.value = '暂无已上架的资源。'
  } catch {
    if (!list.value.length) {
      listFailed.value = true
      state.value = '清单拉取失败，请稍后刷新重试。'
      return
    }
  }
  try {
    const rel = await fetchJson([REPO_API])
    dlMap.value = Object.fromEntries((rel.assets || []).map(a => [a.name, a.download_count]))
  } catch { /* 限流时保持 index 快照值 */ }
}

onMounted(loadResources)
</script>

<template>
<div class="page-plugins">
<template v-if="route.name === 'resource'">
  <ResourceDetail v-if="detail" :key="detail.category + detail.id + detail.version" :item="detail" :downloads="dlCount(detail)" :repo="RELEASE_NOTE" />
  <div v-else class="wrap state"><router-link to="/plugins">← 资源市场</router-link>
    <p>{{ list.length ? '找不到这项资源，请返回市场查看其他资源。' : state }}</p>
  </div>
</template>
<template v-else>
<section class="wrap">
    <div class="warm-banner">
      <small>NANUK　/　RESOURCES</small>
      <h1>资源市场</h1>
      <p>在插件中心安装插件，或在「设置 → 桌面宠物」中导入宠物 ZIP。</p>
      <router-link to="/docs/plugin-market">插件指南　→</router-link>
      <a :href="RELEASE_NOTE + '/blob/main/PETS.md'">宠物制作指南　→</a>
      <BearArt />
    </div>
    <div class="categories" role="group" aria-label="资源分类">
      <button v-for="(label, key) in categories" :key="key" type="button"
              class="category" :class="key" :aria-pressed="activeType === key"
              :aria-label="label" @click="selectCategory(key)">
        <svg class="category-art" viewBox="0 0 64 64" aria-hidden="true" fill="#fffaf0" stroke="currentColor" stroke-width="3.5" stroke-linejoin="round">
          <path v-if="key === 'plugin'" d="M9 17Q9 13 13 13H25C21 1 41 1 37 13H49Q53 13 53 17V28C65 24 65 44 53 40V51Q53 55 49 55H37C41 43 21 43 25 55H13Q9 55 9 51V40C21 44 21 24 9 28Z"/>
          <g v-else>
            <ellipse cx="10" cy="27" rx="6" ry="8" transform="rotate(-24 10 27)"/>
            <ellipse cx="24" cy="15" rx="6" ry="9" transform="rotate(-10 24 15)"/>
            <ellipse cx="41" cy="15" rx="6" ry="9" transform="rotate(10 41 15)"/>
            <ellipse cx="55" cy="27" rx="6" ry="8" transform="rotate(24 55 27)"/>
            <path d="M32 29C23 29 20 37 14 43C6 53 16 61 25 57Q32 54 39 57C48 61 58 53 50 43C44 37 41 29 32 29Z"/>
          </g>
        </svg>
        <span><strong>{{ label }}</strong><small>{{ key === 'plugin' ? '为工作区添加新功能' : '挑一只陪你工作的伙伴' }}</small></span>
        <span class="choice" aria-hidden="true">{{ activeType === key ? '✓' : '' }}</span>
      </button>
    </div>
    <div class="deck">
      <span class="count" aria-live="polite">
        {{ categories[activeType] }}<template v-if="list.length"> · {{ filtered.length }}{{ q.trim() ? ' / ' + selected.length : '' }} {{ activeType === 'pet' ? '只' : '个' }} · {{ downloads }} 次下载</template>
      </span>
      <label class="search">
        <input v-model="q" type="search" :aria-label="'搜索' + categories[activeType]" :placeholder="'搜索' + categories[activeType] + '…'" autocomplete="off">
      </label>
    </div>
</section>

<div class="wrap">
  <div class="grid">
    <article v-for="p in filtered" :key="p.downloadUrl" class="card">
      <router-link class="listing" :to="'/plugins/' + p.category + '/' + p.id + '/'">
        <div class="head">
          <img v-if="p.previewUrl" :src="p.previewUrl" :alt="p.name" width="110" height="110" loading="lazy" style="object-fit:contain">
          <span v-else class="plugin-icon" aria-hidden="true">{{ p.category === 'pet' ? '🐾' : '▦' }}</span>
          <span class="face">{{ categories[p.category] }}</span>
        </div>
        <h3>{{ p.name }}</h3>
        <p>{{ p.description }}</p>
        <small v-if="p.license">{{ p.author }} · {{ p.license }}</small>
        <b>查看详情　→</b>
      </router-link>
      <div class="foot">
        <span>{{ p.author }} · v{{ p.version }} · ↓ {{ dlCount(p) }}</span>
        <a class="btn" :href="p.downloadUrl">下载 zip ↓</a>
      </div>
    </article>
  </div>
  <div v-if="stateText" class="state">{{ stateText }}</div>

  <footer>
    <span>© {{ year }} NANUK AUTHORS · 资源许可见各包</span>
    <span><router-link to="/">首页</router-link> · <router-link to="/docs">文档中心</router-link> · <a :href="RELEASE_NOTE" target="_blank" rel="noopener">资源仓库</a></span>
  </footer>
</div>
</template>
</div>
</template>
