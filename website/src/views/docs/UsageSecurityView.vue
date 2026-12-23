<script setup>
import BearArt from '../../components/BearArt.vue'
import DocLayout from '../../components/DocLayout.vue'
</script>

<template>
  <DocLayout active="usage-security">
    <section>
    <div class="warm-banner"><small>使用文档　/　日常使用</small><h1 class="doc-title">用量隐私</h1><BearArt /></div>
  <p class="doc-lead">查看模型用量，了解本机保存的数据和发送给模型的内容。</p>

  <div class="doc">
    <h2 class="doc-h2">查看用量明细</h2>
    <p>打开监控页，选择时间范围，查看输入、缓存命中和输出分别消耗了多少 token。每轮记录还包括耗时和会话 ID，保存在 <code>~/.nanuk/usage/usage-YYYYMM.jsonl</code>。</p>
    <ul>
      <li>监控页按 <strong>日 / 周 / 月 / 年</strong> 四档粒度聚合，含趋势与构成占比。</li>
      <li>历史会话自动<strong>回补记账</strong>（去重防重，重启幂等）——装包前的旧会话也能点亮账本。</li>
      <li>未知模型记录为 <code>history</code>。</li>
    </ul>

    <h2 class="doc-h2">查看上下文占用</h2>
    <p>输入框下方的 ctx 进度条显示当前对话占用的上下文和压缩阈值。接近上限时，Nanuk 会把较早的消息整理成摘要。详见<router-link to="/docs/compact">压缩长会话</router-link>。</p>
<h2 class="doc-h2">本地数据与外部请求</h2>
    <table>
      <tr><th>维度</th><th>Nanuk 的做法</th></tr>
      <tr><td>数据驻留</td><td>配置与会话保存在 <code>~/.nanuk</code>。使用远程模型时，请求中的消息、上下文和相关工具结果会发送给所选服务商。</td></tr>
      <tr><td>API Key</td><td>DPAPI 静态加密（绑定当前用户），密钥不落盘；拷走配置文件也解不开</td></tr>
      <tr><td>MCP headers</td><td>敏感值同样 DPAPI 加密</td></tr>
      <tr><td>网络边界</td><td>serve 默认仅绑定 127.0.0.1，局域网需显式 --lan</td></tr>
      <tr><td>遥测</td><td>无。不上报任何使用数据</td></tr>
      <tr><td>备份</td><td>整目录即全部——拷走 ~/.nanuk 等于拷走所有会话与记忆</td></tr>
    </table>
    <div class="tip"><b>一句话</b>：你的代码、会话、记忆、账本，从头到尾只存在于你自己的机器上。</div>
  </div>

</section>
    <template #foot>
      <span>© 2026 Nanuk Authors · Apache-2.0</span>
  <span><router-link to="/">首页</router-link> · <router-link to="/docs">文档中心</router-link> · <a href="https://github.com/lunar-landing/nanuk/issues" target="_blank" rel="noopener">反馈问题</a></span>
    </template>
</DocLayout>
</template>
