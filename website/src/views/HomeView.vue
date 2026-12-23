<script setup>
import { ref } from 'vue'
import BearArt from '../components/BearArt.vue'

const base = import.meta.env.BASE_URL
const views = { desktop: '任务对话', workspace: '项目文件', preview: '内容预览' }
const current = ref('desktop')
</script>

<template>
<main><section><BearArt /><article><small>OPEN SOURCE　 /　 AI CODING</small><h1>Nanuk.</h1><h2>和小熊一起，把代码写好。</h2><div class="actions"><a href="https://github.com/lunar-landing/nanuk/releases/latest">下载 Windows 版 ↓</a><router-link to="/docs/quickstart">快速开始 ↗</router-link></div></article></section><div class="modes">
<a href="#showcase"><b>桌面工作区　↓</b>对照文件，逐项查看改动</a>
<router-link to="/docs/quickstart#task"><b>终端助手　↗</b>用命令行继续手头的任务</router-link>
<router-link to="/docs/quickstart#browser"><b>浏览器工作区　↗</b>连接本机服务，打开已有会话</router-link>
</div>
<div id="showcase">
<small>01　/　WORKSPACE</small>

<div class="views">
  <button v-for="(label,key) in views" :key="key" :aria-pressed="current === key" @click="current = key">{{ label }}</button>
</div>
<figure><img :src="base + 'assets/' + current + '-dark.png'" :alt="'Nanuk ' + views[current]"></figure>
</div>
<div class="more">
<router-link to="/plugins"><small>02　/　RESOURCES</small><h2>挑选宠物和插件。</h2><p>更换桌面宠物，添加工作区面板，或接入 AI 可以调用的 MCP 工具。</p><b>逛逛资源市场　→</b></router-link>
<router-link to="/docs/quickstart"><small>03　/　GUIDES</small><h2>第一次用 Nanuk？</h2><p>从安装到连接模型，跟着指南跑通第一个任务。</p><b>阅读快速开始　→</b></router-link>
</div>
<div class="end"><h2>打开项目，和小熊一起写代码。</h2><a class="cta" href="https://github.com/lunar-landing/nanuk/releases/latest">下载 Nanuk　↓</a></div>
</main>
<footer><strong>Nanuk</strong><span>Apache 2.0 开源</span><router-link to="/docs/quickstart">文档</router-link><router-link to="/plugins">资源市场</router-link><a href="https://github.com/lunar-landing/nanuk">GitHub ↗</a><a href="#">回到顶部 ↑</a></footer>
</template>
