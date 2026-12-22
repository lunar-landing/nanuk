<script setup>
import DocLayout from '../../components/DocLayout.vue'
</script>

<template>
  <DocLayout active="models">
    <section>
    <span class="pill">04 · MODELS</span>
  <h1 class="doc-title">模型接入</h1>
  <p class="doc-lead">自带 Key（BYOK）：厂商清单开箱即用，端点直连你自己的账号——Nanuk 不经手、不抽成。</p>
  <p class="doc-meta">约 4 分钟</p>

  <div class="doc">
    <h2 class="doc-h2">向导三步</h2>
    <pre class="code"><span class="p">$</span> nanuk init</pre>
    <p><strong>选厂商 → 填 API Key → 定模型</strong>，配置写入 <code>~/.nanuk/config.json</code>。Key 经 DPAPI 静态加密（绑定当前 Windows 用户），配置文件里不以明文存在。</p>

    <h2 class="doc-h2">11 家厂商预设</h2>
    <table>
      <tr><th>厂商</th><th>预设模型示例</th><th>备注</th></tr>
      <tr><td>智谱 GLM</td><td>glm-5.3-flash 等</td><td>国内直连</td></tr>
      <tr><td>DashScope</td><td>通义千问系列</td><td>阿里云百炼</td></tr>
      <tr><td>OpenAI</td><td>GPT 系列</td><td></td></tr>
      <tr><td>DeepSeek</td><td>DeepSeek 系列</td><td></td></tr>
      <tr><td>Claude</td><td>Claude 系列</td><td></td></tr>
      <tr><td>Moonshot</td><td>Kimi 系列</td><td></td></tr>
      <tr><td>火山方舟</td><td>豆包系列</td><td>接入点 ID（ep-）需手输</td></tr>
      <tr><td>SiliconFlow</td><td>聚合多家</td><td></td></tr>
      <tr><td>Gemini</td><td>Gemini 系列</td><td>OpenAI 兼容端点接入 · 有免费档</td></tr>
      <tr><td>OpenRouter</td><td>聚合多家</td><td></td></tr>
      <tr><td>Ollama</td><td>本机模型</td><td>完全离线</td></tr>
    </table>

    <h2 class="doc-h2">清单外怎么办</h2>
    <ul>
      <li><strong>自定义模型</strong>：型号下拉里选「自定义模型…」直接手输，模型 ID 不被预设框死。</li>
      <li><strong>任意 OpenAI 兼容端点</strong>：改 BaseURL 即接入——本地网关、中转、企业私有网关都能挂。</li>
      <li><strong>多套配置</strong>：config 支持多模型共存（如一个「测试」一个「生产」），界面里随手切换。</li>
    </ul>

    <h2 class="doc-h2">Key 的安全</h2>
    <p>API Key 使用 Windows <strong>DPAPI</strong> 静态加密后入库（密文前缀 <code>dpapi:</code>），绑定当前系统用户——拷到别的机器解不开，密钥本身不落盘。`${ENV_VAR}` 引用值跳过加密，方便接环境变量。</p>
    <div class="tip"><b>提示</b>：模型上下文预算按当前模型自动推导，压缩阈值随之变化——换模型不用手动调参数。</div>
  </div>

  <div class="pager">
    <a href="/docs/forms"><span class="dir">← 上一篇</span>四种形态</a>
    <a class="next" href="/docs/mcp-skills"><span class="dir">下一篇 →</span>扩展能力</a>
  </div>
</section>
    <template #foot>
      <span>© 2026 Nanuk Authors · Apache-2.0</span>
  <span><a href="/">首页</a> · <a href="/">文档中心</a> · <a href="https://github.com/lunar-landing/nanuk/issues" target="_blank" rel="noopener">反馈问题</a></span>
    </template>
</DocLayout>
</template>
