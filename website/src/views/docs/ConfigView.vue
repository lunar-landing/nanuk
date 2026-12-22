<script setup>
import DocLayout from '../../components/DocLayout.vue'
</script>

<template>
  <DocLayout active="config">
    <section>
    <span class="pill">11 · CONFIG</span>
  <h1 class="doc-title">配置文件</h1>
  <p class="doc-lead">全部配置集中在 <code>~/.nanuk/config.json</code>——模型、扩展、压缩、工具帽、宠物，一个文件管完。设置页改的就是它。</p>
  <p class="doc-meta">适用于 v0.1.0 · 键名 camelCase · 缺省值自动补全</p>

  <div class="doc">
    <h2 class="doc-h2">1 · 文件在哪</h2>
    <ul>
      <li>路径：<code>~/.nanuk/config.json</code>；文件缺失时按空配置启动，不报错，缺省值自动兜底。</li>
      <li>旧版迁移：<code>~/.qualia/qualia-code.json</code>（更早还有 <code>~/.nanook</code>）自动迁入，配置类旧值优先。</li>
      <li>任意字符串值支持 <code>${ENV_VAR}</code> 环境变量展开——例如把 Key 放环境变量里再引用。</li>
    </ul>

    <h2 class="doc-h2">2 · 模型（models）</h2>
    <table>
      <tr><th>键</th><th>说明</th></tr>
      <tr><td><code>defaultModel</code></td><td>当前使用的模型名（对应 models[].name）</td></tr>
      <tr><td><code>models[].name</code></td><td>显示名</td></tr>
      <tr><td><code>models[].provider</code></td><td>厂商（11 家预设 + OpenAI 兼容端点）</td></tr>
      <tr><td><code>models[].type</code></td><td>计费类型：pay-as-you-go / token-plan / coding-plan / free / enterprise</td></tr>
      <tr><td><code>models[].apiKey</code></td><td>密钥——存盘时 DPAPI 静态加密（<code>dpapi:</code> 前缀），不落盘明文</td></tr>
      <tr><td><code>models[].baseUrl</code></td><td>可选，OpenAI 兼容端点覆盖</td></tr>
      <tr><td><code>models[].contextWindow</code></td><td>可选，上下文窗口 tokens；填了「用量」页按此窗口与价格估算成本，也作为压缩触发基数</td></tr>
      <tr><td><code>models[].pricePerMtok</code></td><td>可选，每百万 tokens 单价；填了用量页才显示花费估算</td></tr>
    </table>

    <h2 class="doc-h2">3 · 扩展（mcpServers / 开关）</h2>
    <table>
      <tr><th>键</th><th>说明</th></tr>
      <tr><td><code>mcpServers[]</code></td><td>MCP 服务：name / transport（streamable-http · http-sse · stdio）/ url / headers（值同样 DPAPI 加密）/ enabled</td></tr>
      <tr><td><code>disabledSkills[]</code></td><td>停用的技能名清单</td></tr>
      <tr><td><code>disabledTools[]</code></td><td>停用的工具名清单</td></tr>
    </table>

    <h2 class="doc-h2">4 · 运行与压缩（高级）</h2>
    <table>
      <tr><th>键</th><th>缺省</th><th>说明</th></tr>
      <tr><td><code>maxIterations</code></td><td>100</td><td>ReAct 循环单轮最大迭代数</td></tr>
      <tr><td><code>compactEnabled</code></td><td>true</td><td>会话切点压缩总开关（详见<a href="/docs/compact">会话压缩</a>）</td></tr>
      <tr><td><code>compactReserveTokens</code></td><td>16384</td><td>切点压缩触发保留区：真实读数 &gt; 窗口 − 此值时压缩，调它=调触发点</td></tr>
      <tr><td><code>compactKeepRecentTokens</code></td><td>20000</td><td>切点压缩保留最近的原文 tokens，近期细节零丢失</td></tr>
      <tr><td><code>summaryCompressionEnabled</code></td><td>true</td><td>记忆侧滞回摘要压缩总开关（false = 超预算仅滑窗兜底硬截）</td></tr>
      <tr><td><code>compactTriggerPct</code></td><td>80</td><td>滞回压缩触发线：压缩预算的百分比（50~95 钳制）</td></tr>
      <tr><td><code>compactBudgetClamp</code></td><td>500000</td><td>滞回压缩预算缺省值（16k~2M 钳制），maxContextTokens 未设时生效</td></tr>
      <tr><td><code>maxContextTokens</code></td><td>500k</td><td>压缩预算显式覆盖（tokens，4k~2M 钳制）；v0.2.0 起不再按模型窗口自动派生，未设时直接用 compactBudgetClamp</td></tr>
      <tr><td><code>toolResultMaxLines</code></td><td>2000</td><td>工具结果行数帽（0 = 关）</td></tr>
      <tr><td><code>toolResultMaxBytes</code></td><td>51200</td><td>工具结果字节帽 50KB（0 = 关）</td></tr>
      <tr><td><code>historyNativePairs</code></td><td>true</td><td>历史原生消息对回喂（false = 旧旁白形态）</td></tr>
    </table>

    <h2 class="doc-h2">5 · 桌面（pet）</h2>
    <table>
      <tr><th>键</th><th>缺省</th><th>说明</th></tr>
      <tr><td><code>pet.enabled</code></td><td>true</td><td>宠物窗显隐总开关</td></tr>
      <tr><td><code>pet.size</code></td><td>medium</td><td>尺寸档：small / medium / large</td></tr>
      <tr><td><code>pet.opacity</code></td><td>1.0</td><td>窗口不透明度（0.4 ~ 1.0）</td></tr>
      <tr><td><code>pet.bubble</code></td><td>true</td><td>顶部任务气泡</td></tr>
      <tr><td><code>pet.character</code></td><td>niumou</td><td>形象：niumou 牛哞 / bear 经典白熊</td></tr>
    </table>

    <h2 class="doc-h2">6 · 怎么改</h2>
    <p>日常项走<strong>设置页</strong>（模型 / MCP / 技能与工具开关 / 宠物 / AGENT.md），保存即生效。高级项（压缩、双帽、maxIterations）可直接编辑本文件——<strong>重启 nanuk 后按新值生效</strong>。设置页也有配置文件直达入口（查看 / 打开 / 在资源管理器中显示）。</p>

    <h2 class="doc-h2">7 · 数据目录地图</h2>
    <p><code>~/.nanuk</code> 里除了 config.json 还有这些，各管一摊：</p>
    <table>
      <tr><th>条目</th><th>内容</th></tr>
      <tr><td><code>AGENT.md</code></td><td>全局基准提示词（见<a href="/docs/agent-md">全局提示</a>）</td></tr>
      <tr><td><code>desktop.json</code></td><td>桌面壳自身配置</td></tr>
      <tr><td><code>memories.json</code> / <code>schedules.json</code></td><td>长期记忆 / 定时任务</td></tr>
      <tr><td><code>workspaces.json</code></td><td>项目（工作区）历史与归档标记</td></tr>
      <tr><td><code>sessions/</code></td><td>会话 WAL 存史</td></tr>
      <tr><td><code>skills/</code> / <code>materials/</code></td><td>技能 / 资料库</td></tr>
      <tr><td><code>usage/</code></td><td>用量账本（按月 jsonl）</td></tr>
      <tr><td><code>tui-history.txt</code></td><td>TUI 输入历史</td></tr>
    </table>
  </div>

  <div class="pager">
    <a href="/docs/cli-reference"><span class="dir">← 上一篇</span>命令参考</a>
    <a class="next" href="/docs/faq"><span class="dir">下一篇 →</span>常见问题</a>
  </div>
</section>
    <template #foot>
      <span>© 2026 Nanuk Authors · Apache-2.0</span>
  <span><a href="/">首页</a> · <a href="/">文档中心</a> · <a href="https://github.com/lunar-landing/nanuk/issues" target="_blank" rel="noopener">反馈问题</a></span>
    </template>
</DocLayout>
</template>
