<script setup>
import BearArt from '../../components/BearArt.vue'
import DocLayout from '../../components/DocLayout.vue'
</script>

<template>
  <DocLayout active="mcp-skills">
    <section>
    <div class="warm-banner"><small>使用文档　/　扩展功能</small><h1 class="doc-title">工具技能</h1><BearArt /></div>
  <p class="doc-lead">用 MCP 接入外部工具，用技能复用常见任务的操作步骤。</p>

  <div class="doc">
    <h2 class="doc-h2">添加 MCP 服务</h2>
    <p>Nanuk 是标准 <strong>MCP（Model Context Protocol）客户端</strong>，支持 stdio 与 HTTP 两种传输。在 <code>~/.nanuk/config.json</code> 的 <code>mcpServers</code> 段挂载服务后，其工具会按需进入智能体的工具箱：</p>
    <pre class="code">"mcpServers": {
  "fetch": {
    "command": "uvx",
    "args": ["mcp-server-fetch"]
  },
  "search": {
    "type": "http",
    "url": "https://example.com/mcp",
    "headers": { "Authorization": "Bearer ${MY_TOKEN}" }
  }
}</pre>
    <ul>
      <li>工具<strong>按需编排</strong>：挂载不等于常驻调用，智能体按任务自动挑选。</li>
      <li>headers 中的敏感值同样经 <strong>DPAPI 加密</strong>存盘。</li>
      <li>连接失败不影响主流程——MCP 工具缺席时智能体回退内置工具。</li>
    </ul>
    <div class="tip"><b>配置入口</b>：桌面端 设置 → MCP；或直接编辑 <code>~/.nanuk/config.json</code>。</div>

    <h2 class="doc-h2">从技能市场安装技能</h2>
    <p>技能是比 MCP 更轻的扩展单元——一个带说明与脚本的目录。市场里浏览、搜索、<strong>一键安装</strong>，装完即成为智能体可调用的能力：</p>
    <pre class="code">桌面端 → 设置 → 技能 → 技能市场 → 搜索 → 安装</pre>
    <ul>
      <li>技能存放在 <code>~/.nanuk/skills/</code>，卸载即删、无残留。</li>
      <li>支持单技能仓库与多技能仓库两种使用方式，zip 包亦可本地导入。</li>
      <li>装完在会话中直接说需求，智能体自动匹配技能执行。</li>
    </ul>

    <h2 class="doc-h2">查看内置工具</h2>
    <p>即使什么都不装，Nanuk 也自带：<strong>读文件、写文件、改文件、搜索、执行命令、抓网页</strong>等内置工具，覆盖编码任务主链路；MCP 与技能是锦上添花，不是必需品。</p>
    <div class="tip"><b>边界可配</b>：工具与 MCP 服务可在 设置 → 工具 里逐项启停；智能体迭代次数上限也可配置。</div>
  </div>

</section>
    <template #foot>
      <span>© 2026 Nanuk Authors · Apache-2.0</span>
  <span><router-link to="/">首页</router-link> · <router-link to="/docs">文档中心</router-link> · <a href="https://github.com/lunar-landing/nanuk/issues" target="_blank" rel="noopener">反馈问题</a></span>
    </template>
</DocLayout>
</template>
