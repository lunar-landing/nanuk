<script setup>
import BearArt from '../../components/BearArt.vue'
import DocLayout from '../../components/DocLayout.vue'
</script>

<template>
  <DocLayout active="compact">
    <section>
    <div class="warm-banner"><small>使用文档　/　日常使用</small><h1 class="doc-title">会话压缩</h1><BearArt /></div>
  <p class="doc-lead">查看上下文占用，手动生成摘要，或调整自动压缩条件。</p>

  <div class="doc">
    <h2 class="doc-h2">什么时候自动压缩</h2>
    <p>当对话占用接近模型的上下文上限时，Nanuk 会预留一部分空间供模型回复。达到「模型窗口减去预留空间」的阈值后，系统开始压缩较早的消息。</p>
    <p>如果模型仍返回上下文超限错误，Nanuk 会尝试再次压缩并重试本轮请求。</p>

    <h2 class="doc-h2">哪些内容会变成摘要</h2>
    <p>压缩采用<strong>切点摘要</strong>：较早的消息交给模型压成一份结构化摘要，最近的内容原文保留：</p>
    <ul>
      <li><strong>摘要六节</strong>：目标 / 已完成 / 进行中 / 关键决策 / 下一步 / 关键上下文——文件路径、函数名、数值、报错原文<strong>逐字保留</strong>。</li>
      <li><strong>最近原文不动</strong>：默认保留最近 20,000 tokens 的原始消息，当前工作上下文零损耗。</li>
      <li><strong>工具配对不破</strong>：切点永不落在工具消息上——工具调用与结果永远成对保留，不会触发 API 协议错误。</li>
      <li><strong>坏摘要拒收</strong>：摘要调用自身报错或超长时拒绝采用，宁可多压一次也不让坏摘要进上下文。</li>
      <li><strong>自身不超窗</strong>：送入摘要的消息每条截 1600 字符，防止压缩调用自己把窗口撑爆。</li>
    </ul>

    <h2 class="doc-h2">长期记忆如何整理</h2>
    <p>长期记忆使用单独的压缩阈值，默认是预算的 80%。触发后，最近 4 条消息保留原文，更早的记录整理成摘要。重要细节建议另存到项目文件中。</p>
    <ul>
      <li><strong>碎渣不压</strong>：可压段过小时不调摘要，消灭空转压缩。</li>
      <li><strong>坏摘要拒收</strong>：摘要为空或超长时拒绝采用，失败即停走滑窗兜底。</li>
      <li><strong>自身不超窗</strong>：送入摘要的消息每条截 1600 字符，防止压缩调用自己把窗口撑爆。</li>
      <li><strong>反应式兜底</strong>：模型报上下文超限时，自动压缩后重试本轮请求一次。</li>
    </ul>
    <p>也可以<strong>手动压缩</strong>：占用条上随时点「手动压缩」立即整理历史（生成中拒绝）；「压缩详情」弹层回看每段摘要的时间、覆盖条数与 token 前后对比。</p>

    <h2 class="doc-h2">调整压缩设置</h2>
    <p>config.json 中主要键位（默认全开，不需要动）：</p>
    <pre class="code">"compactEnabled": true,            // 切点压缩总开关
"compactReserveTokens": 16384,     // 切点压缩触发保留区
"compactKeepRecentTokens": 20000,  // 切点压缩保留的近期原文
"summaryCompressionEnabled": true, // 滞回摘要压缩总开关（false = 超预算仅滑窗硬截）
"compactTriggerPct": 80,           // 滞回压缩触发线（预算百分比，50~95）
"compactBudgetClamp": 500000,      // 滞回压缩预算缺省值（maxContextTokens 未设时生效）
"maxContextTokens": null           // 压缩预算显式覆盖（4k~2M 钳制）</pre>
    <p>全部键位见<router-link to="/docs/config">配置文件与数据目录</router-link>；设置页「系统 → 历史压缩」可改开关 / 预算 / 触发线，即改即存立即生效。</p>

    <h2 class="doc-h2">查看压缩进度和结果</h2>
    <p>输入区的 <strong>ctx 横条</strong>实时显示当前占用与预算，<strong>触发线刻度</strong>即压缩发生点（默认 80%，随设置热随动）；点开可看<strong>构成占比</strong>——系统提示词 / 工具 / 技能 / 消息四类各占多少，以及<strong>压缩详情</strong>（摘要时间线 / 覆盖条数 / token 对比）。压缩发生时输入框即时反映状态；每次压缩、每条工具结果截断都<strong>计入用量记录</strong>，可回溯。</p>
    <div class="tip"><b>什么时候需要关心压缩？</b>通常不需要——它默认开启、自动进行。只有当你发现长任务里模型「忘了」很早的细节时，才需要意识到那是摘要换来的空间。</div>
  </div>

</section>
    <template #foot>
      <span>© 2026 Nanuk Authors · Apache-2.0</span>
  <span><router-link to="/">首页</router-link> · <router-link to="/docs">文档中心</router-link> · <a href="https://github.com/lunar-landing/nanuk/issues" target="_blank" rel="noopener">反馈问题</a></span>
    </template>
</DocLayout>
</template>
