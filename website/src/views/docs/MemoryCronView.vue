<script setup>
import BearArt from '../../components/BearArt.vue'
import DocLayout from '../../components/DocLayout.vue'
</script>

<template>
  <DocLayout active="memory-cron">
    <section>
    <div class="warm-banner"><small>使用文档　/　日常使用</small><h1 class="doc-title">记忆调度</h1><BearArt /></div>
  <p class="doc-lead">让 Nanuk 记住项目偏好，按计划执行重复任务。</p>

  <div class="doc">
    <h2 class="doc-h2">保存和管理项目记忆</h2>
    <p>在当前项目中告诉 Nanuk 需要记住的偏好。下次在同一项目新建会话时，助手可以沿用这些信息。记忆保存在 <code>~/.nanuk/memories.json</code>。</p>
    <ul>
      <li>会话中说「记住：这个项目用 pnpm 不用 npm」即可保存这条偏好。</li>
      <li>记忆管理在 桌面端 → 设置 → 记忆，逐条查看、编辑、删除。</li>
      <li>记忆按项目隔离：A 项目的记忆不会混进 B 项目。</li>
    </ul>

    <h2 class="doc-h2">创建定时任务</h2>
    <p>在「设置 → 定时任务」中新建任务，选择项目、填写执行时间和任务描述。定时任务依赖本地服务，请在计划执行期间保持服务运行。</p>
    <pre class="code">桌面端 → 设置 → 定时任务 → 新建
# cron 表达式 + 任务描述 + 执行的工作区</pre>
    <ul>
      <li>任务由常驻服务调度执行，<strong>结果经桌面通知回执</strong>。</li>
      <li>任务随会话可查：干了什么、产出在哪，一一留档。</li>
    </ul>
    <div class="tip"><b>前置条件</b>：定时任务由 serve 进程调度——保持 nanuk serve 或桌面端运行即可。</div>

    <h2 class="doc-h2">查看桌面伙伴状态</h2>
    <p>桌面伙伴会显示任务进度。拖动可调整位置，右键可返回主窗口。</p>
    <p>你可以在设置中切换桌面伙伴的形象。</p>
  </div>

</section>
    <template #foot>
      <span>© 2026 Nanuk Authors · Apache-2.0</span>
  <span><router-link to="/">首页</router-link> · <router-link to="/docs">文档中心</router-link> · <a href="https://github.com/lunar-landing/nanuk/issues" target="_blank" rel="noopener">反馈问题</a></span>
    </template>
</DocLayout>
</template>
