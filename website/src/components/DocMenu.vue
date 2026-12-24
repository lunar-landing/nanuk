<script setup>
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { DOC_GROUPS } from '../content/docsPages.js'
import DocMenuIcon from './DocMenuIcon.vue'

defineProps({ active: String })
const input = ref(null)
const menu = ref(null)
const expanded = ref(false)
const query = ref('')
const keyword = computed(() => query.value.trim().toLowerCase())
const groups = computed(() => DOC_GROUPS.map(group => ({
  ...group,
  items: group.items.filter(item =>
    [group.label, item.label, item.slug, item.description].join(' ').toLowerCase().includes(keyword.value)
  ),
})).filter(group => group.items.length))

function focusSearch(event) {
  if (event.key !== '/' || event.ctrlKey || event.metaKey || event.altKey ||
      event.target.isContentEditable || event.target.matches('input,textarea,select')) return
  event.preventDefault()
  input.value.focus()
}

onMounted(() => {
  window.addEventListener('keydown', focusSearch)
  const current = menu.value.querySelector('.selected')
  if (current && current.offsetTop + current.offsetHeight > menu.value.clientHeight) {
    menu.value.scrollTop = current.offsetTop - menu.value.clientHeight / 2
  }
})
onUnmounted(() => window.removeEventListener('keydown', focusSearch))
</script>

<template>
  <nav ref="menu" class="docs-menu" aria-label="文档导航">
    <div class="controls">
      <label>
        <DocMenuIcon name="search" />
        <input ref="input" v-model="query" type="search" placeholder="搜索文档目录" aria-label="搜索文档目录" aria-keyshortcuts="/">
        <kbd>/</kbd>
      </label>
      <button v-if="!keyword" :aria-expanded="expanded" aria-controls="doc-links" @click="expanded = !expanded">
        目录 <DocMenuIcon name="chevron" />
      </button>
    </div>
    <div id="doc-links" :class="{ visible: expanded || keyword }">
      <span v-if="!groups.length" role="status">没有匹配的文档</span>
      <template v-for="group in groups" :key="group.label">
        <router-link v-if="group.items[0].slug === 'index'" class="home" to="/docs" :class="{ selected: active === 'index' }">
          <DocMenuIcon name="index" />文档中心
        </router-link>
        <details v-else :key="group.label + keyword" open>
          <summary>{{ group.label }}<DocMenuIcon name="chevron" /></summary>
          <router-link v-for="item in group.items" :key="item.slug" :to="'/docs/' + item.slug"
            :class="{ selected: active === item.slug }" @click="expanded = false">
            <DocMenuIcon :name="item.slug" />{{ item.label }}
          </router-link>
        </details>
      </template>
    </div>
  </nav>
</template>

<style scoped>
.docs-menu {
  position: sticky;
  top: 18px;
  max-height: calc(100vh - 36px);
  overflow: auto;
  scrollbar-width: thin;
  color: var(--t1);
  font: 14px/1.4 Arial, "Microsoft YaHei", sans-serif;
}
.controls, label, a, summary, button { display: flex; align-items: center; gap: 11px }
.controls { position: sticky; top: 0; z-index: 1; background: var(--bg); padding-bottom: 9px }
label, button {
  height: 41px;
  padding: 0 11px;
  border: 1px solid var(--line);
  border-radius: 12px;
  background: var(--card);
  color: var(--t2);
  gap: 8px;
  font: inherit;
}
label, input { flex: 1; min-width: 0 }
input { background: none; color: inherit; border: 0; outline: none; font: inherit }
label:focus-within { border-color: var(--accent) }
kbd { font: 13px monospace; border: 1px solid var(--line); padding: 1px 5px; border-radius: 5px }
button, summary { cursor: pointer }
button { display: none }
a { min-height: 42px; margin: 3px 0; padding: 0 11px; color: var(--t2); border-radius: 9px; scroll-margin-top: 52px }
.home { min-height: 36px; font-weight: 600 }
a:hover, summary:hover { background: #ed995022; color: var(--t1) }
a.selected { background: var(--brand-soft); color: var(--brand); font-weight: bold }
a.selected::after { content: ""; width: 6px; height: 6px; background: #e96426; border-radius: 50%; margin-left: auto }
details + details { border-top: 1px solid var(--line); margin-top: 9px }
summary { list-style: none; font-weight: bold; font-size: 13px; height: 38px; margin-top: 14px; padding: 0 10px; color: var(--t2); border-radius: 9px }
summary::-webkit-details-marker { display: none }
summary svg { margin-left: auto; opacity: .7 }
details:not([open]) summary svg, button[aria-expanded="false"] svg { transform: rotate(-90deg) }
@media (max-width: 900px) {
  .docs-menu { position: static; max-height: none; overflow: visible }
  .controls { position: static; padding: 0 }
  button { display: flex }
  kbd, #doc-links:not(.visible) { display: none }
  #doc-links { max-height: 55vh; overflow: auto; margin-top: 10px }
  a, summary { min-height: 42px }
}
</style>
