<script setup>
import { computed, ref, onMounted } from 'vue'

const props = defineProps({
  item: { type: Object, required: true },
  downloads: Number,
  repo: String,
})
const pet = computed(() => props.item.category === 'pet')
const hello = computed(() => !pet.value && props.item.id === 'hello-view')
const folder = computed(() => props.repo + '/tree/main/' + props.item.category + 's/' + props.item.id)
const pack = ref(null)
const action = ref('idle')
const light = ref(false)
const failed = ref(false)
const note = ref('')
const states = {
  idle: ['待机', '没有任务时，陪你待在桌面上。'],
  greet: ['打招呼', '启动宠物或单击它时播放。'],
  think: ['思考', '任务已经开始，正在等待第一段回答。'],
  ans: ['回答', 'AI 正在输出回答。'],
  done: ['完成', '任务顺利完成时播放。'],
  fail: ['失败', '任务失败或被停止时播放。'],
}
const extraNames = { 'running-right': '向右跑', 'running-left': '向左跑', running: '奔跑' }
const actions = computed(() => {
  if (!pack.value) return []
  const { animations, extras = [] } = pack.value
  return [
    ...Object.entries(states).map(([key, [name, hint]]) => ({ key, name, hint, file: animations[key] })),
    ...extras.map((file, i) => ({
      key: 'extra-' + i, file, name: extraNames[file.replace(/\.webp$/, '')] || '彩蛋 ' + (i + 1),
      hint: '空闲一段时间后，宠物会随机表演这个动作。',
    })),
  ].filter(a => /^[a-z0-9-]+\.webp$/.test(a.file))
})
const current = computed(() => actions.value.find(a => a.key === action.value))
const image = computed(() => current.value ? props.item.assetBase + current.value.file : props.item.previewUrl)

onMounted(async () => {
  if (!pet.value || !props.item.assetBase) return
  try {
    const response = await fetch(props.item.assetBase + 'pet.json')
    if (!response.ok) throw Error()
    const manifest = await response.json()
    if (manifest.id !== props.item.id || !manifest.animations || !Array.isArray(manifest.extras ?? [])) throw Error()
    pack.value = manifest
  } catch {
    note.value = '动作清单暂时无法加载，仅展示封面。'
  }
})
</script>

<template>
  <main class="wrap resource-detail">
    <router-link class="back" :to="{ name: 'plugins', query: pet ? { kind: 'pet' } : {} }">
      ← 返回{{ pet ? '桌面宠物' : '插件' }}列表
    </router-link>
    <div class="overview" :class="{ pet }">
      <section class="intro">
        <small>NANUK　/　{{ pet ? '桌面宠物' : '插件' }}</small>
        <h1>{{ item.name }}</h1>
        <p>{{ item.description }}</p>
        <div class="byline">{{ item.author || '社区作者' }} · v{{ item.version }} · {{ downloads }} 次下载</div>
        <div class="links">
          <a class="btn" :href="item.downloadUrl">下载 ZIP ↓</a>
          <a :href="folder">查看资源文件 ↗</a>
        </div>
      </section>
      <section v-if="pet" class="preview" aria-label="宠物动作预览">
        <div class="stage">
          <img v-if="!failed" :key="image" :src="image" :alt="item.name + ' · ' + (current?.name || '预览')" @error="failed = true">
          <span v-else>这张动图暂时无法显示</span>
        </div>
        <div class="actions" role="group" aria-label="选择动作">
          <button v-for="a in actions" :key="a.key" :aria-pressed="action === a.key"
                  @click="action = a.key; failed = false">{{ a.name }}</button>
        </div>
        <p aria-live="polite">{{ note || current?.hint || '正在加载动作…' }}</p>
      </section>
      <section v-else-if="hello" class="preview" aria-label="Hello 面板界面预览">
        <div class="toolbar">
          <b>界面预览 · 示例数据</b>
          <button @click="light = !light">切换到{{ light ? '夜间' : '日间' }}</button>
        </div>
        <div class="panel" :class="{ light }">
          <strong>Hello，我是外部界面插件</strong>
          <p>这个页面来自插件包，展示 Nanuk 本地模块的运行状态。</p>
          <ul>
            <li>materials — 运行中</li>
            <li>schedules — 已停用</li>
            <li>needsme — 运行中</li>
          </ul>
          <p>试试在插件管理页停用我：导航入口与这个页面会即时消失。</p>
        </div>
      </section>
      <img v-else-if="item.previewUrl" class="screenshot" :src="item.previewUrl" :alt="item.name + ' 界面预览'">
      <div v-else class="placeholder">该插件暂无界面预览</div>
    </div>
    <div class="guide">
      <section>
        <h2>{{ pet ? '如何使用' : '安装与使用' }}</h2>
        <ol v-if="pet">
          <li>下载 ZIP，打开 Nanuk 的「设置 → 桌面宠物」。</li>
          <li>选择「导入 ZIP」，或在「宠物市场」里直接安装。</li>
          <li>在「我的宠物」找到 {{ item.name }}，点击「使用」。</li>
        </ol>
        <ol v-else>
          <li>下载 ZIP，打开 Nanuk 的插件管理页。</li>
          <li>选择 ZIP 安装并导入下载的文件，无需手动解压。</li>
          <li v-if="hello">在插件中心打开 Hello 面板，查看当前模块的启用状态。</li>
          <li v-else>在插件管理页确认插件已启用。</li>
        </ol>
      </section>
      <section v-if="hello">
        <h2>这个面板能做什么？</h2>
        <p>想确认定时任务模块是否启用？打开面板，找到 schedules 身旁的状态即可。面板会在加载时读取本机的模块列表，不会修改模块设置。</p>
        <p>切换 Nanuk 的外观后，重新打开面板即可查看对应的日间或夜间样式。</p>
      </section>
      <section v-else>
        <h2>关于这{{ pet ? '只宠物' : '个插件' }}</h2>
        <p>作者：{{ item.author }}<template v-if="item.license">　·　许可：{{ item.license }}</template></p>
        <p v-if="pet && actions.length">共 {{ actions.length }} 组动作，可在上方逐个预览。安装后，宠物会根据任务进度自动切换动作。</p>
        <a v-if="item.source" :href="item.source">查看原作 ↗</a>
        <details v-if="pack?.attribution"><summary>署名与许可全文</summary><p>{{ pack.attribution }}</p></details>
      </section>
    </div>
  </main>
