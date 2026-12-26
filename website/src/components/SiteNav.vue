<script setup>
import { useTheme } from '../composables/theme.js'
const { theme, toggle } = useTheme()
const logo = import.meta.env.BASE_URL + 'assets/nanuk-logo.png'
</script>

<template>
  <header class="site">
    <router-link class="logo" to="/"><img :src="logo" alt="">Nanuk</router-link>
    <nav>
      <router-link to="/">首页</router-link>
      <router-link to="/docs" :class="{active: $route.meta.section === 'docs'}">文档</router-link>
      <router-link to="/plugins">资源</router-link>
      <router-link to="/blog" :class="{active: $route.meta.section === 'blog'}">博客</router-link>
    </nav>
    <div>
      <a href="https://github.com/lunar-landing/nanuk" target="_blank" rel="noopener">GitHub ↗</a>
      <button aria-label="切换主题" @click="toggle">
        <svg v-if="theme === 'dark'" class="theme-icon sun" viewBox="0 0 24 24" aria-hidden="true">
          <circle cx="12" cy="12" r="4.5" fill="currentColor" />
          <path d="M12 2v2.2M12 19.8V22M4.93 4.93l1.55 1.55M17.52 17.52l1.55 1.55M2 12h2.2M19.8 12H22M4.93 19.07l1.55-1.55M17.52 6.48l1.55-1.55" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" />
        </svg>
        <svg v-else class="theme-icon moon" viewBox="0 0 24 24" aria-hidden="true">
          <path d="M20.6 14.1A8.9 8.9 0 0 1 9.9 3.4a9 9 0 1 0 10.7 10.7Z" fill="currentColor" />
        </svg>
      </button>
    </div>
  </header>
</template>
