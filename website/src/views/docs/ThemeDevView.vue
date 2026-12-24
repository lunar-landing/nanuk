<script setup>
import BearArt from '../../components/BearArt.vue'
import DocLayout from '../../components/DocLayout.vue'
</script>

<template>
  <DocLayout active="theme-dev">
    <section>
      <div class="warm-banner"><small>使用文档　/　资源创作</small><h1 class="doc-title">主题开发</h1><BearArt /></div>
      <p class="doc-lead">用一个主题包定义 Nanuk 的颜色、背景图和市场预览，让整套视觉语言可以安装、更新和分享。</p>

      <div class="doc">
        <h2 id="what" class="doc-h2">主题包是什么</h2>
        <p>主题包是一个放在 <code>themes/&lt;id&gt;/</code> 下的资源目录。端侧读取 <code>theme.json</code>，再加载颜色变量、会话背景和预览图。每个主题都有独立的版本号，用户可以在线查看、下载、安装、启用和更新。</p>
        <div class="tip"><b>设计范围</b><br>背景图只应用于新建会话的空态区域。会话内容、设置页和其他功能页面继续使用主题颜色变量，保证文字和控件有稳定的可读性。</div>

        <h2 id="structure" class="doc-h2">目录结构</h2>
        <p>最小主题包包含一个清单和两张 PNG 图片。</p>
<pre class="code">themes/&lt;id&gt;/
├── theme.json       <span class="c"># 主题清单</span>
├── preview.png      <span class="c"># 资源市场卡片预览</span>
└── background.png   <span class="c"># 新建会话背景图</span></pre>
        <p>目录名与清单里的 <code>id</code> 保持一致。id 只使用小写字母、数字和连字符，长度为 1 到 64 个字符。</p>

        <h2 id="manifest" class="doc-h2">编写 theme.json</h2>
        <p>下面的清单可以作为起点。颜色值支持十六进制颜色和 CSS <code>rgba()</code> 值。</p>
