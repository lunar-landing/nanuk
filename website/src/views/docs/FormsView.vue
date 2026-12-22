<script setup>
import DocLayout from '../../components/DocLayout.vue'
</script>

<template>
  <DocLayout active="forms">
    <section>
    <span class="pill">02 · FORMS</span>
  <h1 class="doc-title">四种形态</h1>
  <p class="doc-lead">一个 Rust 内核，四种打开方式。会话、记忆、配置全在 <code>~/.nanuk</code>——换形态不断线。</p>
  <p class="doc-meta">约 4 分钟</p>

  <div class="doc">
    <h2 class="doc-h2">Desktop · 桌面壳</h2>
    <p>签名安装包内置的图形界面，<strong>前端资源全本地打包，离线可用</strong>。会话列表、文件签预览、面板浏览器、用量热力条一应俱全；桌面伙伴实时汇报任务进度，完成时桌面通知回执。</p>
    <pre class="code"><span class="p">❯</span> 安装 Nanuk_0.1.0_x64-setup.exe → 双击 Nanuk.exe</pre>

    <h2 class="doc-h2">Web · serve 常驻</h2>
    <p>REST/SSE 服务常驻本机，浏览器打开即用。适合把 nanuk 当<strong>团队/家庭服务器上的常驻助手</strong>。</p>
    <pre class="code"><span class="p">$</span> nanuk serve --port 9090        <span style="color:var(--text-3)"># 默认仅绑定 127.0.0.1</span>
<span class="p">$</span> nanuk serve --lan              <span class="p" style="color:var(--brand)"># 显式开放局域网访问</span></pre>
    <div class="tip"><b>安全默认</b>：不加 <code>--lan</code> 时只有本机能访问。TUI / CLI 启动时会自动拉起 serve，无需手动管理进程。</div>

    <h2 class="doc-h2">TUI · 终端</h2>
    <p>服务器与 SSH 场景的完整交互，纯键盘操作：</p>
    <pre class="code"><span class="p">$</span> nanuk --tui</pre>
    <p>与桌面/serve 共用同一份会话历史——公司桌面干到一半，回家 SSH 上去接着聊。</p>

    <h2 class="doc-h2">CLI · 管道</h2>
    <p>脚本化与可编程调用，退出码语义稳定：</p>
    <pre class="code"><span class="p">$</span> nanuk --cli</pre>

    <h2 class="doc-h2">切换即接力</h2>
    <p>四种形态读写同一份 <code>~/.nanuk</code> 数据。桌面开工 → 服务器 TUI 续 → 脚本 CLI 收尾，会话与记忆全程跟随。</p>
    <table>
      <tr><th>形态</th><th>启动</th><th>适用</th></tr>
      <tr><td><b>Desktop</b></td><td><code>Nanuk.exe</code></td><td>日常图形界面 · 离线可用 · 伙伴/通知</td></tr>
      <tr><td><b>Web</b></td><td><code>nanuk serve</code></td><td>浏览器访问 · 常驻自动化</td></tr>
      <tr><td><b>TUI</b></td><td><code>nanuk --tui</code></td><td>SSH / 服务器 · 纯键盘</td></tr>
      <tr><td><b>CLI</b></td><td><code>nanuk --cli</code></td><td>脚本 / 管道 / CI</td></tr>
    </table>
  </div>

  <div class="pager">
    <a href="/docs/quickstart"><span class="dir">← 上一篇</span>快速开始</a>
    <a class="next" href="/docs/models"><span class="dir">下一篇 →</span>模型接入</a>
  </div>
</section>
    <template #foot>
      <span>© 2026 Nanuk Authors · Apache-2.0</span>
  <span><a href="/">首页</a> · <a href="/">文档中心</a> · <a href="https://github.com/lunar-landing/nanuk/issues" target="_blank" rel="noopener">反馈问题</a></span>
    </template>
</DocLayout>
</template>
