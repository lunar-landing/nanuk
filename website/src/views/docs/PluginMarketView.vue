<script setup>
import BearArt from '../../components/BearArt.vue'
import { onMounted, onUnmounted, ref } from 'vue'
import DocLayout from '../../components/DocLayout.vue'

const PROMPT_SOURCES = [
  'https://raw.githubusercontent.com/lunar-landing/nanuk-resources/main/PROMPT.md',
  'https://cdn.jsdelivr.net/gh/lunar-landing/nanuk-resources@main/PROMPT.md',
]

const promptText = ref('')
const promptFailed = ref(false)
const copyOk = ref(false)
const copyState = ref('')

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

onMounted(() => {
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
    <div class="warm-banner"><small>使用文档　/　扩展功能</small><h1 class="doc-title">插件指南</h1><BearArt /></div>
    <div class="doc">
      <h2 id="install" class="doc-h2">安装插件</h2>
      <ol>
        <li>在<router-link to="/plugins">资源市场</router-link>展开插件详情，点击「下载 zip」。</li>
        <li>打开 Nanuk，依次选择「插件中心 → 安装插件 → zip 安装」。</li>
        <li>选择下载的 ZIP 文件，确认安装。</li>
      </ol>
      <h2 id="publish" class="doc-h2">上架插件</h2>
      <ol>
        <li>按<router-link to="/docs/plugin-dev">开发插件</router-link>准备插件目录和 <code>plugin.json</code>，在本地测试。</li>
        <li>将插件目录放入 <a href="https://github.com/lunar-landing/nanuk-resources">nanuk-resources 仓库</a>的 <code>plugins/</code> 下，按模板填写自查清单并提交合并请求。</li>
        <li>维护者审核并合并后，自动化流程会校验插件、打包发布并更新市场列表。</li>
      </ol>
    </div>
    <div class="ai-block">
      <div class="p-label">AI Prompt · 一句话上架</div>
      <p>复制提示词，让编码助手协助准备插件。提交前请检查生成的文件和测试结果。<button class="copy-btn" :class="{ ok: copyOk }" :disabled="!promptText" @click="copyPrompt">复制上架提示词</button><span class="copy-state">{{ copyState }}</span></p>
      <pre>{{ promptFailed ? '提示词加载失败——直接到资源仓库查看 PROMPT.md。' : (promptText || '加载中…') }}</pre>
    </div>

    <template #foot>
      <span>© 2026 Nanuk Authors · Apache-2.0</span>
      <span><router-link to="/">首页</router-link> · <a href="https://github.com/lunar-landing/nanuk" target="_blank" rel="noopener">GitHub</a> · <a href="https://gitee.com/lunarlanding/nanuk" target="_blank" rel="noopener">Gitee</a></span>
    </template>
  </DocLayout>
</template>
