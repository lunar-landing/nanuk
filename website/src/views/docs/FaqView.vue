<script setup>
import BearArt from '../../components/BearArt.vue'
import DocLayout from '../../components/DocLayout.vue'
</script>

<template>
  <DocLayout active="faq">
    <section>
    <div class="warm-banner"><small>使用文档　/　参考排错</small><h1 class="doc-title">常见问题</h1><BearArt /></div>
  <p class="doc-lead">排查启动和端口问题，了解如何更新、备份和迁移数据。</p>

  <div class="doc">
    <h2 class="doc-h2">有 macOS / Linux 桌面版吗？</h2>
    <p>目前桌面安装包仅支持 Windows。macOS 和 Linux 用户可从发布页下载对应的命令行程序，再选择<router-link to="/docs/forms">浏览器或终端模式</router-link>。</p>

    <h2 class="doc-h2">怎么更新？</h2>
    <p>Windows 桌面端启动时会检查更新。使用命令行版本时，从 <a href="https://github.com/lunar-landing/nanuk/releases/latest">发布页</a>下载对应系统的新版本。升级前可先查看<router-link to="/docs/changelog">更新日志</router-link>。</p>

    <h2 class="doc-h2">我的数据都在哪？</h2>
    <p>配置、会话、技能、资料和用量记录保存在 <code>~/.nanuk</code>。备份前先退出客户端并停止本地服务，再复制该目录。项目源文件需要单独备份。</p>

    <h2 class="doc-h2">API Key 存得安全吗？</h2>
    <p>模型 API Key 与 MCP headers <strong>静态加密存储</strong>（Windows DPAPI）：存盘带 <code>dpapi:</code> 前缀，密文绑定当前 Windows 用户——<strong>拷到别的机器或别的账户解不开</strong>，加密密钥本身不落盘。明文写入也向后兼容可读。</p>

    <h2 class="doc-h2">换电脑怎么迁移？</h2>
    <p>在新设备上安装 Nanuk，关闭客户端后复制备份的 <code>~/.nanuk</code> 目录。重新填写密钥，再打开迁移后的项目并检查会话。</p>

    <h2 class="doc-h2">端口被占用怎么办？</h2>
    <p>serve / TUI / CLI 用 <code>-p</code> 换端口即可。桌面端优先使用固定端口 7520，被占用时<strong>自动退到随机端口</strong>，不影响使用。</p>

    <h2 class="doc-h2">局域网里其他设备能访问吗？</h2>
    <p>默认<strong>只绑定 127.0.0.1</strong>，外部访问不了。需要局域网访问时加 <code>--lan</code> 显式开放——请只在可信网络中使用。</p>

    <h2 class="doc-h2">TUI / CLI 启动时为什么多等几秒？</h2>
    <p>终端启动时会先检查本地服务。如果服务尚未运行，Nanuk 会先启动它，再连接会话。后续启动可以复用已有服务。</p>

    <h2 class="doc-h2">模型的回答风格不对 / 自称不对，怎么改？</h2>
    <p>改全局基准提示词 <code>~/.nanuk/AGENT.md</code>：设置 → 系统 → 应用在线编辑，保存即立即生效。详见<router-link to="/docs/agent-md">设置项目规则</router-link>。</p>

    <h2 class="doc-h2">会话会丢吗？</h2>
    <p>重启后请先确认当前工作区，再到「设置 → 数据 → 归档」检查是否误归档。已删除的会话无法通过取消归档找回。</p>
  </div>

</section>
    <template #foot>
      <span>© 2026 Nanuk Authors · Apache-2.0</span>
  <span><router-link to="/">首页</router-link> · <router-link to="/docs">文档中心</router-link> · <a href="https://github.com/lunar-landing/nanuk/issues" target="_blank" rel="noopener">反馈问题</a></span>
    </template>
</DocLayout>
</template>
