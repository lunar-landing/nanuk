<script setup>
import DocLayout from '../../components/DocLayout.vue'
</script>

<template>
  <DocLayout active="faq">
    <section>
    <span class="pill">12 · FAQ</span>
  <h1 class="doc-title">常见问题</h1>
  <p class="doc-lead">安装、更新、安全、数据——被问得最多的十个问题，答案全部对应真实行为。</p>

  <div class="doc">
    <h3 class="doc-h3">有 macOS / Linux 桌面版吗？</h3>
    <p>桌面壳目前<strong>仅 Windows</strong>。macOS（Apple Silicon）和 Linux 提供<strong>核心二进制</strong>（约 5MB 单文件），可以完整跑 serve / TUI / CLI 三种形态，从 <a href="https://github.com/lunar-landing/nanuk/releases/latest" target="_blank" rel="noopener">Releases</a> 下载。macOS / Linux 桌面壳在路线图上。</p>

    <h3 class="doc-h3">怎么更新？</h3>
    <p>Windows 桌面壳<strong>启动时自动检查更新</strong>：更新包带 ed25519 签名验证，从 GitHub 发行版下载，弹窗一键升级。核心二进制用户到 Releases 页重新下载，或源码 <code>git pull &amp;&amp; cargo build --release</code>。历史版本见<a href="/docs/changelog">更新日志</a>。</p>

    <h3 class="doc-h3">我的数据都在哪？</h3>
    <p>全部在本机 <code>~/.nanuk</code>：配置（config.json）、会话（sessions）、技能（skills）、资料（materials）、用量账本（usage）。没有云端工作区——<strong>拷走这个目录就是完整备份</strong>，卸载重装数据仍在。</p>

    <h3 class="doc-h3">API Key 存得安全吗？</h3>
    <p>模型 API Key 与 MCP headers <strong>静态加密存储</strong>（Windows DPAPI）：存盘带 <code>dpapi:</code> 前缀，密文绑定当前 Windows 用户——<strong>拷到别的机器或别的账户解不开</strong>，加密密钥本身不落盘。明文写入也向后兼容可读。</p>

    <h3 class="doc-h3">换电脑怎么迁移？</h3>
    <p>拷贝 <code>~/.nanuk</code> 到新机即可。注意加密字段绑原机器用户——换机后在设置里<strong>重新填写一次 API Key</strong>，其余配置、会话、技能、账本原样可用。</p>

    <h3 class="doc-h3">端口被占用怎么办？</h3>
    <p>serve / TUI / CLI 用 <code>-p</code> 换端口即可。桌面壳优先使用固定端口 7520，被占用时<strong>自动退到随机端口</strong>，不影响使用。</p>

    <h3 class="doc-h3">局域网里其他设备能访问吗？</h3>
    <p>默认<strong>只绑定 127.0.0.1</strong>，外部访问不了。需要局域网访问时加 <code>--lan</code> 显式开放——请只在可信网络中使用。</p>

    <h3 class="doc-h3">TUI / CLI 启动时为什么多等几秒？</h3>
    <p>它们会先探活本机服务：已有常驻 serve 就直接复用；没有则自动以分离进程拉起一个（日志追加到 <code>serve.log</code>）。多等的是这一下——之后四形态共用同一服务，反而更快。</p>

    <h3 class="doc-h3">模型的回答风格不对 / 自称不对，怎么改？</h3>
    <p>改全局基准提示词 <code>~/.nanuk/AGENT.md</code>：设置 → 系统 → 应用在线编辑，保存即热生效。详见<a href="/docs/agent-md">全局提示</a>。</p>

    <h3 class="doc-h3">会话会丢吗？</h3>
    <p>会话以 WAL 形式<strong>写盘即安全</strong>，进程被强杀也不丢已落盘历史；归档只是收起不是删除。唯一真正删除数据的是会话右键菜单里的「删除」。</p>
  </div>

  <div class="pager">
    <a href="/docs/config"><span class="dir">← 上一篇</span>配置文件</a>
    <a class="next" href="/docs/changelog"><span class="dir">下一篇 →</span>更新日志</a>
  </div>
</section>
    <template #foot>
      <span>© 2026 Nanuk Authors · Apache-2.0</span>
  <span><a href="/">首页</a> · <a href="/">文档中心</a> · <a href="https://github.com/lunar-landing/nanuk/issues" target="_blank" rel="noopener">反馈问题</a></span>
    </template>
</DocLayout>
</template>
