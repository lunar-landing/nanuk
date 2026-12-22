<script setup>
import DocLayout from '../../components/DocLayout.vue'
</script>

<template>
  <DocLayout active="memory-cron">
    <section>
    <span class="pill">06 · MEMORY &amp; CRON</span>
  <h1 class="doc-title">记忆定时</h1>
  <p class="doc-lead">跨会话的记忆随项目沉淀，定时任务随 serve 常驻执行——nanuk 记得住，也守得住。</p>
  <p class="doc-meta">约 4 分钟</p>

  <div class="doc">
    <h2 class="doc-h2">长期记忆</h2>
    <p>会话中值得留住的结论、偏好与约定，可以沉淀为<strong>长期记忆</strong>。记忆存在 <code>~/.nanuk/memories.json</code>，<strong>随项目绑定</strong>——下次在该项目里开会话，智能体自动带着这些背景，不用重新解释架构和踩过的坑。</p>
    <ul>
      <li>会话中说「记住：这个项目用 pnpm 不用 npm」即可沉淀。</li>
      <li>记忆管理在 桌面壳 → 设置 → 记忆，逐条查看、编辑、删除。</li>
      <li>记忆按项目隔离：A 项目 的记忆不会混进 B 项目。</li>
    </ul>

    <h2 class="doc-h2">定时任务</h2>
    <p>cron 式定时任务随 serve 常驻执行。适合<strong>周期性自动化</strong>：每天早上汇总 issue、每周清理构建产物、定时抓取页面变更。</p>
    <pre class="code">桌面壳 → 设置 → 定时任务 → 新建
# cron 表达式 + 任务描述 + 执行的工作区</pre>
    <ul>
      <li>任务由常驻服务调度执行，<strong>结果经桌面通知回执</strong>。</li>
      <li>任务随会话可查：干了什么、产出在哪，一一留档。</li>
    </ul>
    <div class="tip"><b>前置条件</b>：定时任务由 serve 进程调度——保持 nanuk serve 或桌面壳运行即可。</div>

    <h2 class="doc-h2">桌面伙伴</h2>
    <p>桌面形态内置悬浮伙伴：任务进行时它抱臂输出，完成时蹦跳庆祝；头顶气泡<strong>实时滚动每个并行任务</strong>的输入与回答。按住可拖拽（位置自动记忆），右键直达主窗口。</p>
    <p>默认形象「牛哞」，设置里可一键切回经典白熊。</p>
  </div>

  <div class="pager">
    <a href="/docs/mcp-skills"><span class="dir">← 上一篇</span>扩展能力</a>
    <a class="next" href="/docs/usage-security"><span class="dir">下一篇 →</span>用量安全</a>
  </div>
</section>
    <template #foot>
      <span>© 2026 Nanuk Authors · Apache-2.0</span>
  <span><a href="/">首页</a> · <a href="/">文档中心</a> · <a href="https://github.com/lunar-landing/nanuk/issues" target="_blank" rel="noopener">反馈问题</a></span>
    </template>
</DocLayout>
</template>
