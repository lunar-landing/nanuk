<script setup>
import { onMounted, onUnmounted, ref } from 'vue'
import TermDemo from '../components/TermDemo.vue'
import { observeReveals } from '../directives/reveal.js'

const RELEASE = 'https://github.com/lunar-landing/nanuk/releases/latest'
const year = new Date().getFullYear()
const logoSrc = import.meta.env.BASE_URL + 'assets/nanuk-logo.png'
const desktopShot = import.meta.env.BASE_URL + 'assets/desktop-dark.png'

const root = ref(null)
let stopReveal = () => {}
onMounted(() => { stopReveal = observeReveals(root.value) })
onUnmounted(() => stopReveal())
</script>

<template>
<div ref="root" class="page-home">
<section class="hero">
  <div class="hero-bg"></div>
  <div class="wrap">
    <div class="cols">
      <div class="col-copy">
        <span class="badge reveal"><i></i>v0.3.1 · 深度思考三态开关已发布<span class="arr">→</span></span>
        <h1 class="reveal">本地优先的<br><span class="gd">编码智能体</span></h1>
        <p class="sub reveal">21MB 单二进制，serve / TUI / CLI / 桌面四种形态共用一个内核。读写代码、执行命令、接入 MCP 与技能——<b>全程在你的机器上，数据一步不出门。</b></p>
        <div class="acts reveal">
          <a class="v-btn v-btn-dark" :href="RELEASE" target="_blank" rel="noopener">下载 Nanuk</a>
          <a class="v-btn v-btn-ghost" href="#features">了解能力 ↓</a>
        </div>
        <p class="hint reveal"><code>nanuk init</code> 选厂商 · 填 Key · 定模型，三步就绪</p>
      </div>
      <div class="stack reveal">
        <div class="scard st-term">
          <div class="hd"><span class="dot"></span>nanuk — serve · cargo test<span class="no"><i></i><i></i><i></i></span></div>
          <div class="tbody">
            <p><span class="p">$</span> <span class="cmd">cargo test</span></p>
            <p><span class="ok">✓ 47 passed</span> · 0 failed · 2.1s</p>
            <p><span class="p">$</span> <span class="caret"></span></p>
          </div>
        </div>
        <div class="scard st-chat">
          <div class="hd"><span class="dot"></span>nanuk — ReAct<span class="no"><i></i><i></i><i></i></span></div>
          <div class="tbody">
            <div class="bub user">修复登录超时的 bug</div>
            <div class="bub ai">读 src/auth/session.rs，改 2 files +14 −6，跑 cargo test…
              <span class="tags"><span class="tag">⏸ read</span><span class="tag">⏸ write</span><span class="tag ok">✓ 47 passed</span></span>
            </div>
          </div>
        </div>
        <div class="scard st-dock">
          <div class="tbody dock-body">
            <span class="chip">◆ qualia-rs</span>
            <span class="ph">向 Nanuk 提问，或描述你想写的代码…</span>
            <span class="send">↑</span>
          </div>
        </div>
      </div>
    </div>
  </div>
</section>

<section class="shot-section">
  <div class="wrap">
    <div class="sec-head reveal">
      <p class="kicker">Showcase</p>
      <h2>桌面端，真实在跑</h2>
      <p class="lead">会话任务交付、工作区面板、预览器——全部来自 Nanuk 桌面壳的实机运行，没有一帧概念图。</p>
    </div>
    <div class="shot-wrap reveal">
      <div class="shot">
        <div class="bar"><i></i><i></i><i></i><span>nanuk — desktop · session delivery &amp; workspace</span></div>
        <img :src="desktopShot" alt="Nanuk 桌面全景实拍：会话任务交付与工作区面板">
      </div>
    </div>
    <div class="shot-caption reveal">
      <span class="mark"><svg viewBox="0 0 24 24"><rect x="5" y="11" width="14" height="9" rx="2"/><path d="M8 11V7a4 4 0 0 1 8 0v4"/></svg>Tauri 2 外壳 · 托盘常驻</span>
      <span class="mark"><svg viewBox="0 0 24 24"><path d="M13 2 3 14h7l-1 8 10-12h-7l1-8z"/></svg>全局唤起 · 即达会话</span>
      <span class="mark"><svg viewBox="0 0 24 24"><path d="M5 12l5 5L20 7"/></svg>与 serve / TUI / CLI 共用同一会话</span>
    </div>
  </div>
