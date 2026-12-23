<script setup>
import { computed, ref, onMounted } from 'vue'
const query = ref('')
const article = ref(null)
const headings = ref([])
const groups = computed(() => DOC_GROUPS.map(group => ({
  ...group,
  items: group.items.filter(item => (item.label + item.slug + (item.description || '')).toLowerCase().includes(query.value.trim().toLowerCase()))
})).filter(group => group.items.length))
onMounted(() => {
  article.value.querySelectorAll('pre.code').forEach(block => {
    const button = document.createElement('button')
    const code = block.textContent.replace(/^\$ /gm, '').trim()
    button.className = 'copy-code'
    button.textContent = '复制'
    button.onclick = async () => {
      try {
        await navigator.clipboard.writeText(code)
        button.textContent = '已复制'
      } catch {
        button.textContent = '请手动复制'
      }
      setTimeout(() => { button.textContent = '复制' }, 1800)
    }
    block.before(button)
  })
  headings.value = Array.from(article.value.querySelectorAll('h2')).map((node, i) => {
    if (!node.id) node.id = 'topic-' + i
    return { id: node.id, title: node.querySelector('i') ? node.lastChild.textContent.trim() : node.textContent.trim() }
  })
})

import { DOC_GROUPS, articles } from '../content/docsPages.js'

const props = defineProps({ active: { type: String, default: '' }, wrapperClass: { type: String, default: '' } })

const position = computed(() => articles.findIndex(item => item.slug === props.active))
const previous = computed(() => articles[position.value - 1])
const next = computed(() => articles[position.value + 1])
const docPath = (slug) => (slug === 'index' ? '/docs' : `/docs/${slug}`)
</script>

<template>
  <div class="wrap-wide doc-layout" :class="wrapperClass">
    <aside class="dside">
      <input type="search" v-model="query" placeholder="搜索文档目录…" aria-label="搜索文档目录">
      <span v-if="!groups.length">没有匹配的目录</span>
      <template v-for="grp in groups" :key="grp.label">
        <div class="grp">{{ grp.label }}</div>
        <router-link
          v-for="it in grp.items"
          :key="it.slug"
          :to="docPath(it.slug)"
          :class="{ active: it.slug === active }"
        >{{ it.label }}<span v-if="active !== it.slug" aria-hidden="true"> ↗</span></router-link>
      </template>
    </aside>
    <main class="dmain" ref="article">
      <slot />
      <nav v-if="position >= 0" class="pager" aria-label="继续阅读">
        <router-link v-if="previous" :to="docPath(previous.slug)"><span class="dir">← 上一篇</span>{{ previous.label }}</router-link>
        <router-link v-if="next" class="next" :to="docPath(next.slug)"><span class="dir">下一篇 →</span>{{ next.label }}</router-link>
        <router-link v-else to="/docs">返回文档中心 →</router-link>
      </nav>
    </main>
    <aside v-if="headings.length" class="topics">
      <b>本页目录</b>
      <a v-for="item in headings" :key="item.id" :href="'#' + item.id">{{ item.title }}</a>
      <router-link class="market-link" v-if="active.startsWith('plugin')" to="/plugins">插件市场　↗</router-link>
    </aside>
  </div>
  <footer v-if="$slots.foot" class="doc-foot wrap-wide"><slot name="foot" /></footer>
</template>
