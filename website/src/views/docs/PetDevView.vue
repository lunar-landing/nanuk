<script setup>
import BearArt from '../../components/BearArt.vue'
import DocLayout from '../../components/DocLayout.vue'
</script>

<template>
  <DocLayout active="pet-dev">
    <section>
      <div class="warm-banner"><small>使用文档　/　资源创作</small><h1 class="doc-title">宠物制作</h1><BearArt /></div>
      <p class="doc-lead">制作一只会陪伴工作的桌面宠物，先在本地导入测试，再提交到 Nanuk 资源市场。</p>

      <div class="doc">
        <h2 id="format" class="doc-h2">宠物包结构</h2>
        <p>Nanuk 宠物包是一个 ZIP。包内放置 <code>pet.json</code> 和清单中声明的 WebP 动画，资源目录可以直接安装到桌面端。</p>
<pre class="code">pets/&lt;id&gt;/
├── pet.json          <span class="c"># 宠物清单</span>
├── idle.webp         <span class="c"># 待机</span>
├── think.webp        <span class="c"># 思考</span>
├── ans.webp          <span class="c"># 回答</span>
├── done.webp         <span class="c"># 完成</span>
├── fail.webp         <span class="c"># 失败</span>
├── greet.webp        <span class="c"># 招呼</span>
└── extra.webp        <span class="c"># 可选的空闲动作</span></pre>
        <p>资源仓库中的目录名必须和 <code>pet.json</code> 的 <code>id</code> 相同。ZIP 可以直接包含这些文件，也可以用一个同名目录包裹它们。</p>

        <h2 id="manifest" class="doc-h2">创建 pet.json</h2>
        <p>清单使用 UTF-8 编码，<code>specVersion</code> 固定为数字 1。</p>