</section>

<hr class="gline">

<section id="features">
  <div class="wrap">
    <div class="sec-head reveal">
      <p class="kicker">Features</p>
      <h2>为长跑而生</h2>
      <p class="lead">不只是补全。Nanuk 会规划、动手、验证，并在上下文吃紧时自己减负。</p>
    </div>
    <div class="bento reveal">
      <div class="cell w2 r2">
        <div class="ico"><svg viewBox="0 0 24 24"><path d="m8 9-4 3 4 3m8-6 4 3-4 3m-3-9-2 12"/></svg></div>
        <h3>真正动手的 ReAct 循环</h3>
        <p>读、写、改、搜、跑命令、抓网页，<b>七件内置工具</b>随任务编排，改完自跑构建与测试。</p>
        <TermDemo />
      </div>
      <div class="cell">
        <div class="bignum">21MB</div>
        <h3>单二进制 · 零依赖</h3>
        <p>单文件下载即用，<b>秒级冷启动</b>，无运行时、无安装器。</p>
      </div>
      <div class="cell">
        <div class="ico"><svg viewBox="0 0 24 24"><path d="M14 7V5a2 2 0 0 0-2-2H5v14h7a2 2 0 0 1 2 2m0-12h5v14h-7a2 2 0 0 0-2 2"/></svg></div>
        <h3>MCP 与技能市场</h3>
        <p>标准 MCP 按配置挂载；<b>技能一键安装</b>，能力按需生长。</p>
      </div>
      <div class="cell">
        <div class="ico"><svg viewBox="0 0 24 24"><path d="M12 4a4 4 0 0 0-4 4 4 4 0 0 0-3 6.5A4 4 0 0 0 8 21h1a3 3 0 0 0 3-3V4zm0 0a4 4 0 0 1 4 4 4 4 0 0 1 3 6.5A4 4 0 0 1 16 21h-1a3 3 0 0 1-3-3"/></svg></div>
        <h3>长期记忆与定时任务</h3>
        <p>记忆随项目沉淀；<b>cron 任务</b>常驻执行，桌面通知回执。</p>
      </div>
      <div class="cell">
        <div class="ico"><svg viewBox="0 0 24 24"><path d="M4 20V10m6 10V4m6 16v-7m4 7H2"/></svg></div>
        <h3>本机用量账本</h3>
        <p>token 按月归档，<b>会话自动回补</b>，账单看得懂。</p>
        <div class="chip" style="margin-top:14px">usage-202612.jsonl</div>
      </div>
      <div class="cell full privacy">
        <div class="pt">
          <h3>数据不出本机</h3>
          <p>全部数据收在 <b style="font-family:var(--mono);font-size:12.5px">~/.nanuk</b>，删除即离开，无任何残留。</p>
        </div>
        <div class="marks">
          <span class="mark"><svg viewBox="0 0 24 24"><rect x="5" y="11" width="14" height="9" rx="2"/><path d="M8 11V7a4 4 0 0 1 8 0v4"/></svg>DPAPI 静态加密</span>
          <span class="mark"><svg viewBox="0 0 24 24"><path d="M5 12l5 5L20 7"/></svg>无遥测</span>
          <span class="mark"><svg viewBox="0 0 24 24"><path d="M5 12l5 5L20 7"/></svg>离线可用</span>
        </div>
      </div>
    </div>
  </div>
</section>

