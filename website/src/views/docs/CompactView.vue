<script setup>
import DocLayout from '../../components/DocLayout.vue'
</script>

<template>
  <DocLayout active="compact">
    <section>
    <span class="pill">08 · COMPACTION</span>
  <h1 class="doc-title">会话压缩</h1>
  <p class="doc-lead">长会话撞上下文窗口之前，Nanuk 自动把较早内容压成结构化摘要——真 LLM 实测一条 47,826 tokens 的会话压到 516 tokens（<strong>-98.9%</strong>）。</p>
  <p class="doc-meta">约 5 分钟 · 适用于 v0.2.0 · 全程自动，无需手动干预</p>

  <div class="doc">
    <h2 class="doc-h2">1 · 什么时候触发</h2>
    <p>压缩预算<strong>跟随模型窗口</strong>：窗口 ÷ 2（16k ~ 120k 钳制，模型未配置窗口时按 128k 估算）。当会话的真实 token 读数 <strong>≥ 模型窗口 − 保留区</strong>（保留区默认 16,384）时，立即开始压缩。</p>
    <p>还有一道<strong>反应式兜底</strong>：万一仍收到 API 的上下文超限报错，按关键词判定后自动再压一次，然后重试本轮请求。</p>

    <h2 class="doc-h2">2 · 压什么，保什么</h2>
    <p>压缩采用<strong>切点摘要</strong>：较早的消息交给模型压成一份结构化摘要，最近的内容原文保留：</p>
    <ul>
      <li><strong>摘要六节</strong>：目标 / 已完成 / 进行中 / 关键决策 / 下一步 / 关键上下文——文件路径、函数名、数值、报错原文<strong>逐字保留</strong>。</li>
      <li><strong>最近原文不动</strong>：默认保留最近 20,000 tokens 的原始消息，当前工作上下文零损耗。</li>
      <li><strong>工具配对不破</strong>：切点永不落在工具消息上——工具调用与结果永远成对保留，不会触发 API 协议错误。</li>
      <li><strong>坏摘要拒收</strong>：摘要调用自身报错或超长时拒绝采用，宁可多压一次也不让坏摘要进上下文。</li>
      <li><strong>自身不超窗</strong>：送入摘要的消息每条截 1600 字符，防止压缩调用自己把窗口撑爆。</li>
    </ul>

    <h2 class="doc-h2">3 · 记忆侧的高水位压缩（v2）</h2>
    <p>持久化记忆侧还有一道<strong>滞回压缩</strong>，v0.2.0 起改为<strong>一次性摘要</strong>：真实 token 读数超过压缩预算的<strong>触发线</strong>（默认 80%，设置里可调 50~95%）时，把较早历史整段压成一段 ≤300 字的连贯概述，固定保留最近 4 条原文不动。概述覆盖用户意图、关键产出、重要数值与决策（逐字保留）、已放弃方案与未完成事项。</p>
    <ul>
      <li><strong>碎渣不压</strong>：可压段过小时不调摘要，消灭空转压缩。</li>
      <li><strong>坏摘要拒收</strong>：摘要为空或超长时拒绝采用，失败即停走滑窗兜底。</li>
      <li><strong>自身不超窗</strong>：送入摘要的消息每条截 1600 字符，防止压缩调用自己把窗口撑爆。</li>
      <li><strong>反应式兜底</strong>：模型报上下文超限时，自动压缩后重试本轮请求一次。</li>
    </ul>
    <p>也可以<strong>手动压缩</strong>：占用条上随时点「手动压缩」立即整理历史（生成中拒绝）；「压缩详情」弹层回看每段摘要的时间、覆盖条数与 token 前后对比。</p>

    <h2 class="doc-h2">4 · 配置</h2>
    <p>config.json 中主要键位（默认全开，不需要动）：</p>
    <pre class="code">"compactEnabled": true,            // 切点压缩总开关
"compactReserveTokens": 16384,     // 切点压缩触发保留区
"compactKeepRecentTokens": 20000,  // 切点压缩保留的近期原文
"summaryCompressionEnabled": true, // 滞回摘要压缩总开关（false = 超预算仅滑窗硬截）
"compactTriggerPct": 80,           // 滞回压缩触发线（预算百分比，50~95）
"compactBudgetClamp": 500000,      // 滞回压缩预算缺省值（maxContextTokens 未设时生效）
"maxContextTokens": null           // 压缩预算显式覆盖（4k~2M 钳制）</pre>
    <p>全部键位见<a href="/docs/config">配置文件</a>；设置页「系统 → 历史压缩」可改开关 / 预算 / 触发线，即改即存热生效。</p>

    <h2 class="doc-h2">5 · 界面反馈</h2>
    <p>输入区的 <strong>ctx 横条</strong>实时显示当前占用与预算，<strong>触发线刻度</strong>即压缩发生点（默认 80%，随设置热随动）；点开可看<strong>构成占比</strong>——系统提示词 / 工具 / 技能 / 消息四类各占多少，以及<strong>压缩详情</strong>（摘要时间线 / 覆盖条数 / token 对比）。压缩发生时输入框即时反映状态；每次压缩、每条工具结果截断都<strong>计入用量账本</strong>，可回溯。</p>
    <div class="tip"><b>什么时候需要关心压缩？</b>通常不需要——它默认开启、自动进行。只有当你发现长任务里模型「忘了」很早的细节时，才需要意识到那是摘要换来的空间。</div>
  </div>

  <div class="pager">
    <a href="/docs/usage-security"><span class="dir">← 上一篇</span>用量安全</a>
    <a class="next" href="/docs/agent-md"><span class="dir">下一篇 →</span>全局提示</a>
  </div>
</section>
    <template #foot>
      <span>© 2026 Nanuk Authors · Apache-2.0</span>
  <span><a href="/">首页</a> · <a href="/">文档中心</a> · <a href="https://github.com/lunar-landing/nanuk/issues" target="_blank" rel="noopener">反馈问题</a></span>
    </template>
</DocLayout>
</template>
