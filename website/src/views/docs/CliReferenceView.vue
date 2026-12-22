<script setup>
import DocLayout from '../../components/DocLayout.vue'
</script>

<template>
  <DocLayout active="cli-reference">
    <section>
    <span class="pill">10 · CLI</span>
  <h1 class="doc-title">命令参考</h1>
  <p class="doc-lead">nanuk 是单二进制——一个命令覆盖全部形态：常驻服务、终端界面、脚本管道都在同一个可执行文件里。</p>
  <p class="doc-meta">适用于 v0.1.0 · 以 <code>nanuk --help</code> 查看同款信息</p>

  <div class="doc">
    <h2 class="doc-h2">1 · 全局参数</h2>
    <table>
      <tr><th>参数</th><th>说明</th></tr>
      <tr><td><code>-w, --workspace &lt;路径&gt;</code></td><td>工作区路径；CLI 模式默认当前目录，serve 模式默认复用最近打开的工作区</td></tr>
      <tr><td><code>-p, --port &lt;端口&gt;</code></td><td>服务端口，默认 9090</td></tr>
      <tr><td><code>--cli</code></td><td>CLI 交互模式（默认 serve 模式）</td></tr>
      <tr><td><code>--tui</code></td><td>TUI 终端交互模式（默认 serve 模式）</td></tr>
      <tr><td><code>--lan</code></td><td>开放局域网访问（默认仅绑定 127.0.0.1 本机回环）</td></tr>
    </table>

    <h2 class="doc-h2">2 · 子命令</h2>
    <table>
      <tr><th>命令</th><th>说明</th></tr>
      <tr><td><code>nanuk serve</code></td><td>启动常驻服务：REST/SSE API + 页面 + 定时任务调度；可选 <code>-w / -p / --lan</code>（<code>web</code> 为兼容别名）</td></tr>
      <tr><td><code>nanuk init</code></td><td>交互式初始化向导：选厂商 → 填 API Key → 定模型</td></tr>
      <tr><td><code>nanuk desktop</code></td><td>桌面形态说明——桌面壳是独立安装包（<code>nanuk-desktop</code>），不随核心二进制分发</td></tr>
    </table>

    <h2 class="doc-h2">3 · 四种形态启动矩阵</h2>
    <table>
      <tr><th>形态</th><th>启动方式</th><th>入口</th></tr>
      <tr><td>Web</td><td><code>nanuk serve -p 9090</code></td><td>浏览器打开 <code>localhost:9090</code></td></tr>
      <tr><td>TUI</td><td><code>nanuk --tui -w &lt;路径&gt;</code></td><td>终端交互界面</td></tr>
      <tr><td>CLI</td><td><code>nanuk --cli -w &lt;路径&gt;</code></td><td>终端对话 / 脚本管道</td></tr>
      <tr><td>Desktop</td><td>安装包（仅 Windows）</td><td>双击 <code>Nanuk.exe</code>，独立窗口壳</td></tr>
    </table>

    <h2 class="doc-h2">4 · 自动拉起：四形态共用一个服务</h2>
    <p><code>--tui</code> / <code>--cli</code> 启动时先<strong>探活</strong> <code>localhost:{port}/api/config/model</code>（3 秒超时）：已有常驻服务就直接复用；没有则以<strong>分离进程</strong>自动启动 <code>nanuk serve</code>（同端口，输出追加到 <code>serve.log</code>）。四种形态连的是同一个服务——会话、配置、定时任务完全共享。</p>
    <pre class="code"><span class="p">$</span> nanuk init                      <span class="c"># 首次配置：选厂商 → 填 Key → 定模型</span>
<span class="p">$</span> nanuk serve -w D:\proj -p 9090  <span class="c"># 常驻服务 + 定时任务调度</span>
<span class="p">$</span> nanuk --tui -w D:\proj          <span class="c"># 终端 TUI（自动复用/拉起服务）</span>
<span class="p">$</span> nanuk --cli -w D:\proj          <span class="c"># CLI 模式</span></pre>
    <div class="tip"><b>安全默认</b>：服务只绑定 <code>127.0.0.1</code>；需要局域网访问时加 <code>--lan</code> 显式开放，建议只在可信网络使用。</div>
  </div>

  <div class="pager">
    <a href="/docs/agent-md"><span class="dir">← 上一篇</span>全局提示</a>
    <a class="next" href="/docs/config"><span class="dir">下一篇 →</span>配置文件</a>
  </div>
</section>
    <template #foot>
      <span>© 2026 Nanuk Authors · Apache-2.0</span>
  <span><a href="/">首页</a> · <a href="/">文档中心</a> · <a href="https://github.com/lunar-landing/nanuk/issues" target="_blank" rel="noopener">反馈问题</a></span>
    </template>
</DocLayout>
</template>