<section id="forms">
  <div class="wrap">
    <div class="sec-head reveal">
      <p class="kicker">Deployment</p>
      <h2>四种形态，一套内核</h2>
      <p class="lead">同一会话、同一配置、同一后端。换个入口，Nanuk 还是那个 Nanuk。</p>
    </div>
    <div class="qgrid4 reveal">
      <div class="q4"><span class="cmd">nanuk serve</span><b>Serve（默认）</b><span>REST / SSE API + Web 面板，定时任务调度后台。</span></div>
      <div class="q4"><span class="cmd">nanuk tui</span><b>TUI</b><span>终端交互界面，全功能与插件，SSH 远程可用。</span></div>
      <div class="q4"><span class="cmd">nanuk run</span><b>CLI</b><span>单发命令与脚本管道，自动化编排友好。</span></div>
      <div class="q4"><span class="cmd">nanuk desktop</span><b>桌面</b><span>Tauri 2 外壳，托盘常驻，全局唤起。</span></div>
    </div>
  </div>
</section>

<section id="eff">
  <div class="wrap">
    <div class="sec-head reveal">
      <p class="kicker">Efficiency</p>
      <h2>省 token，也省机器</h2>
      <p class="lead">上下文自动压缩 + Rust 单二进制。每一 MB、每一个 token，都有实测数据。</p>
    </div>
    <div class="eff-grid">
      <div class="spec reveal">
        <div class="spec-head"><div class="lab">Context Compact</div><h3>上下文自动压缩</h3></div>
        <div class="spec-body">
          <div class="srow"><div class="lab"><span>压缩前</span><span class="v">47,826 tok</span></div><div class="strack"><div class="sfill dim" style="width:100%"></div></div></div>
          <div class="srow"><div class="lab"><span>压缩后</span><span class="v win">516 tok</span></div><div class="strack"><div class="sfill acc" style="width:1.4%"></div></div></div>
          <div class="snote"><span>real LLM session · 关键结论保留 · 全程 SSE 可见</span><span class="d g">-98.9%</span></div>
        </div>
      </div>
      <div class="spec reveal">
        <div class="spec-head"><div class="lab">Disk · vs Codex CLI</div><h3>磁盘占用对比</h3></div>
        <div class="spec-body">
          <div class="srow"><div class="lab"><span>nanuk · Rust</span><span class="v win">12.1 MB</span></div><div class="strack"><div class="sfill acc" style="width:2.6%"></div></div></div>
          <div class="srow"><div class="lab"><span>Codex CLI · npm</span><span class="v">469.3 MB</span></div><div class="strack"><div class="sfill dim" style="width:100%"></div></div></div>
          <div class="snote"><span>npm win32-x64 解包 · 1:1 标尺 · registry 公开数据</span><span class="d">delta 457.2 MB</span></div>
        </div>
      </div>
    </div>
  </div>
</section>

<section id="providers">
  <div class="wrap">
    <div class="sec-head reveal">
      <p class="kicker">Providers</p>
      <h2>开箱即用的厂商预设</h2>
      <p class="lead">11 家预设，外加任意 OpenAI 兼容端点。模型是变量，Nanuk 是常量。</p>
    </div>
    <div class="qgrid4 reveal">
      <div class="q4 inline"><i style="background:linear-gradient(135deg,#4d6bfe,#7b9bff)"></i>智谱 GLM</div>
      <div class="q4 inline"><i style="background:#ff6a00"></i>DashScope</div>
      <div class="q4 inline"><i style="background:#10a37f"></i>OpenAI</div>
      <div class="q4 inline"><i style="background:linear-gradient(135deg,#4d6bfe,#38bdf8)"></i>DeepSeek</div>
      <div class="q4 inline"><i style="background:linear-gradient(135deg,#d97757,#c4703f)"></i>Claude</div>
      <div class="q4 inline"><i style="background:linear-gradient(135deg,#8b5cf6,#6366f1)"></i>Moonshot · Kimi</div>
      <div class="q4 inline"><i style="background:#1664ff"></i>火山方舟 · 豆包</div>
      <div class="q4 inline"><i style="background:linear-gradient(135deg,#0ea5e9,#6366f1)"></i>SiliconFlow</div>
      <div class="q4 inline"><i style="background:linear-gradient(135deg,#4285f4,#9b72cb)"></i>Gemini</div>
      <div class="q4 inline"><i style="background:linear-gradient(135deg,#6366f1,#0ea5e9)"></i>OpenRouter</div>
      <div class="q4 inline"><i style="background:#9ca3af"></i>Ollama 本地</div>
      <div class="q4 inline plus"><i style="background:transparent;border:1px dashed var(--t4)"></i>任意 OpenAI 兼容端点</div>
    </div>
  </div>
