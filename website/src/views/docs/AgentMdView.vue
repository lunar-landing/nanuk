<script setup>
import BearArt from '../../components/BearArt.vue'
import DocLayout from '../../components/DocLayout.vue'
</script>

<template>
  <DocLayout active="agent-md">
    <section>
    <div class="warm-banner"><small>使用文档　/　日常使用</small><h1 class="doc-title">项目规则</h1><BearArt /></div>
  <p class="doc-lead">用 AGENT.md 统一回答语言、代码风格和项目约定。</p>

  <div class="doc">
    <h2 class="doc-h2">全局规则和项目规则如何生效</h2>
    <p>所有项目都要遵守的规则写入全局文件。只适用于当前仓库的命令和约定写入项目文件。Nanuk 会先读取全局规则，再追加项目规则。</p>
    <ul>
      <li><strong>全局规则</strong>写在 <code>~/.nanuk/AGENT.md</code>。例如，要求所有回复使用中文。</li>
      <li><strong>项目规则</strong>写在 <code>&lt;工作区&gt;/.nanuk/AGENT.md</code>。例如，指定本项目用 pnpm 运行测试。旧路径 <code>.qualia/AGENT.md</code> 仍可使用。</li>
      <li><strong>默认</strong>：两者都不存在时用内置值（「你是一个智能助手。」）。</li>
    </ul>
    <p>空白文件按「不存在」处理；两份同时存在时<strong>同时生效</strong>，互不覆盖。</p>

    <h2 class="doc-h2">在设置中编辑规则</h2>
    <p>打开「设置 → 系统 → 应用」，找到 AGENT.md 编辑器。选择全局或当前项目，修改后保存，无需重启。<strong>清空内容并保存会删除对应的规则文件。</strong></p>
    <p>脚本化场景走 REST 同样可以：<code>GET /api/config/agent-md</code> 读取（返回 <code>exists / defaultPrompt / content</code>），<code>PUT /api/config/agent-md</code> 写入；两档作用域——缺省操作全局，加 <code>?scope=project</code>（GET）或 <code>scope:"project"</code>（PUT）操作项目级 <code>&lt;工作区&gt;/.nanuk/AGENT.md</code>，项目级空内容等于删除该文件、回退仅全局。</p>

    <h2 class="doc-h2">示例：语言、格式和工作习惯</h2>
    <p>把「你希望模型怎么说话、怎么干活」写成规则。一份可直接用的示例：</p>
    <pre class="code">你是 Nanuk，一个运行在本机的编码智能体。

## 回答风格
- 用中文回答；默认段落叙述，非必要不堆列表
- 结论先行，再给依据；语气克制，偶尔可以活泼

## 任务纪律
- 改文件前先说明改什么、为什么
- 不确定的接口先查证，不凭印象编造
- 完成后给出验证方式</pre>
    <div class="tip"><b>改完不生效？</b>在线编辑器保存即立即生效；如果是手改文件，注意现在两份是<strong>叠加生效</strong>——全局管所有项目的共同纪律，项目级只写该项目增量即可，不需要把全局内容抄一遍。</div>

    <h2 class="doc-h2">何时使用规则，何时使用记忆</h2>
    <p>需要每次都遵守的要求写进 AGENT.md，例如提交前运行测试。需要按任务回顾的项目背景可以保存为<router-link to="/docs/memory-cron">长期记忆</router-link>。</p>
  </div>

</section>
    <template #foot>
      <span>© 2026 Nanuk Authors · Apache-2.0</span>
  <span><router-link to="/">首页</router-link> · <router-link to="/docs">文档中心</router-link> · <a href="https://github.com/lunar-landing/nanuk/issues" target="_blank" rel="noopener">反馈问题</a></span>
    </template>
</DocLayout>
</template>
