<script setup>
import DocLayout from '../../components/DocLayout.vue'
</script>

<template>
  <DocLayout active="plugin-dev">
    <section>
    <span class="pill">13 · PLUGINS</span>
  <h1 class="doc-title">插件开发</h1>
  <p class="doc-lead">外部插件让 Nanuk 获得程序里本来没有的能力——<strong>工具型</strong>（MCP 协议，工具进入 AI 工具列表）与<strong>界面型</strong>（导航入口 + 整栏视图）两种形态，可混合声明。一个目录 + 一份 <code>plugin.json</code> 就是插件；zip 包或 git 仓库一键安装，装卸即时生效。</p>
  <p class="doc-meta">适用于 Nanuk 0.2.1+ · stdio / streamable-http / http-sse 三种传输 · 状态持久化于 ~/.nanuk/plugins.json</p>

  <div class="doc">
    <h2 class="doc-h2">1 · 插件包是什么</h2>
    <p>一个插件 = 一个目录 + 一份 <code>plugin.json</code> 清单。安装后落在 <code>~/.nanuk/plugins/&lt;id&gt;/</code>：</p>
<pre class="code">~/.nanuk/plugins/
└── <span class="k">hello-view/</span>            <span class="c"># 目录名 = 插件 id</span>
    ├── <span class="k">plugin.json</span>       <span class="c"># 清单（必需）</span>
    ├── index.html         <span class="c"># 界面型：入口页面（ui 声明）</span>
    └── server.js          <span class="c"># 工具型：MCP 服务脚本（mcp 声明）</span></pre>
    <p>三种能力形态按需声明（至少一项）：<strong>工具型</strong>（<code>mcp</code> 字段——服务以 MCP 协议向 AI 提供工具）、<strong>界面型</strong>（<code>ui</code> 字段——导航入口 + 整栏视图页面）、或两者同时（混合型）。界面型插件默认收敛在左侧导航的「插件」入口二级菜单里，图钉固定后升格为导航栏独立入口。</p>

    <h2 class="doc-h2">2 · plugin.json 字段定义</h2>
    <table>
      <tr><th>字段</th><th>类型</th><th>必需</th><th>说明</th></tr>
      <tr><td><code>id</code></td><td>string</td><td>必需</td><td>插件唯一标识，<code>^[a-z0-9-]+$</code>；不得与内置模块 id（needsme / schedules / materials）或其他已装插件冲突；同时用作目录名。</td></tr>
      <tr><td><code>name</code></td><td>string</td><td>必需</td><td>显示名（插件中心与菜单展示）。</td></tr>
      <tr><td><code>type</code></td><td>string</td><td>必需</td><td>展示语义：<code>mcp</code> 工具型 ｜ <code>view</code> 界面型 ｜ <code>hybrid</code> 混合。实际能力以 <code>mcp</code> / <code>ui</code> 字段为准（至少一项）。</td></tr>
      <tr><td><code>version</code></td><td>string</td><td>建议</td><td>语义化版本（如 1.2.0），展示用。</td></tr>
      <tr><td><code>description</code></td><td>string</td><td>建议</td><td>一句话描述，展示在插件卡片。</td></tr>
      <tr><td><code>author</code></td><td>string</td><td>可选</td><td>作者署名。</td></tr>
      <tr><td class="req"><code>mcp</code></td><td>object</td><td>条件</td><td>工具能力声明（工具型必需）：<code>transport</code>（stdio / streamable-http / http-sse）+ <code>url</code>（网络型）或 <code>command</code> / <code>args</code>（stdio）+ <code>headers</code>（网络型鉴权头，可选）。</td></tr>
      <tr><td class="req"><code>ui</code></td><td>object</td><td>条件</td><td>界面能力声明：<code>entry</code>（入口页面相对路径，禁止绝对路径与 ..）+ <code>icon</code>（导航图标名，可选）+ <code>label</code>（导航显示名，可选）+ <code>order</code>（排序，可选）。</td></tr>
    </table>
    <p>校验规则：id 不合法 / 与内置或已装插件冲突 / type 与能力字段不匹配 / 三传输参数缺失——任一命中即拒绝安装，已有目录不受影响。</p>

    <h2 class="doc-h2">3 · 工具声明（mcp 字段）</h2>
    <p>工具型插件自带或连接一个 MCP 服务。Nanuk 会话装配时连接服务、拉取 <code>tools/list</code>，把每个工具适配进 AI 工具列表；模型调用经 <code>tools/call</code> 回到服务，返回文本作为工具结果进入对话。</p>
    <table>
      <tr><th>transport</th><th>连接方式</th><th>适用场景</th></tr>
      <tr><td><code>stdio</code></td><td>子进程 stdin/stdout 逐行 JSON-RPC</td><td>自包含脚本随包分发（node / python / 二进制均可），最常见</td></tr>
      <tr><td><code>streamable-http</code></td><td>POST JSON-RPC（响应 JSON 或 SSE 均解析）</td><td>服务已在运行（本机或远程）</td></tr>
      <tr><td><code>http-sse</code></td><td>GET /sse 建通道 → POST 发送</td><td>旧版 SSE 型服务</td></tr>
    </table>
    <p>网络型可带 <code>headers</code> 鉴权头（如 Authorization）。插件工具与内置工具走同一执行管线与审批门禁；工具命名建议带插件语义前缀（如 <code>weather_query</code>），避免与其他插件撞名。</p>

    <h2 class="doc-h2">4 · 界面声明（ui 字段）</h2>
    <table>
      <tr><th>字段</th><th>必需</th><th>说明</th></tr>
      <tr><td><code>entry</code></td><td>必需</td><td>入口页面相对路径（插件目录内，禁止绝对路径与 ..），如 index.html。</td></tr>
      <tr><td><code>icon</code></td><td>建议</td><td>导航图标名（Nanuk 内置图标字典成员，如 puzzle / bolt / chart-line；未知名回落为拼图图标）。</td></tr>
      <tr><td><code>label</code></td><td>建议</td><td>导航显示名（缺省用插件 name）。</td></tr>
      <tr><td><code>order</code></td><td>可选</td><td>导航排序（保留字段）。</td></tr>
    </table>
    <p>界面型插件页面与主应用<strong>同源加载</strong>——可直接 <code>fetch('/api/...')</code> 调用本地 API（读取会话、模块状态等），与内置前端同等权限；安装即信任，请只安装来源可信的插件。主题适配见 <a href="#theme">第 8 节</a>。</p>

    <h2 class="doc-h2">5 · 十分钟上手：Hello 面板</h2>
    <p>以「界面型 + 工具型」混合插件为例：一个目录，三个文件。</p>