</section>

<section>
  <div class="wrap">
    <div class="stat-row reveal">
      <div class="stat"><div class="n">21<small>MB</small></div><div class="l">单二进制 · 零运行时</div></div>
      <div class="stat"><div class="n">4</div><div class="l">形态共用一核</div></div>
      <div class="stat"><div class="n">11</div><div class="l">厂商预设开箱即用</div></div>
      <div class="stat"><div class="n g">100<small>%</small></div><div class="l">数据留在本机</div></div>
    </div>
  </div>
</section>

<section>
  <div class="wrap">
    <div class="sec-head reveal">
      <p class="kicker">Testimonials</p>
      <h2>他们已经在用 Nanuk 干活</h2>
    </div>
    <div class="quote-grid">
      <div class="quote reveal"><p>「改完自己跑构建验证，diff 一目了然——像多了个不住在工位上的同事。」</p><div class="who"><b>阿芩</b> · 独立开发者</div></div>
      <div class="quote reveal"><p>「上下文压缩是真的顶，一整天长会话不断线，token 账单终于能看懂了。」</p><div class="who"><b>老崔</b> · 后端工程师</div></div>
      <div class="quote reveal"><p>「服务器跑 serve，公司用桌面壳，家里 SSH 上 TUI——同一个后端，会话全部跟着走。」</p><div class="who"><b>Kevin</b> · 技术团队负责人</div></div>
    </div>
  </div>
</section>

<section class="final">
  <div class="wrap">
    <h2 class="reveal">把智能体装回你的机器</h2>
    <p class="sub reveal">下载一个 21MB 的可执行文件，剩下的——厂商、模型、数据、会话，都由你说了算。</p>
    <div class="acts reveal">
      <a class="v-btn v-btn-dark" :href="RELEASE" target="_blank" rel="noopener">获取安装包</a>
      <router-link class="v-btn v-btn-ghost" to="/docs">阅读文档</router-link>
    </div>
  </div>
</section>

<footer>
  <div class="wrap">
    <div class="foot-grid">
      <div class="foot-brand">
        <router-link class="b" to="/"><img :src="logoSrc" alt="Nanuk">Nanuk</router-link>
        <p>本地优先的 AI 编码助手。单二进制，四种形态，一个内核。Apache-2.0 开源。</p>
      </div>
      <div class="foot-col"><h4>产品</h4><ul><li><a href="#features">功能</a></li><li><a :href="RELEASE" target="_blank" rel="noopener">下载与更新日志</a></li></ul></div>
      <div class="foot-col"><h4>资源</h4><ul><li><router-link to="/docs">文档中心</router-link></li><li><router-link to="/docs/quickstart">快速开始</router-link></li><li><router-link to="/docs/plugin-market">插件市场</router-link></li></ul></div>
      <div class="foot-col"><h4>社区</h4><ul><li><a href="https://github.com/lunar-landing/nanuk" target="_blank" rel="noopener">GitHub 仓库</a></li><li><a href="https://gitee.com/lunarlanding/nanuk" target="_blank" rel="noopener">Gitee 镜像</a></li><li><a href="https://github.com/lunar-landing/nanuk/issues" target="_blank" rel="noopener">问题反馈</a></li></ul></div>
    </div>
    <div class="foot-bottom">
      <span>© {{ year }} NANUK AUTHORS · APACHE-2.0</span>
      <span>SESSIONS &amp; CODE STAY IN ~/.nanuk</span>
    </div>
  </div>
</footer>
</div>
</template>
