<script setup>
import DocLayout from '../../components/DocLayout.vue'
</script>

<template>
  <DocLayout active="sessions">
    <section>
    <span class="pill">03 · SESSIONS</span>
  <h1 class="doc-title">会话管理</h1>
  <p class="doc-lead">会话是 Nanuk 的基本工作单位——新建、切换、重命名、导出、归档，全部本地化，数据零删除。</p>
  <p class="doc-meta">约 4 分钟 · 适用于 v0.1.0 · 四种形态共用同一份会话</p>

  <div class="doc">
    <h2 class="doc-h2">1 · 会话与项目</h2>
    <p>每个会话<strong>绑定一个工作区（项目）</strong>，切换工作区时会话按项目分组展示。四种形态（Web / TUI / CLI / 桌面壳）连的是同一个常驻服务，因此<strong>共用同一份会话与历史</strong>：桌面上聊到一半，终端里接着聊。</p>
    <p>新建会话在侧栏列表最上方；列表支持搜索、按项目分组折叠、未读标记。</p>

    <h2 class="doc-h2">2 · 重命名 · 导出 · 删除</h2>
    <p>在会话列表<strong>右键会话</strong>打开菜单：</p>
    <ul>
      <li><strong>重命名</strong>：行内编辑，Enter 提交、Esc 取消，最长 50 字符。</li>
      <li><strong>导出</strong>：把会话内容导出存档。</li>
      <li><strong>归档</strong>：从列表收起但不删数据（见下节）。</li>
      <li><strong>删除</strong>：唯一真正移除会话的动作。</li>
    </ul>

    <h2 class="doc-h2">3 · 归档：收起，不删除</h2>
    <p>归档是<strong>标记而非删除</strong>——会话标记 <code>archived</code>，项目归档写进 <code>workspaces.json</code>，磁盘数据一个字节都不动。</p>
    <ul>
      <li><strong>三个入口</strong>：会话右键菜单、项目分组头右键、工作区切换器悬停按钮。</li>
      <li><strong>级联</strong>：归档项目时，名下会话随藏；项目重新绑定（重绑即隐式恢复）时会话跟着回来。</li>
      <li><strong>不占位</strong>：已归档会话不占「最近」名额。</li>
      <li><strong>管理页</strong>：设置 → 数据 → 归档，集中查看与恢复（归档列表接口 <code>GET /api/chat/archived</code>）。</li>
    </ul>

    <h2 class="doc-h2">4 · 数据在哪，会不会丢</h2>
    <p>会话原生存史于本机 <code>~/.nanuk/sessions</code>（WAL 形式）——<strong>写盘即安全</strong>，进程被强杀也不丢已落盘的历史。token 用量按次记账，进入用量账本（见<a href="/docs/usage-security">用量安全</a>）。</p>

    <h2 class="doc-h2">5 · 接口一览</h2>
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

  <div class="pager">
    <a href="/docs/forms"><span class="dir">← 上一篇</span>四种形态</a>
    <a class="next" href="/docs/models"><span class="dir">下一篇 →</span>模型接入</a>
  </div>
</section>
    <template #foot>
      <span>© 2026 Nanuk Authors · Apache-2.0</span>
  <span><a href="/">首页</a> · <a href="/">文档中心</a> · <a href="https://github.com/lunar-landing/nanuk/issues" target="_blank" rel="noopener">反馈问题</a></span>
    </template>
</DocLayout>
</template>