<pre class="code">hello-view/
├── plugin.json
├── index.html      <span class="c"># 界面入口（ui 声明）</span>
└── server.js       <span class="c"># MCP 服务（工具声明，可选）</span></pre>
<pre class="code"><span class="p">{</span>
  <span class="k">"id"</span>: <span class="s">"hello-view"</span>,
  <span class="k">"name"</span>: <span class="s">"Hello 面板"</span>,
  <span class="k">"version"</span>: <span class="s">"0.1.0"</span>,
  <span class="k">"description"</span>: <span class="s">"界面型外部插件示例：整栏视图 + 读取本地模块清单"</span>,
  <span class="k">"author"</span>: <span class="s">"you"</span>,
  <span class="k">"type"</span>: <span class="s">"view"</span>,
  <span class="k">"ui"</span>: { <span class="k">"entry"</span>: <span class="s">"index.html"</span>, <span class="k">"icon"</span>: <span class="s">"puzzle"</span>, <span class="k">"label"</span>: <span class="s">"Hello"</span> },
  <span class="k">"mcp"</span>: { <span class="k">"transport"</span>: <span class="s">"stdio"</span>, <span class="k">"command"</span>: <span class="s">"node"</span>, <span class="k">"args"</span>: [<span class="s">"server.js"</span>] }
<span class="p">}</span></pre>
    <p>index.html 就是一个普通网页——同源加载，可直接 <code>fetch('/api/modules')</code> 调用本地 API；server.js 是逐行 JSON-RPC 的 stdio MCP 服务（initialize → tools/list → tools/call）。打包成 zip（plugin.json 在包根或唯一子目录），即可在 设置 → 插件 → 安装插件 → zip 包 一键装入。</p>

    <h2 class="doc-h2">6 · 安装 · 启停 · 卸载语义</h2>
    <table>
      <tr><th>动作</th><th>发生什么</th><th>生效时机</th></tr>
      <tr><td class="req">安装（zip / git）</td><td>解压/克隆 → 校验 manifest → 落位 <code>~/.nanuk/plugins/&lt;id&gt;/</code> → 默认装载</td><td>即时；已运行会话需新会话装配工具</td></tr>
      <tr><td class="req">停用</td><td>插件工具从模型签名、工具清单、执行面三处即时退出；界面型插件的导航入口与整栏视图同步卸下；stdio 子进程终止（目录占用释放）；状态写入 plugins.json</td><td>即时，含已开会话</td></tr>
      <tr><td class="req">启用</td><td>工具恢复进入模型签名与清单；界面入口与视图恢复；MCP 通道即时重连</td><td>即时，含已开会话</td></tr>
      <tr><td class="req">卸载</td><td>终止子进程 → 删除插件目录 → 清除启停状态与图钉</td><td>即时；进行中的调用以工具不存在处理</td></tr>
      <tr><td class="req">持久化</td><td colspan="2">启停状态存 <code>~/.nanuk/plugins.json</code>，桌面/Web/TUI/CLI 共用，重启后保持。</td></tr>
    </table>
    <p>图钉固定的插件：导航栏独立入口常显，点击直达其整栏视图；取消图钉即收回「插件」中心二级菜单，插件本体仍在、可随时再开。</p>

    <h2 class="doc-h2">7 · 约束与保留 id</h2>
    <table>
      <tr><th>规则</th><th>说明</th></tr>
      <tr><td class="req">id 规则</td><td><code>^[a-z0-9-]+$</code>；不得与内置模块 id（needsme / schedules / materials）冲突；与目录名一致由安装器强制。</td></tr>
      <tr><td class="req">工具命名</td><td>建议带插件语义前缀（如 <code>weather_query</code>），避免与其他插件撞名；同名工具以后装配者覆盖视图。</td></tr>
      <tr><td class="req">审批门禁</td><td>插件工具与内置工具同一执行管线：前置检查 → 权限门（需要则弹卡询问）→ 执行 → 后置落账。</td></tr>
      <tr><td class="req">类型边界</td><td>v1 支持 mcp / view / hybrid 三种 type 语义；外部插件暂不提供自定义 REST 接口挂载与设置页区块，后续版本评估。</td></tr>
      <tr><td class="req">停用集共享</td><td>外部插件与内置模块共用 <code>plugins.json</code> 停用集；插件 id 不得为保留 id（needsme / schedules / materials）。</td></tr>
    </table>

    <h2 class="doc-h2">8 · 主题适配</h2>
    <p>Nanuk 有日间/夜间两套主题。宿主会在插件页面装载后<strong>自动注入官方主题变量表</strong>（挂 <code>&lt;html&gt;</code> 根元素，夜 = 默认值，日 = <code>html.nanuk-light</code>），并在用户切换主题时<strong>实时同步</strong>。插件页样式只要使用下列变量名即自动适配两态，无需任何 JS。</p>
    <table>
      <tr><th>变量</th><th>夜间值</th><th>日间值</th><th>用途</th></tr>
      <tr><td><code>--bg</code></td><td>#0d0f16</td><td>#ffffff</td><td>页面底色</td></tr>
      <tr><td><code>--card</code></td><td>#14161c</td><td>#ffffff</td><td>卡片/面板底色</td></tr>
      <tr><td><code>--text</code></td><td>#e4e9f2</td><td>#1e232e</td><td>主文本</td></tr>
      <tr><td><code>--sub</code></td><td>#8f97ae</td><td>#5f6883</td><td>次级文本</td></tr>
      <tr><td><code>--muted</code></td><td>#4f566b</td><td>#8f97ae</td><td>弱化文本</td></tr>
      <tr><td><code>--border</code></td><td>rgba(255,255,255,.08)</td><td>rgba(0,0,0,.09)</td><td>分隔线/描边</td></tr>
      <tr><td><code>--hover</code></td><td>rgba(255,255,255,.04)</td><td>rgba(0,0,0,.04)</td><td>悬停底</td></tr>
      <tr><td><code>--accent</code></td><td>#b3a8ff</td><td>#7c6cf0</td><td>强调色/链接</td></tr>
      <tr><td><code>--scrollbar</code></td><td>#2e3546</td><td>#cbd0db</td><td>滚动条</td></tr>
    </table>
    <p>写法示例（带深色回落值，未注入时也不破相）：</p>
<pre class="code"><span class="p">body</span> { <span class="k">background</span>: <span class="s">var(--bg, #0d0f16)</span>; <span class="k">color</span>: <span class="s">var(--text, #e4e9f2)</span>; }
<span class="p">.card</span> { <span class="k">border</span>: 1px solid <span class="s">var(--border, #2b3039)</span>; <span class="k">background</span>: <span class="s">var(--card, #14161c)</span>; }</pre>
    <p><strong>联动协议（可选）</strong>：宿主在装载与切换时都会向插件 iframe <code>postMessage({ type: 'qualia-theme', light })</code>（light=true 为日间）。需要超出变量表的联动（如切换图表配色）的插件可监听此消息；根元素类名 <code>nanuk-light</code> 亦可作 CSS 选择依据。</p>
  </div></section>
</DocLayout>
</template>
