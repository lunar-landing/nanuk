<script setup>
import DocLayout from '../../components/DocLayout.vue'
</script>

<template>
  <DocLayout active="quickstart">
    <section>
    <span class="pill">01 · QUICKSTART</span>
  <h1 class="doc-title">快速开始</h1>
  <p class="doc-lead">两条路拿到 Nanuk：签名安装包双击即用，或从源码构建单二进制。配好模型，一分钟开干。</p>
  <p class="doc-meta">约 3 分钟 · 适用于 v0.1.0 · Windows / macOS / Linux（桌面壳仅 Windows）</p>

  <div class="doc">
    <h2 class="doc-h2">1 · 安装</h2>
    <p>推荐大多数用户走<strong>安装包</strong>路线——无需任何运行时：</p>
    <ul>
      <li><strong>Windows 签名安装包</strong>：从 <a href="https://github.com/lunar-landing/nanuk/releases/latest" target="_blank" rel="noopener">GitHub Releases</a> 下载 <code>Nanuk_0.1.0_x64-setup.exe</code>（12.1MB，ed25519 签名校验），双击安装。内置更新检查，发新版后启动时提示一键升级。</li>
      <li><strong>macOS / Linux 单二进制</strong>：Releases 页下载对应平台的 <code>nanuk</code> 压缩包（约 5MB），直接运行 serve / TUI / CLI——桌面壳目前仅 Windows。</li>
      <li><strong>源码构建</strong>：需要 Rust 稳定工具链：</li>
    </ul>
    <pre class="code"><span class="p">$</span> git clone https://github.com/lunar-landing/nanuk.git
<span class="p">$</span> cd nanuk && cargo build --release</pre>
    <p>产物为 <code>target/release/nanuk.exe</code>（约 12MB）单二进制——这就是全部，没有 JDK、没有 Node、没有任何运行时依赖。</p>

    <h2 class="doc-h2">2 · 初始化配置</h2>
    <p>首次运行交互式向导，<strong>三步完成</strong>：选厂商 → 填 API Key → 定模型。</p>
    <pre class="code"><span class="p">$</span> nanuk init</pre>
    <p>内置 <strong>11 家厂商预设</strong>：智谱、DashScope、OpenAI、DeepSeek、Claude、Moonshot（Kimi）、火山方舟（豆包）、SiliconFlow、Gemini、OpenRouter、Ollama 本地模型；清单外的任意 OpenAI 兼容端点也支持。API Key 存入本机后经 <strong>DPAPI 静态加密</strong>，密钥不落盘。</p>
    <div class="tip"><b>本地模型？</b>选 Ollama 预设即可对接本机模型——整条链路可以完全离线。</div>

    <h2 class="doc-h2">3 · 启动并跑通第一个任务</h2>
    <pre class="code"><span class="p">$</span> nanuk serve --port 9090</pre>
    <p>浏览器打开 <code>localhost:9090</code>，在输入台直接说任务：读代码、改文件、跑命令、抓网页都可以。也可以装桌面壳（双击 <code>Nanuk.exe</code>），或用 <code>--tui</code> / <code>--cli</code> 在终端里干活——四种形态共用同一份会话。</p>

    <h2 class="doc-h2">4 · 数据在哪</h2>
    <p>全部数据位于本机 <code>~/.nanuk</code>：config.json、sessions、skills、materials、usage 账本。没有云端工作区，卸载重装数据仍在。默认只绑定 <code>127.0.0.1</code>，需要局域网访问时用 <code>--lan</code> 显式开放。</p>
  </div>

  <div class="pager">
    <a href="/"><span class="dir">← 返回</span>文档中心</a>
    <a class="next" href="/docs/forms"><span class="dir">下一篇 →</span>四种形态</a>
  </div>
</section>
    <template #foot>
      <span>© 2026 Nanuk Authors · Apache-2.0</span>
  <span><a href="/">首页</a> · <a href="/">文档中心</a> · <a href="https://github.com/lunar-landing/nanuk/issues" target="_blank" rel="noopener">反馈问题</a></span>
    </template>
</DocLayout>
</template>
