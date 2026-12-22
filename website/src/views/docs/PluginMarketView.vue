<script setup>
import { onMounted, onUnmounted, ref } from 'vue'
import DocLayout from '../../components/DocLayout.vue'

const SOURCES = [
  'https://raw.githubusercontent.com/lunar-landing/nanuk-plugins/main/index.json',
  'https://cdn.jsdelivr.net/gh/lunar-landing/nanuk-plugins@main/index.json',
]
const PROMPT_SOURCES = [
  'https://raw.githubusercontent.com/lunar-landing/nanuk-plugins/main/PROMPT.md',
  'https://cdn.jsdelivr.net/gh/lunar-landing/nanuk-plugins@main/PROMPT.md',
]

const list = ref([])
const mkState = ref('正在拉取插件清单……')
const listFailed = ref(false)
const promptText = ref('')
const promptFailed = ref(false)
const copyOk = ref(false)
const copyState = ref('')

const faceTitle = (t) => (t === 'tool' ? '声明了工具面（MCP）：AI 可调用' : '声明了界面面：导航入口 + 整栏视图')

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

onMounted(async () => {
  try {
    const data = JSON.parse(await fetchText(SOURCES))
    list.value = (data && data.plugins) || []
    if (!list.value.length) mkState.value = '货架暂时是空的——来当 pioneer。'
    listFailed.value = false
  } catch {
    listFailed.value = true
    mkState.value = '清单拉取失败：GitHub 访问异常，稍后刷新重试，或直接到货架仓库 Releases 页下载。'
  }
  fetchText(PROMPT_SOURCES)
    .then((t) => { promptText.value = t.trim() })
    .catch(() => { promptFailed.value = true })
})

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
onUnmounted(() => clearTimeout(copyTimer))
</script>

<template>
  <DocLayout active="plugin-market" wrapper-class="doc-mkt">
    <h1 class="doc-title">插件市场</h1>
    <p class="doc-lead">社区插件的官方货架：开发者向 <strong>nanuk-plugins</strong> 仓库提交 PR，<strong>审核 merge 即上架</strong>，CI 自动校验清单、打包 zip、发 Release 并刷新市场数据源。完整货架（含筛选与下载量）见<router-link to="/plugins">市场主页</router-link>。</p>

    <div class="mk-panel">
      <div class="p-label">Live · 已上架</div>
      <div class="mk-cards">
        <div v-for="p in list" :key="p.id" class="mk-card">
          <div class="mk-head">
            <b>{{ p.name }}</b><span class="mk-ver">v{{ p.version }}</span>
            <span v-for="t in p.types || []" :key="t" class="mk-face" :title="faceTitle(t)">{{ t === 'tool' ? '工具' : '界面' }}</span>
          </div>
          <p class="mk-desc">{{ p.description }}</p>
          <div class="mk-foot">
            <span class="mk-author">{{ p.author || '社区' }}</span>
            <a class="mk-btn" :href="p.downloadUrl">下载 zip</a>
          </div>
        </div>
      </div>
      <p v-if="listFailed || !list.length" style="margin-top:10px">{{ mkState }}</p>
    </div>

    <div class="mk-panel">
      <div class="p-label">Install · 安装</div>
      <div class="mk-steps">
        <div class="mk-step"><span class="step">01</span>点插件「下载 zip」</div>
        <div class="mk-step"><span class="step">02</span>打开 Nanuk <b>插件中心 → 安装插件 → zip 安装</b></div>
        <div class="mk-step"><span class="step">03</span>选中 zip，<b>即装即用</b>。规范细节见 <router-link to="/docs/plugin-dev">插件开发</router-link></div>
      </div>
    </div>

    <div class="mk-panel">
      <div class="p-label">Publish · 上架</div>
      <p>三步：<span class="step">01</span>按 <router-link to="/docs/plugin-dev">插件开发</router-link> 规范准备插件目录（一个目录 + 一份 <code>plugin.json</code>）<span class="step">02</span>放进货架仓库 <code>plugins/</code> 下提交 PR（模板含自查清单）<span class="step">03</span>维护者审核 merge——CI 自动完成校验、打包、发版与列表刷新，全程公开可追溯。</p>
    </div>

    <div class="ai-block">
      <div class="p-label">AI Prompt · 一句话上架</div>
      <p>把整段提示词复制给任意编码智能体（<b>Nanuk / Claude Code / Cursor</b>…），它会照规范创建插件、本地实测并向货架提交 PR——你只剩审核 merge 这一步。<button class="copy-btn" :class="{ ok: copyOk }" :disabled="!promptText" @click="copyPrompt">复制上架提示词</button><span class="copy-state">{{ copyState }}</span></p>
      <pre>{{ promptFailed ? '提示词加载失败——直接到货架仓库查看 PROMPT.md。' : (promptText || '加载中…') }}</pre>
    </div>

    <template #foot>
      <span>© 2026 Nanuk Authors · Apache-2.0</span>
      <span><router-link to="/">首页</router-link> · <a href="https://github.com/lunar-landing/nanuk" target="_blank" rel="noopener">GitHub</a> · <a href="https://gitee.com/lunarlanding/nanuk" target="_blank" rel="noopener">Gitee</a></span>
    </template>
  </DocLayout>
</template>
