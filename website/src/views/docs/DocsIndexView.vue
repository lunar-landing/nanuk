<template>
<div class="page-docs">
<section class="docs-head wrap-wide">
  <p class="crumb" style="padding:0"><router-link to="/">首页</router-link><span class="sep">/</span>文档中心</p>
  <span class="pill">DOCS · 文档中心</span>
  <h1>文档中心</h1>
  <p class="lead">从安装到进阶——十二篇教程覆盖 Nanuk 的日常使用。所有内容与开源仓库同步维护。</p>
</section>

<DocLayout active="index">
    <div class="grp-block">
      <h2>入门 · START</h2>
      <div class="grp-cards">
      <router-link class="doc-card" to="/docs/quickstart"><span class="no">01</span><b>快速开始</b><span>下载安装包或源码构建，nanuk init 三步完成配置，跑通第一个任务。</span></router-link>
      <router-link class="doc-card" to="/docs/forms"><span class="no">02</span><b>四种形态</b><span>桌面壳 / serve / TUI / CLI——同一内核随场景切换。</span></router-link>
      <router-link class="doc-card" to="/docs/sessions"><span class="no">03</span><b>会话管理</b><span>新建切换、重命名导出、归档零删除，WAL 存史不丢数据。</span></router-link>
      </div>
    </div>
    <div class="grp-block">
      <h2>接入 · CONNECT</h2>
      <div class="grp-cards">
      <router-link class="doc-card" to="/docs/models"><span class="no">04</span><b>模型接入</b><span>11 家厂商预设 + OpenAI 兼容端点。</span></router-link>
      <router-link class="doc-card" to="/docs/mcp-skills"><span class="no">05</span><b>扩展能力</b><span>MCP 挂载 + 技能市场一键安装。</span></router-link>
      <router-link class="doc-card" to="/docs/plugin-market"><span class="no">06</span><b>插件市场</b><span>社区插件官方货架：PR 审核上架，zip 一键安装。</span></router-link>
      </div>
    </div>
    <div class="grp-block">
      <h2>进阶 · ADVANCED</h2>
      <div class="grp-cards">
      <router-link class="doc-card" to="/docs/memory-cron"><span class="no">07</span><b>记忆定时</b><span>长期记忆随项目沉淀，cron 任务常驻执行并通知回执。</span></router-link>
      <router-link class="doc-card" to="/docs/usage-security"><span class="no">08</span><b>用量安全</b><span>token 按月归档可回溯；数据不出 ~/.nanuk。</span></router-link>
      <router-link class="doc-card" to="/docs/compact"><span class="no">09</span><b>会话压缩</b><span>撞窗前自动摘要，实测 47,826 → 516 tokens（-98.9%）。</span></router-link>
      <router-link class="doc-card" to="/docs/agent-md"><span class="no">10</span><b>全局提示</b><span>AGENT.md 基准提示词，在线编辑保存即热生效。</span></router-link>
      </div>
    </div>
    <div class="grp-block">
      <h2>参考 · REFERENCE</h2>
      <div class="grp-cards">
      <router-link class="doc-card" to="/docs/cli-reference"><span class="no">11</span><b>命令参考</b><span>全部参数与子命令，四形态共用一个服务。</span></router-link>
      <router-link class="doc-card" to="/docs/config"><span class="no">12</span><b>配置文件</b><span>~/.nanuk/config.json 核心键位逐条说明。</span></router-link>
      <router-link class="doc-card" to="/docs/faq"><span class="no">13</span><b>常见问题</b><span>平台、更新、密钥安全、端口、迁移——十条高频解答。</span></router-link>
      </div>
    </div>
    <p class="same-note">版本演进与发布记录见左侧「更新日志」时间线。</p>

    <template #foot>
      <span>© 2026 Nanuk Authors · Apache-2.0</span>
      <span><router-link to="/">首页</router-link> · <a href="https://github.com/lunar-landing/nanuk" target="_blank" rel="noopener">GitHub</a> · <a href="https://gitee.com/lunarlanding/nanuk" target="_blank" rel="noopener">Gitee</a></span>
    </template>
</DocLayout>
</div>
</template>

<script setup>
import DocLayout from '../../components/DocLayout.vue'
</script>