</template>

<style scoped>
.resource-detail{margin:28px auto 64px;overflow-wrap:anywhere}
.back,.links a,.guide a{font-size:14px;font-weight:bold}
.overview,.guide{display:grid;grid-template-columns:1fr 1.2fr;gap:clamp(22px,4vw,64px);padding:clamp(22px,4vw,56px);border-radius:30px;margin-top:20px}
.overview{align-items:center;background:#e0d6ff;color:#302016}
.overview.pet{background:#cee7cb}
.intro small{font:bold 13px monospace;letter-spacing:2px}
.intro h1{font-size:clamp(36px,5vw,64px);line-height:1.12;letter-spacing:-.035em;margin:18px 0;color:inherit}
.intro p{font-size:18px;line-height:1.75}
.byline{margin:26px 0 16px;font-size:14px}
.links,.actions,.toolbar{display:flex;align-items:center;gap:10px;flex-wrap:wrap}
.links{gap:20px}
.links a:not(.btn){color:inherit}
.preview{padding:18px;border-radius:24px;background:#fffdf8b8;text-align:center}
.stage{height:230px;display:grid;place-items:center}
.stage img{width:218px;height:218px;max-width:100%;object-fit:contain;filter:drop-shadow(0 10px 8px #20301325)}
.actions{justify-content:center;gap:6px}
.preview button{background:#fffdf8;border-radius:22px;padding:7px 13px;border:1px solid #30201628;color:inherit;font-size:14px}
.preview button:hover{border-color:#302016}
.preview button[aria-pressed=true]{background:#302016;color:white}
.preview>p,.toolbar{font-size:13px;margin:14px 0 0}
.toolbar{justify-content:space-between;margin:0 0 14px}
.panel{border-radius:14px;background:#14161c;color:#e6ebf2;text-align:left;padding:clamp(18px,3vw,36px)}
.panel.light{background:#fff;color:#252632}
.panel strong{font-size:20px}
.panel p{font-size:13px;line-height:1.8;opacity:.76;margin:10px 0}
.panel ul{padding-left:20px;font:14px/2 monospace;list-style:disc}
.screenshot{max-width:100%;border-radius:16px}
.placeholder{text-align:center}
.guide{background:var(--card);border:1px solid var(--line-faint);font-size:15px;line-height:1.85}
.guide h2{font-size:22px;margin:0 0 14px}
.guide ol{padding-left:20px;margin:0;list-style:decimal}
.guide li+li{margin-top:8px}
.guide p{margin:8px 0}
.guide summary{cursor:pointer;margin-top:12px}
.guide details p{white-space:pre-line;font-size:13px}
@media(max-width:800px){.overview,.guide{grid-template-columns:1fr}.stage{height:190px}.stage img{height:180px}.intro p{font-size:16px}.preview{padding:12px}.overview,.guide{border-radius:22px}}
</style>