<pre class="code"><span class="p">{</span>
  <span class="k">"id"</span>: <span class="s">"forest-notes"</span>,
  <span class="k">"name"</span>: <span class="s">"森林札记"</span>,
  <span class="k">"version"</span>: <span class="s">"1.0.0"</span>,
  <span class="k">"description"</span>: <span class="s">"温和的林地与纸张配色"</span>,
  <span class="k">"author"</span>: <span class="s">"your-name"</span>,
  <span class="k">"minNanukVersion"</span>: <span class="s">"0.4.1"</span>,
  <span class="k">"type"</span>: <span class="s">"theme"</span>,
  <span class="k">"license"</span>: <span class="s">"CC BY-NC 4.0"</span>,
  <span class="k">"preview"</span>: <span class="s">"preview.png"</span>,
  <span class="k">"assets"</span>: {
    <span class="k">"preview"</span>: <span class="s">"preview.png"</span>,
    <span class="k">"background"</span>: <span class="s">"background.png"</span>
  },
  <span class="k">"colors"</span>: {
    <span class="k">"window"</span>: <span class="s">"#e8efe8"</span>,
    <span class="k">"sidebar"</span>: <span class="s">"#d9e5d6"</span>,
    <span class="k">"surface"</span>: <span class="s">"rgba(250, 249, 243, 0.94)"</span>,
    <span class="k">"text"</span>: <span class="s">"#263a35"</span>,
    <span class="k">"muted"</span>: <span class="s">"#687b72"</span>,
    <span class="k">"border"</span>: <span class="s">"#c5d1c6"</span>,
    <span class="k">"accent"</span>: <span class="s">"#6d9278"</span>,
    <span class="k">"accentInk"</span>: <span class="s">"#ffffff"</span>,
    <span class="k">"input"</span>: <span class="s">"rgba(250, 249, 243, 0.96)"</span>,
    <span class="k">"hover"</span>: <span class="s">"rgba(205, 220, 205, 0.68)"</span>,
    <span class="k">"active"</span>: <span class="s">"rgba(176, 202, 180, 0.68)"</span>
  }
<span class="p">}</span></pre>

        <h2 id="fields" class="doc-h2">清单字段</h2>
        <table>
          <tr><th>字段</th><th>必需</th><th>说明</th></tr>
          <tr><td><code>id</code></td><td>是</td><td>主题唯一标识，同时作为目录名。</td></tr>
          <tr><td><code>name</code></td><td>是</td><td>显示在市场和端侧卡片上的名称。</td></tr>
          <tr><td><code>version</code></td><td>是</td><td>三段式版本号，例如 <code>1.0.0</code>。发布修改时提高版本。</td></tr>
          <tr><td><code>description</code></td><td>建议</td><td>一两句话描述主题的视觉方向。</td></tr>
          <tr><td><code>author</code></td><td>建议</td><td>作者或团队名称。</td></tr>
          <tr><td><code>minNanukVersion</code></td><td>建议</td><td>主题需要的最低 Nanuk 版本。</td></tr>
          <tr><td><code>license</code></td><td>是</td><td>主题代码、图片和字体的授权方式。</td></tr>
          <tr><td><code>assets</code></td><td>是</td><td>指向 <code>preview.png</code> 和 <code>background.png</code>。</td></tr>
          <tr><td><code>colors</code></td><td>是</td><td>窗口、侧栏、表面、文字、边框、强调色和交互状态。</td></tr>
        </table>

        <h2 id="art" class="doc-h2">准备主题图片</h2>
        <ul>
          <li><strong>preview.png</strong> 用一张真实的 Nanuk UI 截图展示主题。保持单一皮肤方案，避免把两个配色放在同一张设计板里。</li>
          <li><strong>background.png</strong> 用于新建会话空态。画面需要给 Nanuk 标题、输入框和状态信息留出清晰区域。</li>
          <li>两张图都放在主题目录内，并在 <code>assets</code> 中写出准确文件名。</li>
          <li>只提交你拥有版权或取得再分发许可的图片、字体和纹理。</li>
        </ul>

        <h2 id="test" class="doc-h2">本地检查</h2>
        <ol>
          <li>把主题目录放进资源仓库的 <code>themes/</code>，检查 JSON 能被正常解析。</li>
          <li>确认 <code>assets.preview</code> 和 <code>assets.background</code> 指向真实文件，主题 id、目录名和版本号一致。</li>
          <li>生成市场索引后检查预览图和清单 URL，再在 Nanuk 的「设置 → 个性 → 市场」中下载并启用。</li>
          <li>分别打开新建会话、已有会话、设置页和插件页，确认背景图只出现在新建会话空态，其他页面的颜色和文字保持可读。</li>
        </ol>

        <h2 id="publish" class="doc-h2">上架主题</h2>
        <ol>
          <li>Fork <a href="https://github.com/lunar-landing/nanuk-resources" target="_blank" rel="noopener">nanuk-resources</a>，在 <code>themes/&lt;id&gt;/</code> 创建主题目录。</li>
          <li>提交 <code>theme.json</code>、<code>preview.png</code> 和 <code>background.png</code>，在 PR 描述中写明视觉来源、授权和测试结果。</li>
          <li>提交 PR，维护者会检查清单、资源链接、预览图和授权信息。合并后更新市场索引，官网和端侧会读取同一份资源目录。</li>
          <li>发布更新时修改主题文件并提高 <code>version</code>。相同版本号代表同一份已发布资源，改动必须使用新版本。</li>
        </ol>
        <div class="tip"><b>提交前检查</b><br>目录名与 id 相同，版本号为三段数字，预览图是单一 Nanuk UI 画面，背景图可以打开，颜色字段完整，授权和来源清晰。</div>
      </div>
    </section>
  </DocLayout>
</template>
