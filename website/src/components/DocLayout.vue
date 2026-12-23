<script setup>
import { computed, ref, onMounted } from 'vue'
import DocMenu from './DocMenu.vue'
import { articles } from '../content/docsPages.js'

const article = ref(null)
const headings = ref([])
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

const props = defineProps({ active: { type: String, default: '' }, wrapperClass: { type: String, default: '' } })

const position = computed(() => articles.findIndex(item => item.slug === props.active))
const previous = computed(() => articles[position.value - 1])
const next = computed(() => articles[position.value + 1])
const docPath = (slug) => (slug === 'index' ? '/docs' : `/docs/${slug}`)
</script>

<template>
  <div class="wrap-wide doc-layout" :class="wrapperClass">
    <DocMenu :active="active" />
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
      <router-link class="market-link" v-if="active.startsWith('plugin')" to="/plugins">资源市场　↗</router-link>
    </aside>
  </div>
  <footer v-if="$slots.foot" class="doc-foot wrap-wide"><slot name="foot" /></footer>
</template>
