<script setup>
import DocLayout from '../../components/DocLayout.vue'
</script>

<template>
  <DocLayout active="usage-security">
    <section>
    <span class="pill">07 · USAGE &amp; SECURITY</span>
  <h1 class="doc-title">用量安全</h1>
  <p class="doc-lead">token 花在哪、上下文怎么瘦、数据锁在哪——三件事都说清楚。</p>
  <p class="doc-meta">约 5 分钟</p>

  <div class="doc">
    <h2 class="doc-h2">用量账本</h2>
    <p>每回合收尾落一条用量记录到 <code>~/.nanuk/usage/usage-YYYYMM.jsonl</code>（本地文件，不上传）：prompt / cached / completion tokens、耗时、会话 ID。明细不含消息内容——隐私边界清晰。</p>
    <ul>
      <li>监控页按 <strong>日 / 周 / 月 / 年</strong> 四档粒度聚合，含趋势与构成占比。</li>
      <li>历史会话自动<strong>回补记账</strong>（去重防重，重启幂等）——装包前的旧会话也能点亮账本。</li>
      <li>未知模型记录为 <code>history</code>。</li>
    </ul>

    <h2 class="doc-h2">上下文自动压缩</h2>
    <p>每个模型有自己的上下文预算，nanuk <strong>按当前模型推导阈值</strong>，逼近上限自动压缩历史。压缩是显式动作：</p>
    <ul>
      <li><strong>保留关键结论与未完成任务</strong>，扔掉的只有可再生的中间过程。</li>
      <li>压缩全程 <strong>SSE 实时可见</strong>，不是黑盒截断。</li>
      <li>压缩输入框下的 ctx 条实时反映当前占用与触发线。</li>
    </ul>
    <p>实测：一次真实会话压缩把上下文从 <strong>47,826 tok 压到 516 tok（-98.9%）</strong>，任务继续、不断线。</p>

    <h2 class="doc-h2">数据安全</h2>
    <table>
      <tr><th>维度</th><th>Nanuk 的做法</th></tr>
      <tr><td>数据驻留</td><td>全部在 <code>~/.nanuk</code>，无云端工作区，卸载重装数据仍在</td></tr>
      <tr><td>API Key</td><td>DPAPI 静态加密（绑定当前用户），密钥不落盘；拷走配置文件也解不开</td></tr>
      <tr><td>MCP headers</td><td>敏感值同样 DPAPI 加密</td></tr>
      <tr><td>网络边界</td><td>serve 默认仅绑定 127.0.0.1，局域网需显式 --lan</td></tr>
      <tr><td>遥测</td><td>无。不上报任何使用数据</td></tr>
      <tr><td>备份</td><td>整目录即全部——拷走 ~/.nanuk 等于拷走所有会话与记忆</td></tr>
    </table>
    <div class="tip"><b>一句话</b>：你的代码、会话、记忆、账本，从头到尾只存在于你自己的机器上。</div>
  </div>

  <div class="pager">
    <a href="/docs/memory-cron"><span class="dir">← 上一篇</span>记忆定时</a>
    <a class="next" href="/docs/compact"><span class="dir">下一篇 →</span>会话压缩</a>
  </div>
</section>
    <template #foot>
      <span>© 2026 Nanuk Authors · Apache-2.0</span>
  <span><a href="/">首页</a> · <a href="/">文档中心</a> · <a href="https://github.com/lunar-landing/nanuk/issues" target="_blank" rel="noopener">反馈问题</a></span>
    </template>
</DocLayout>
</template>
