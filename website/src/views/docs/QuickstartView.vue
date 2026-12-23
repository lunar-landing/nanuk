<script setup>
import CommandLine from '../../components/CommandLine.vue'
import BearArt from '../../components/BearArt.vue'
import DocLayout from '../../components/DocLayout.vue'
</script>

<template>
  <DocLayout active="quickstart">
    <article class="quick"><section class="warm-banner"><small>使用文档　/　开始使用</small><h1 class="doc-title">快速开始</h1><p>从安装 Nanuk 到完成第一个任务。</p>
<BearArt /></section>
<h2 id="download"><i>01</i>下载与安装</h2>
<p>在发布页选择 Windows 桌面安装包，按提示完成安装。喜欢在终端工作？下载对应系统的 CLI 压缩包，解压后在该目录打开终端。</p>
<a class="cta" href="https://github.com/lunar-landing/nanuk/releases/latest">前往下载　↗</a>
<h2 id="model"><i style="background:#e6dbfa">02</i>连接模型</h2>
<p>桌面端按初始化向导选择服务商、填写 API Key 并选择模型。使用命令行时，运行以下命令启动向导。</p>
<CommandLine command="nanuk init" />
<div class="tip">✳　各端共用一份模型配置。完成一次初始化后，就可以切换使用。</div>
<h2 id="task"><i style="background:#cde6ea">03</i>试试第一个任务</h2>
<p>打开项目，新建会话，试着问 Nanuk「请阅读 README，告诉我如何启动这个项目。」如果使用终端，可以运行下面的命令进入交互界面。</p>
<CommandLine command="nanuk --tui" />
<h2 id="browser"><i>04</i>在浏览器中使用</h2>
<p>在终端运行以下命令，然后在浏览器打开终端显示的本机地址。</p>
<CommandLine command="nanuk" /><h2 id="install"><i>＋</i>安装插件</h2>
<p>从可信来源下载插件压缩包，在 Nanuk 中依次打开「插件中心」「安装插件」「zip 安装」，选择下载的文件。</p>
<router-link class="cta" to="/plugins">浏览插件市场　→</router-link>
<details>
  <summary>源码构建与本地数据</summary>
  <p>安装 Rust 稳定工具链和 Node.js 后，在终端依次运行以下命令。</p>
  <CommandLine command="git clone https://github.com/lunar-landing/nanuk.git" />
  <CommandLine command="cd nanuk &amp;&amp; cargo build --release" />
  <p>编译产物位于 target/release。会话、模型配置和技能默认保存在本机 ~/.nanuk 目录中。</p>
  <router-link to="/docs/models">模型接入指南 →</router-link>
</details>
</article>
    <template #foot>
      <span>© 2026 Nanuk Authors · Apache-2.0</span>
  <span><router-link to="/">首页</router-link> · <router-link to="/docs">文档中心</router-link> · <a href="https://github.com/lunar-landing/nanuk/issues" target="_blank" rel="noopener">反馈问题</a></span>
    </template>
</DocLayout>
</template>
