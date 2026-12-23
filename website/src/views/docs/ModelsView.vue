<script setup>
import BearArt from '../../components/BearArt.vue'
import DocLayout from '../../components/DocLayout.vue'
</script>

<template>
  <DocLayout active="models">
    <section>
    <div class="warm-banner"><small>使用文档　/　开始使用</small><h1 class="doc-title">模型接入</h1><BearArt /></div>
  <p class="doc-lead">选择服务商并填写 API Key，或配置本地模型和自定义接口。</p>

  <div class="doc">
    <h2 class="doc-h2">首次连接模型</h2>
    <pre class="code"><span class="p">$</span> nanuk init</pre>
    <ol><li>选择模型服务商。使用本地模型时，先确认本地模型服务正在运行。</li><li>按向导提示输入 API Key，再选择模型或填写模型 ID。</li><li>保存配置，新建会话并发送一条简短消息。若连接失败，请核对接口地址、密钥和模型 ID。</li></ol>

    <h2 class="doc-h2">选择预设服务商</h2>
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

    <h2 class="doc-h2">添加自定义模型或接口</h2>
    <ul>
      <li><strong>自定义模型</strong>：在下拉菜单中选择「自定义模型…」，输入服务商提供的模型 ID。</li>
      <li><strong>任意 OpenAI 兼容端点</strong>：在 Base URL 中填写服务商提供的接口地址。</li>
      <li><strong>多套配置</strong>：config 支持多模型共存（如一个「测试」一个「生产」），界面里随手切换。</li>
    </ul>

    <h2 class="doc-h2">更换设备后重新配置密钥</h2>
    <p>Windows 上以 <code>dpapi:</code> 开头的密钥与原用户环境关联。迁移到另一台电脑或更换账户后，请在设置中重新填写密钥。使用环境变量时，请确认新环境中也已配置对应变量。</p>
    <div class="tip"><b>提示</b>：模型上下文预算按当前模型自动推导，压缩阈值随之变化——换模型不用手动调参数。</div>
  </div>

</section>
    <template #foot>
      <span>© 2026 Nanuk Authors · Apache-2.0</span>
  <span><router-link to="/">首页</router-link> · <router-link to="/docs">文档中心</router-link> · <a href="https://github.com/lunar-landing/nanuk/issues" target="_blank" rel="noopener">反馈问题</a></span>
    </template>
</DocLayout>
</template>
