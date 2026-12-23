<script setup>
import BearArt from '../../components/BearArt.vue'
import DocLayout from '../../components/DocLayout.vue'
</script>

<template>
  <DocLayout active="forms">
    <section>
    <div class="warm-banner"><small>使用文档　/　开始使用</small><h1 class="doc-title">启动方式</h1><BearArt /></div>
  <p class="doc-lead">比较桌面端、浏览器和两种终端模式，找到适合你的启动命令。</p>

  <div class="doc">
    <h2 class="doc-h2">Desktop · 桌面端</h2>
    <p>在 Windows 上下载安装包，完成安装后从开始菜单打开 Nanuk。适合需要查看项目文件、预览结果和接收任务通知的用户。</p>
    <p><a href="https://github.com/lunar-landing/nanuk/releases/latest">下载 Windows 桌面端 →</a></p>

    <h2 class="doc-h2">Web · serve 常驻</h2>
    <p>在项目目录中运行下方命令，再用浏览器打开终端显示的地址。</p>
    <pre class="code"><span class="p">$</span> nanuk serve --port 9090        <span style="color:var(--text-3)"># 默认仅绑定 127.0.0.1</span>
<span class="p">$</span> nanuk serve --lan              <span class="p" style="color:var(--brand)"># 显式开放局域网访问</span></pre>
    <div class="tip"><b>安全默认</b>：不加 <code>--lan</code> 时只有本机能访问。TUI / CLI 启动时会自动拉起 serve，无需手动管理进程。</div>

    <h2 class="doc-h2">TUI · 终端</h2>
    <p>服务器与 SSH 场景的完整交互，纯键盘操作：</p>
    <pre class="code"><span class="p">$</span> nanuk --tui</pre>
    <p>适合通过键盘操作或在 SSH 会话中使用。命令在哪台机器运行，就使用哪台机器的本地配置。</p>

    <h2 class="doc-h2">CLI · 命令行对话</h2>
    <p>运行以下命令进入交互式命令行：</p>
    <pre class="code"><span class="p">$</span> nanuk --cli</pre>

    <h2 class="doc-h2">对比四种启动方式</h2>
    <p>连接同一本地服务的客户端可以继续已有会话。切换到另一台电脑时，数据不会自动同步。</p>
    <table>
      <tr><th>使用方式</th><th>启动</th><th>适用</th></tr>
      <tr><td><b>Desktop</b></td><td><code>Nanuk.exe</code></td><td>日常图形界面 · 离线可用 · 伙伴/通知</td></tr>
      <tr><td><b>Web</b></td><td><code>nanuk serve</code></td><td>浏览器访问 · 常驻自动化</td></tr>
      <tr><td><b>TUI</b></td><td><code>nanuk --tui</code></td><td>SSH / 服务器 · 纯键盘</td></tr>
      <tr><td><b>CLI</b></td><td><code>nanuk --cli</code></td><td>脚本 / 管道 / CI</td></tr>
    </table>
  </div>

</section>
    <template #foot>
      <span>© 2026 Nanuk Authors · Apache-2.0</span>
  <span><router-link to="/">首页</router-link> · <router-link to="/docs">文档中心</router-link> · <a href="https://github.com/lunar-landing/nanuk/issues" target="_blank" rel="noopener">反馈问题</a></span>
    </template>
</DocLayout>
</template>
