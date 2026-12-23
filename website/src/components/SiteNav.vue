<script setup>
import { useTheme } from '../composables/theme.js'
const { theme, toggle } = useTheme()
const logo = import.meta.env.BASE_URL + 'assets/nanuk-logo.png'
</script>

<template>
  <header class="site">
    <router-link class="logo" to="/"><img :src="logo" alt="">Nanuk</router-link>
    <nav>
      <router-link to="/">产品首页</router-link>
      <router-link to="/docs" :class="{active: $route.meta.section === 'docs'}">使用文档</router-link>
      <router-link to="/plugins">插件市场</router-link>
    </nav>
    <div>
      <a href="https://github.com/lunar-landing/nanuk" target="_blank" rel="noopener">GitHub ↗</a>
      <button aria-label="切换主题" @click="toggle">{{ theme === 'dark' ? '☀' : '☾' }}</button>
    </div>
  </header>
</template>
