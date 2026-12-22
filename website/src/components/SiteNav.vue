<script setup>
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { useRoute } from 'vue-router'
import { useTheme } from '../composables/theme.js'

const VERSION = 'v0.3.1'
const RELEASE = 'https://github.com/lunar-landing/nanuk/releases/latest'
const GITHUB = 'https://github.com/lunar-landing/nanuk'
const ANNOUNCE = '已发布：深度思考三态开关（Auto/开/关 随模型记忆）· 强制思考模型 400 修复 · 输入区浮层互斥 · 弹窗实心化'

const route = useRoute()
const { theme, toggle } = useTheme()

const BASE = import.meta.env.BASE_URL
const logoSrc = BASE + 'assets/nanuk-logo.png'

const isDocs = computed(() => route.meta.section === 'docs')
const isHome = computed(() => route.meta.section === 'home')
const wrapCls = computed(() => (isDocs.value ? 'wrap-wide' : 'wrap'))

const docsHref = computed(() => (isDocs.value ? '/docs' : '/docs/quickstart'))

const announceShown = ref(true)
try { announceShown.value = localStorage.getItem('nanuk-announce-dismissed') !== VERSION } catch {}
function dismissAnnounce() {
  announceShown.value = false
  try { localStorage.setItem('nanuk-announce-dismissed', VERSION) } catch {}
}

const scrolled = ref(false)
const onScroll = () => { scrolled.value = window.scrollY > 4 }

const menuOpen = ref(false)
function onBrandClick(e) {
  if (isHome.value) {
    e.preventDefault()
    window.scrollTo({ top: 0, behavior: 'smooth' })
  }
}

onMounted(() => {
  window.addEventListener('scroll', onScroll, { passive: true })
  onScroll()
})
onUnmounted(() => window.removeEventListener('scroll', onScroll))
</script>

<template>
  <div v-if="announceShown" class="announce">
    <span>🎉 <span class="v">{{ VERSION }}</span> {{ ANNOUNCE }}
      <a :href="RELEASE" target="_blank" rel="noopener">查看发行说明 →</a></span>
    <button class="announce-x" aria-label="关闭公告" @click="dismissAnnounce">✕</button>
  </div>
  <header class="site" :class="{ scrolled }">
    <div :class="wrapCls + ' nav'">
      <router-link class="brand" to="/" @click="onBrandClick">
        <img :src="logoSrc" alt="Nanuk logo"><span class="gd">Nanuk</span>
      </router-link>
      <ul class="nav-links">
        <li><router-link to="/" :class="{ active: isHome }">首页</router-link></li>
        <li><router-link :to="docsHref" :class="{ active: isDocs }">文档</router-link></li>
        <li><router-link to="/plugins" :class="{ active: route.meta.section === 'plugins' }">插件</router-link></li>
      </ul>
      <div class="nav-right">
        <a class="gh-btn" :href="GITHUB" target="_blank" rel="noopener">★ GitHub</a>
        <button class="icon-btn" aria-label="切换主题" @click="toggle">
          <svg v-if="theme === 'dark'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="4"/><path d="M12 2v2m0 16v2M4.9 4.9l1.4 1.4m11.3 11.3 1.4 1.4M2 12h2m16 0h2M4.9 19.1l1.4-1.4m11.3-11.3 1.4-1.4"/></svg>
          <svg v-else viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M21 12.8A9 9 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8z"/></svg>
        </button>
        <a class="gh-btn sn-cta" :href="RELEASE" target="_blank" rel="noopener">获取安装包</a>
        <button class="icon-btn menu-btn" aria-label="菜单" @click="menuOpen = !menuOpen">{{ menuOpen ? '✕' : '☰' }}</button>
      </div>
    </div>
  </header>
  <nav class="mobile-menu" :class="{ show: menuOpen }">
    <template v-if="isDocs">
      <router-link to="/docs" @click="menuOpen = false">文档中心</router-link>
      <router-link to="/" @click="menuOpen = false">首页</router-link>
    </template>
    <template v-else>
      <a :href="GITHUB" target="_blank" rel="noopener">GitHub ↗</a>
      <router-link to="/plugins" @click="menuOpen = false">插件市场</router-link>
      <router-link to="/docs/quickstart" @click="menuOpen = false">快速开始</router-link>
      <a :href="RELEASE" target="_blank" rel="noopener">获取安装包 →</a>
    </template>
  </nav>
</template>