<pre class="code"><span class="p">{</span>
  <span class="k">"specVersion"</span>: <span class="s">1</span>,
  <span class="k">"id"</span>: <span class="s">"forest-fox"</span>,
  <span class="k">"name"</span>: <span class="s">"森林狐"</span>,
  <span class="k">"author"</span>: <span class="s">"your-name"</span>,
  <span class="k">"version"</span>: <span class="s">"1.0.0"</span>,
  <span class="k">"description"</span>: <span class="s">"在桌边安静陪伴的森林小狐狸。"</span>,
  <span class="k">"license"</span>: <span class="s">"CC BY-NC 4.0"</span>,
  <span class="k">"source"</span>: <span class="s">"https://github.com/your-name/forest-fox"</span>,
  <span class="k">"attribution"</span>: <span class="s">"素材来源、作者、许可文本和改动说明。"</span>,
  <span class="k">"preview"</span>: <span class="s">"idle.webp"</span>,
  <span class="k">"animations"</span>: <span class="p">{</span>
    <span class="k">"idle"</span>: <span class="s">"idle.webp"</span>,
    <span class="k">"think"</span>: <span class="s">"think.webp"</span>,
    <span class="k">"ans"</span>: <span class="s">"ans.webp"</span>,
    <span class="k">"done"</span>: <span class="s">"done.webp"</span>,
    <span class="k">"fail"</span>: <span class="s">"fail.webp"</span>,
    <span class="k">"greet"</span>: <span class="s">"greet.webp"</span>
  <span class="p">}</span>,
  <span class="k">"extras"</span>: [<span class="s">"extra.webp"</span>]
<span class="p">}</span></pre>

        <h2 id="fields" class="doc-h2">必需字段和动画</h2>
        <table>
          <tr><th>字段</th><th>说明</th></tr>
          <tr><td><code>id</code></td><td>只使用小写字母、数字和连字符，长度为 1 到 64 个字符。不要使用保留 id。</td></tr>
          <tr><td><code>name</code>、<code>author</code></td><td>宠物名称和作者名称不能为空。</td></tr>
          <tr><td><code>version</code></td><td>三段式版本号，例如 <code>1.0.0</code>。</td></tr>
          <tr><td><code>license</code>、<code>source</code></td><td>市场投稿必填。source 使用 HTTPS，指向作品来源或项目主页。</td></tr>
          <tr><td><code>attribution</code></td><td>写出原作者、素材来源、许可全文或链接，以及你做过的拆分、改色和动画改动。</td></tr>
          <tr><td><code>animations</code></td><td>必须包含 idle、think、ans、done、fail、greet 六个动作，每个动作指向一个 WebP 文件。</td></tr>
          <tr><td><code>extras</code></td><td>可选的空闲动作列表，最多 32 个文件。</td></tr>
        </table>
        <p>推荐所有动作使用统一画布大小和落脚点。透明背景 WebP 更适合悬浮桌面。预览图默认使用 <code>idle</code>。</p>

        <h2 id="create" class="doc-h2">创建动画资源</h2>
        <ol>
          <li>先确定角色的画布大小、落脚位置和朝向，让不同动作切换时角色保持稳定。</li>
          <li>为待机、思考、回答、完成、失败和招呼分别制作循环动画，并导出为 WebP。</li>
          <li>把文件名改成小写字母、数字和连字符，避免空格、中文和目录层级。</li>
          <li>将文件名逐一写入 <code>animations</code>。额外的随机动作写进 <code>extras</code>。</li>
          <li>在本地逐个播放动作，检查透明边缘、帧率、画布大小和落脚点。</li>
        </ol>
        <div class="tip"><b>包体限制</b><br>清单不超过 64 KiB，ZIP 压缩前后不超过 24 MiB。包内只允许 pet.json 和声明的 WebP，禁止脚本、快捷方式和外链资源。</div>

        <h2 id="local" class="doc-h2">本地导入测试</h2>
        <ol>
          <li>把 <code>pet.json</code> 和全部 WebP 文件压缩为 ZIP。压缩包里不要放无关文件。</li>
          <li>打开 Nanuk，进入「设置 → 宠物」，选择「导入 ZIP」。</li>
          <li>导入完成后，在「我的宠物」找到它并点击「使用」。</li>
          <li>观察待机、思考、回答、完成、失败和招呼动作。发现问题时提高版本号或更换 id 后重新导入。</li>
        </ol>

        <h2 id="publish" class="doc-h2">上传到资源市场</h2>
        <ol>
          <li>Fork <a href="https://github.com/lunar-landing/nanuk-resources" target="_blank" rel="noopener">nanuk-resources</a>，在 <code>pets/&lt;id&gt;/</code> 创建目录。</li>
          <li>提交 <code>pet.json</code> 和六个必需动画。可以添加 <code>extras</code>，也可以添加 <code>listing/listing.json</code> 补充市场详情。</li>
          <li>在 PR 描述中写明角色来源、版权许可、动画处理方式、本地导入结果和预览说明。</li>
          <li>维护者会校验清单、WebP 文件、授权信息和包体大小。合并后资源会进入市场索引，官网和端侧共用同一份资源。</li>
        </ol>

        <h2 id="listing" class="doc-h2">完善市场展示</h2>
        <p>把展示资料放在 <code>pets/&lt;id&gt;/listing/</code> 可以补充详情页文字。宠物的动作预览仍由 <code>pet.json</code> 决定，listing 目录不会进入安装 ZIP。</p>
<pre class="code">pets/&lt;id&gt;/listing/
└── listing.json</pre>
        <p>listing.json 可以包含 <code>description</code>、<code>title</code>、<code>usage</code> 和 <code>paragraphs</code>。文字应描述角色特点、适用场景和使用方式，不要放入密钥或外链脚本。</p>

        <h2 id="update" class="doc-h2">发布更新</h2>
        <p>修改动画或清单后提高 <code>version</code>，再提交新的 PR。资源市场按 id 和版本识别更新，相同版本号代表同一份安装包。</p>
        <div class="tip"><b>投稿前检查</b><br>六个必需动画都能播放，manifest 文件名完全匹配，ZIP 能在端侧导入，作者和授权信息完整，source 使用 HTTPS，包内没有多余文件。</div>
      </div>
    </section>
  </DocLayout>
</template>
