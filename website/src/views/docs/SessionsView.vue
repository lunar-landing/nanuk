<script setup>
import BearArt from '../../components/BearArt.vue'
import DocLayout from '../../components/DocLayout.vue'
</script>

<template>
  <DocLayout active="sessions">
    <section>
    <div class="warm-banner"><small>使用文档　/　日常使用</small><h1 class="doc-title">会话管理</h1><BearArt /></div>
  <p class="doc-lead">按项目查找会话，导出记录，或将暂时不用的会话归档。</p>

  <div class="doc">
    <h2 class="doc-h2">按项目查找会话</h2>
    <p>在侧栏选择项目，再搜索会话标题。切换项目后，侧栏会显示对应的会话。连接同一本地服务时，可以在桌面端、浏览器和终端中继续同一段对话。</p>
    <p>新建会话在侧栏列表最上方；列表支持搜索、按项目分组折叠、未读标记。</p>

    <h2 class="doc-h2">重命名、导出或删除会话</h2>
    <p>在会话列表<strong>右键会话</strong>打开菜单：</p>
    <ul>
      <li><strong>重命名</strong>：行内编辑，Enter 提交、Esc 取消，最长 50 字符。</li>
      <li><strong>导出</strong>：把会话内容导出存档。</li>
      <li><strong>归档</strong>：从列表收起但不删数据（见下节）。</li>
      <li><strong>删除</strong>：唯一真正移除会话的动作。</li>
    </ul>

    <h2 class="doc-h2">归档与恢复</h2>
    <p>只想整理侧栏时，请选择「归档」。归档会隐藏会话并保留历史记录。需要再次使用时，打开「设置 → 数据 → 归档」恢复。</p>
    <ul>
      <li><strong>三个入口</strong>：会话右键菜单、项目分组头右键、工作区切换器悬停按钮。</li>
      <li><strong>级联</strong>：归档项目时，名下会话随藏；项目重新绑定（重绑即隐式恢复）时会话跟着回来。</li>
      <li><strong>不占位</strong>：已归档会话不占「最近」名额。</li>
      <li><strong>管理页</strong>：设置 → 数据 → 归档，集中查看与恢复（归档列表接口 <code>GET /api/chat/archived</code>）。</li>
    </ul>

    <h2 class="doc-h2">查找会话文件</h2>
    <p>会话保存在 <code>~/.nanuk/sessions</code>。需要长期留存时，请导出重要会话。模型消耗可在<router-link to="/docs/usage-security">用量与数据隐私</router-link>中查看。</p>

    <h2 class="doc-h2">会话 API</h2>
    <p>脚本与集成可以直接走 REST：</p>
    <pre class="code">GET    /api/chat/sessions                会话列表
POST   /api/chat/sessions                新建会话
GET    /api/chat/sessions/{id}           会话详情
DELETE /api/chat/sessions/{id}           删除会话
GET    /api/chat/sessions/{id}/messages  消息历史
PUT    /api/chat/sessions/{id}/title     重命名
POST   /api/chat/sessions/{id}/bind      绑定工作区
POST   /api/chat/sessions/{id}/archive   归档（unarchive 恢复）
POST   /api/chat/sessions/{id}/truncate  消息截断（高级）
GET    /api/chat/stats/tokens            token 统计</pre>
  </div>

</section>
    <template #foot>
      <span>© 2026 Nanuk Authors · Apache-2.0</span>
  <span><router-link to="/">首页</router-link> · <router-link to="/docs">文档中心</router-link> · <a href="https://github.com/lunar-landing/nanuk/issues" target="_blank" rel="noopener">反馈问题</a></span>
    </template>
</DocLayout>
</template>
