<script setup>
import DocLayout from '../../components/DocLayout.vue'
</script>

<template>
  <DocLayout active="mcp-skills">
    <section>
    <span class="pill">05 · MCP &amp; SKILLS</span>
  <h1 class="doc-title">扩展能力</h1>
  <p class="doc-lead">七件内置工具之外的能力，都从这两条路生长：标准 MCP 协议挂载外部服务，技能市场一键安装社区配方。</p>
  <p class="doc-meta">约 5 分钟</p>

  <div class="doc">
    <h2 class="doc-h2">MCP：接入标准工具服务</h2>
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
    <div class="tip"><b>配置入口</b>：桌面壳 设置 → MCP；或直接编辑 <code>~/.nanuk/config.json</code>。</div>

    <h2 class="doc-h2">技能市场：一键安装社区配方</h2>
    <p>技能是比 MCP 更轻的扩展单元——一个带说明与脚本的目录。市场里浏览、搜索、<strong>一键安装</strong>，装完即成为智能体可调用的能力：</p>
    <pre class="code">桌面壳 → 设置 → 技能 → 技能市场 → 搜索 → 安装</pre>
    <ul>
      <li>技能存放在 <code>~/.nanuk/skills/</code>，卸载即删、无残留。</li>
      <li>支持单技能仓库与多技能仓库两种形态，zip 包亦可本地导入。</li>
      <li>装完在会话中直接说需求，智能体自动匹配技能执行。</li>
    </ul>

    <h2 class="doc-h2">七件内置工具打底</h2>
    <p>即使什么都不装，Nanuk 也自带：<strong>读文件、写文件、改文件、搜索、执行命令、抓网页</strong>等内置工具，覆盖编码任务主链路；MCP 与技能是锦上添花，不是必需品。</p>
    <div class="tip"><b>边界可配</b>：工具与 MCP 服务可在 设置 → 工具 里逐项启停；智能体迭代次数上限也可配置。</div>
  </div>

  <div class="pager">
    <a href="/docs/models"><span class="dir">← 上一篇</span>模型接入</a>
    <a class="next" href="/docs/memory-cron"><span class="dir">下一篇 →</span>记忆定时</a>
  </div>
</section>
    <template #foot>
      <span>© 2026 Nanuk Authors · Apache-2.0</span>
  <span><a href="/">首页</a> · <a href="/">文档中心</a> · <a href="https://github.com/lunar-landing/nanuk/issues" target="_blank" rel="noopener">反馈问题</a></span>
    </template>
</DocLayout>
</template>
