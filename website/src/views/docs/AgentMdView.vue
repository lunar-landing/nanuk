<script setup>
import DocLayout from '../../components/DocLayout.vue'
</script>

<template>
  <DocLayout active="agent-md">
    <section>
    <span class="pill">09 · AGENT.MD</span>
  <h1 class="doc-title">全局提示</h1>
  <p class="doc-lead"><code>~/.nanuk/AGENT.md</code> 是模型的全局基准提示词——定义人格、语言与回答风格，一次撰写，所有工作区生效；项目级 <code>.nanuk/AGENT.md</code> 可按项目追加增量约定。</p>
  <p class="doc-meta">约 4 分钟 · 全局打底 + 项目追加分层叠加 · 保存即热生效</p>

  <div class="doc">
    <h2 class="doc-h2">1 · 它在哪，谁说了算</h2>
    <p>系统提示词的组装顺序：<strong>基准提示词 + 工作区锚点 +（有资料库时）资料库指引 + 长期记忆块</strong>。基准提示词按分层叠加取用（对齐 Claude Code 的记忆层级）：</p>
    <ul>
      <li><strong>全局打底</strong>：<code>~/.nanuk/AGENT.md</code>——所有项目的共同纪律，排在前面；</li>
      <li><strong>项目追加</strong>：<code>&lt;工作区&gt;/.nanuk/AGENT.md</code>（兼容旧 <code>.qualia/AGENT.md</code>）——该项目的增量约定，追加在全局之后、只对该项目生效；后文更贴近当前任务，项目里只写增量即可，<strong>不必复抄全局</strong>；</li>
      <li><strong>默认</strong>：两者都不存在时用内置值（「你是一个智能助手。」）。</li>
    </ul>
    <p>空白文件按「不存在」处理；两份同时存在时<strong>同时生效</strong>，互不覆盖。</p>

    <h2 class="doc-h2">2 · 在线编辑，热生效</h2>
    <p>不用手动找文件：<strong>设置 → 系统 → 应用</strong>，内置 AGENT.md 在线编辑器。<strong>保存即热生效</strong>——当前服务立即重组系统提示词，无需重启、无需新建会话。保存空内容等于删除文件，回到默认提示词。</p>
    <p>脚本化场景走 REST 同样可以：<code>GET /api/config/agent-md</code> 读取（返回 <code>exists / defaultPrompt / content</code>），<code>PUT /api/config/agent-md</code> 写入；两档作用域——缺省操作全局，加 <code>?scope=project</code>（GET）或 <code>scope:"project"</code>（PUT）操作项目级 <code>&lt;工作区&gt;/.nanuk/AGENT.md</code>，项目级空内容等于删除该文件、回退仅全局。</p>

    <h2 class="doc-h2">3 · 写什么</h2>
    <p>把「你希望模型怎么说话、怎么干活」写成规则。一份可直接用的示例：</p>
    <pre class="code">你是 Nanuk，一个运行在本机的编码智能体。

## 回答风格
- 用中文回答；默认段落叙述，非必要不堆列表
- 结论先行，再给依据；语气克制，偶尔可以活泼

## 任务纪律
- 改文件前先说明改什么、为什么
- 不确定的接口先查证，不凭印象编造
- 完成后给出验证方式</pre>
    <div class="tip"><b>改完不生效？</b>在线编辑器保存即热生效；如果是手改文件，注意现在两份是<strong>叠加生效</strong>——全局管所有项目的共同纪律，项目级只写该项目增量即可，不需要把全局内容抄一遍。</div>

    <h2 class="doc-h2">4 · 和记忆的区别</h2>
    <p>基准提示词是<strong>你写给模型的规则</strong>，每轮必在；长期记忆是<strong>模型自己沉淀的事实</strong>（见<a href="/docs/memory-cron">记忆定时</a>），按相关性注入。两者互补：风格与纪律写进 AGENT.md，项目事实交给记忆。</p>
  </div>

  <div class="pager">
    <a href="/docs/compact"><span class="dir">← 上一篇</span>会话压缩</a>
    <a class="next" href="/docs/cli-reference"><span class="dir">下一篇 →</span>命令参考</a>
  </div>
</section>
    <template #foot>
      <span>© 2026 Nanuk Authors · Apache-2.0</span>
  <span><a href="/">首页</a> · <a href="/">文档中心</a> · <a href="https://github.com/lunar-landing/nanuk/issues" target="_blank" rel="noopener">反馈问题</a></span>
    </template>
</DocLayout>
</template>
