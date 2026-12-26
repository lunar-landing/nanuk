<script setup>
import { computed, ref } from 'vue'
import { useRoute } from 'vue-router'

const route = useRoute()
const base = import.meta.env.BASE_URL
const articleRef = ref(null)
const copyState = ref('复制全文')

const isArticle = computed(() => route.name === 'blog-article')
const asset = (name) => `${base}assets/${name}`

async function copyArticle() {
  const text = articleRef.value?.innerText?.trim()
  if (!text) return
  try {
    await navigator.clipboard.writeText(text)
    copyState.value = '已复制'
  } catch {
    copyState.value = '请手动复制'
  }
  window.setTimeout(() => { copyState.value = '复制全文' }, 1800)
}
</script>

<template>
  <main class="blog-page">
    <div v-if="!isArticle" class="blog-index wrap-wide">
      <router-link class="blog-feature-card" to="/blog/nanuk-0-5-2">
        <img :src="asset('blog-v052-cover.svg')" alt="Nanuk 0.5.2 发布故事封面">
        <div class="blog-feature-copy">
          <div class="blog-meta"><span>产品记录</span><time datetime="2026-12-26">2026.12.26</time><span>约 8 分钟</span></div>
          <h2>从一个空白页面开始，Nanuk 0.5.2 是怎样发布的</h2>
          <p>这几天，我们修了需要我页面的空白遮罩，重新整理了反问和审批的交互，补齐了主题对比度，跑完安装包和真实界面复测，最后把 0.5.2 放上了 GitHub。</p>
          <span class="blog-read">阅读这篇文章　↗</span>
        </div>
      </router-link>

      <section class="blog-notes">
        <div class="blog-section-head"><p class="blog-kicker">RECENT NOTES</p><h2>最近更新</h2></div>
        <div class="blog-note-grid">
          <article class="blog-note">
            <span class="blog-note-index">01</span>
            <h3>需要我，从一个能找到答案的地方开始</h3>
            <p>全会话聚合反问与审批，待处理和已完成分开呈现，回到原会话时不再留下空白遮罩。</p>
            <router-link to="/docs/changelog">查看更新日志　↗</router-link>
          </article>
          <article class="blog-note">
            <span class="blog-note-index">02</span>
            <h3>插件中心变成工作区的一部分</h3>
            <p>外部插件、需要我、自动化和资料库收进统一入口，安装、启停和主题适配都有清晰的位置。</p>
            <router-link to="/plugins">打开资源市场　↗</router-link>
          </article>
          <article class="blog-note">
            <span class="blog-note-index">03</span>
            <h3>先把程序装上，再谈发布完成</h3>
            <p>版本字段、签名文件、更新清单和 Windows 安装包逐项核对，安装后再从真实界面走一遍主流程。</p>
            <a href="https://github.com/lunar-landing/nanuk/releases/tag/v0.5.2" target="_blank" rel="noopener">查看 GitHub Release　↗</a>
          </article>
        </div>
      </section>
    </div>

    <article v-else ref="articleRef" class="blog-article wrap">
      <div class="blog-breadcrumb"><router-link to="/blog">博客</router-link><span>/</span><span>产品记录</span></div>
      <header class="blog-article-head">
        <p class="blog-kicker">PRODUCT NOTES　/　V0.5.2</p>
        <h1>从一个空白页面开始，Nanuk 0.5.2 是怎样发布的</h1>
        <p class="blog-deck">这不是一份更新日志，而是一次从问题现场出发的产品记录。我们把最近几天修过的细节、做过的取舍和最后的安装复测，写在这里。</p>
        <div class="blog-meta"><span>Nanuk 团队</span><time datetime="2026-12-26">2026 年 12 月 26 日</time><span>约 8 分钟阅读</span><button class="blog-copy" type="button" @click="copyArticle">{{ copyState }}</button></div>
      </header>

      <figure class="blog-cover"><img :src="asset('blog-v052-cover.svg')" alt="Nanuk 0.5.2 发布故事封面"><figcaption>Nanuk 0.5.2　从修复一个空白页面，到把整个发布流程走完。</figcaption></figure>

      <div class="blog-body">
        <p class="blog-lead">几天前，我们收到一个很具体的问题。打开“需要我”，点进一条已经完成的反问，再回到会话，页面有时只剩下一块空白。</p>
        <p>这类问题很容易被误认为是偶发的加载失败。真正追下去才发现，导航状态、插件中心和交互停靠面板同时在切换，旧的遮罩没有在正确的时机收走。用户看到的是空白，代码里却有几个模块都认为自己正在正常工作。</p>

        <h2>从一个空白页面开始</h2>
        <p>我们先把问题拆成一条可以复现的路径。打开需要我，进入已完成列表，点击“查看轮次”，切回原会话，再切换一次工作区。每一步都记录当前路由、面板状态和会话 ID，直到找出那个没有被清理的旧状态。</p>
        <figure class="blog-shot blog-shot-wide"><img :src="asset('blog-needsme.png')" alt="需要我页面的已完成列表"><figcaption>需要我页面把所有会话里的反问和审批集中到一起，已完成状态也可以回看。</figcaption></figure>
        <p>修复之后，切回会话会同时关闭插件中心和交互面板。页面不再依赖某个组件“顺手”清理状态，导航切换本身就有明确的收尾动作。这个改动看起来很小，却让整个工作区的行为稳定了许多。</p>

        <h2>把反问和审批做成真正的交互</h2>
        <p>反问不是一段普通文本。它需要用户做决定，审批也不是一个装饰性的提示框。我们重新整理了交互停靠面板，把反问选项改成有序号的卡片，发送动作保持在视线可以预期的位置，审批则统一展示对象信息和操作层级。</p>
        <p>这样做的目标很简单。用户在被打断时，应该马上知道需要决定什么，选完之后下一步在哪里，当前动作会影响哪一个文件或命令。</p>
        <figure class="blog-shot blog-shot-pair"><img :src="asset('blog-workbench.png')" alt="Nanuk 工作台会话界面"><img :src="asset('blog-plugin-light.png')" alt="Nanuk 插件和主题界面"><figcaption>工作台负责把任务继续往前推，插件和主题负责让工作区保持可理解。</figcaption></figure>

        <h2>日间模式也要有清楚的按钮</h2>
        <p>另一个反馈来自日间模式。按钮的前景色和背景色接近黑色，功能虽然还在，但操作反馈不够清楚。我们把启用态改成主题对比色，并在真实页面里来回切换日间和夜间主题，确认文字、背景、边框和卡片状态不会互相“吃掉”。</p>
        <div class="blog-callout"><strong>一个实用的判断标准</strong><span>如果用户需要停下来猜“这个按钮到底有没有被点中”，那就说明界面还没有完成。</span></div>
        <figure class="blog-shot blog-shot-wide"><img :src="asset('blog-theme-light.png')" alt="Nanuk 日间主题和插件页面"><figcaption>日间主题下，启用状态使用清晰的前景和背景对比。</figcaption></figure>

        <h2>这几天不只改了一个页面</h2>
        <p>在需要我页面之外，我们还把事实流重新分层。思考、工具执行和回答有了各自的位置，工具状态用短标签表达，执行摘要默认收起，用户可以在需要时再展开细节。</p>
        <p>设置页也做了统一整理。技能、用量、记忆和主题卡片不再各自拥有一套间距和刷新入口，插件中心则把内置模块和外部插件放进同一套管理逻辑里。功能增加之后，界面更需要有秩序，这也是这轮更新里最花时间的部分。</p>

        <h2>发布之前，先把程序装上</h2>
        <p>我们没有把“构建成功”当成“发布完成”。这次发版先修了 release CI 的前端构建顺序，确保桌面核心构建前已经有最新的 UI 产物。随后逐项核对版本字段、Windows 安装包、签名文件、Windows 核心包、Linux 核心包和更新清单。</p>
        <p>最后一步是把安装包真正装到本机。安装完成后，程序显示 v0.5.2，工作台能打开已有会话，需要我页面能加载已完成记录，点击“查看轮次”可以回到会话，关于页的更新检查也显示已是最新版本。只有走完这条路径，发布才算从仓库里的一个标签变成用户手里的一个程序。</p>
        <figure class="blog-shot blog-shot-wide"><img :src="asset('blog-release.png')" alt="安装后的 Nanuk 工作台界面"><figcaption>安装后的工作台界面复测，版本信息再在关于页单独核对。</figcaption></figure>

        <h2>0.5.2 之后</h2>
        <p>Nanuk 还在快速变化。下一步会继续整理跨平台桌面壳、花费统计和更多社区技能，也会把每一次真实使用里的小摩擦，继续变成可以验证、可以回归的改动。</p>
        <p>如果你正在使用 Nanuk，欢迎把遇到的空白页面、看不懂的按钮或不顺手的步骤告诉我们。好的产品记录，往往就是从一句“这里为什么点不动”开始的。</p>
        <div class="blog-end"><span class="blog-kicker">NANUK 0.5.2</span><strong>和小熊一起，把代码写好。</strong><div><a href="https://github.com/lunar-landing/nanuk/releases/tag/v0.5.2" target="_blank" rel="noopener">下载 0.5.2　↗</a><router-link to="/docs/changelog">查看完整更新日志　↗</router-link></div></div>
      </div>
    </article>
  </main>
</template>
