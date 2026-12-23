<script setup>
import { computed, ref, onMounted } from 'vue'
import PetLandscape from './PetLandscape.vue'
import PluginPreview from './PluginPreview.vue'
import { assetUrl, loadManifest, previewFallback } from '../marketAssets.js'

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
const night = ref(false)
const failed = ref(false)
const note = ref('')
const loading = ref(true)
const retry = ref(0)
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
const image = computed(() => current.value ? assetUrl(props.item, current.value.file) : props.item.previewUrl)

async function loadActions() {
  note.value = ''
  if (!pet.value) return
  try {
    pack.value = await loadManifest(props.item)
  } catch {
    note.value = '动作清单暂时无法加载，仅展示封面。'
  }
}
onMounted(loadActions)

function select(key) {
  if (action.value === key && !failed.value) return
  loading.value = true
  failed.value = false
  action.value = key
  retry.value++
}

function step(offset) {
  const index = actions.value.indexOf(current.value)
  select(actions.value[(index + actions.value.length + offset) % actions.value.length].key)
}

const category = computed(() => pet.value ? '桌面宠物' : '插件')
const steps = computed(() => pet.value ? [
  ['打开宠物设置', '在 Nanuk 中进入「设置 → 桌面宠物」。'],
  ['导入宠物包', '选择「导入 ZIP」，直接选中下载的文件，无需解压。'],
  ['切换桌面伙伴', '在「我的宠物」中找到 ' + props.item.name + '，点击「使用」。'],
] : [
  ['打开插件中心', '在 Nanuk 的插件中心选择「安装插件」。'],
  ['导入安装包', '选择「ZIP 安装」，选中下载的文件并确认。'],
  ['开始使用', hello.value ? '在插件中心打开 Hello，查看本地模块的启用状态。' : '在插件管理页确认插件已启用。'],
])
</script>

<template>
  <main class="wrap resource-detail" :class="{ companion: pet }">
    <nav aria-label="当前位置" class="trail">
      <router-link to="/plugins">资源市场</router-link><span>/</span>
      <router-link :to="{ name: 'plugins', query: pet ? { kind: 'pet' } : {} }">{{ category }}</router-link><span>/</span>
      <strong>{{ item.name }}</strong>
    </nav>

    <div class="feature">
      <section class="viewer" :class="{ night }" :aria-label="pet ? '宠物动作预览' : '插件界面预览'">
        <div class="display">
          <div class="controls">
            <span class="caption"><i/>{{ pet ? (current?.name || '动作预览') : hello ? '界面示意 · 示例数据' : '插件预览' }}</span>
            <button v-if="pet || hello" type="button" class="switch" :aria-pressed="night" aria-label="夜间预览" @click="night = !night">
              <svg viewBox="0 0 24 24" aria-hidden="true">
                <path v-if="!night" d="M20.5 14A9 9 0 0 1 10 3.5 9 9 0 1 0 20.5 14Z"/>
                <g v-else><circle cx="12" cy="12" r="4"/><path d="M12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.5 1.5m11 11L19 19M5 19l1.5-1.5m11-11L19 5"/></g>
              </svg>{{ night ? '日间' : '夜间' }}
            </button>
          </div>
          <div v-if="pet" class="stage">
            <PetLandscape/>
            <img v-if="!failed" :key="image + retry" :src="image" :alt="item.name + ' · ' + (current?.name || '预览')"
                 @load="loading = false" @error="failed = !previewFallback($event)">
            <button v-if="failed" class="message" @click="select(action)">加载失败，点击重试</button>
            <span v-else-if="loading" class="message pending" role="status">正在加载动画…</span>
            <template v-if="actions.length > 1">
              <button v-for="d in [-1, 1]" :key="d" class="arrow" :class="{ next: d === 1 }"
                      :aria-label="d === 1 ? '下一个动作' : '上一个动作'" @click="step(d)">
                <svg viewBox="0 0 24 24" aria-hidden="true"><path d="m14 6-6 6 6 6"/></svg>
              </button>
            </template>
          </div>
          <PluginPreview v-else :item="item" :night="night"/>
        </div>
        <div v-if="pet" class="action-bar">
          <div v-if="actions.length" class="actions" role="group" aria-label="选择宠物动作">
            <button v-for="a in actions" :key="a.key" :aria-pressed="action === a.key" @click="select(a.key)">{{ a.name }}</button>
          </div>
          <p aria-live="polite">{{ note || current?.hint || '正在加载动作清单…' }}
            <button v-if="note" class="retry" @click="loadActions">重试</button>
          </p>
        </div>
      </section>

      <section class="info">
        <span class="tag">
          <svg viewBox="0 0 24 24" aria-hidden="true">
            <g v-if="pet" fill="currentColor" stroke="none">
              <ellipse cx="4" cy="10" rx="2.3" ry="3"/><ellipse cx="9" cy="5" rx="2.3" ry="3"/>
              <ellipse cx="15" cy="5" rx="2.3" ry="3"/><ellipse cx="20" cy="10" rx="2.3" ry="3"/>
              <path d="M12 10c-3 0-9 6-8 9s6 1 8 1 7 2 8-1-5-9-8-9"/>
            </g>
            <path v-else d="M3 4h6a3 3 0 0 1 6 0h5v6a3 3 0 0 1 0 6v5h-5a3 3 0 0 0-6 0H3v-5a3 3 0 0 0 0-6Z"/>
          </svg>{{ category }}
        </span>
        <h1>{{ item.name }}</h1>
        <div class="credit"><span>{{ (item.author || 'N').slice(0,1).toUpperCase() }}</span>{{ item.author || '社区作者' }}</div>
        <p class="description">{{ item.description }}</p>
        <dl>
          <div><dt>当前版本</dt><dd>v{{ item.version }}</dd></div>
          <div><dt>下载次数</dt><dd>{{ (downloads ?? 0).toLocaleString('zh-CN') }}</dd></div>
          <div v-if="pet"><dt>预览动作</dt><dd>{{ actions.length ? actions.length + ' 组' : '—' }}</dd></div>
        </dl>
        <a class="download" :href="item.downloadUrl">
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 3v12m-5-5 5 5 5-5M4 16v4h16v-4"/></svg>
          下载{{ pet ? '宠物包' : '插件' }} <small>ZIP</small>
        </a>
        <div class="links">
          <a href="#install">安装说明 ↓</a>
          <a :href="folder" target="_blank" rel="noopener">查看资源文件 ↗</a>
        </div>
      </section>
    </div>

    <div class="lower">
      <section id="install">
        <h2>安装与使用</h2>
        <ol>
          <li v-for="([heading, text], index) in steps" :key="heading">
            <span>{{ index + 1 }}</span><div><b>{{ heading }}</b><p>{{ text }}</p></div>
          </li>
        </ol>
      </section>
      <section class="more">
        <template v-if="hello">
          <h2>如何读懂模块状态？</h2>
          <p>打开面板时，它会读取本机的模块列表。想知道自动化是否启用，查看 <code>schedules</code> 这一行即可。</p>
          <p>面板只显示状态。要启用或停用模块，请前往插件管理页。</p>
          <router-link to="/docs/plugin-market">阅读插件指南 →</router-link>
        </template>
        <template v-else>
          <h2>{{ pet ? '关于这只宠物' : '关于插件' }}</h2>
          <p v-if="pet">在「设置 → 桌面宠物 → 宠物市场」中也能直接安装 {{ item.name }}。使用后，它会根据任务进度切换动作。</p>
          <p v-if="item.license">许可协议　<b>{{ item.license }}</b></p>
          <a v-if="item.source" :href="item.source">查看原作 ↗</a>
          <details v-if="pack?.attribution"><summary>署名与许可全文</summary><p>{{ pack.attribution }}</p></details>
          <a v-if="!pet" :href="folder">查看作者说明 ↗</a>
        </template>
      </section>
    </div>
  </main>
</template>

<style scoped>
.resource-detail{
  --badge:#e5dcff;--label:#493574;
  --columns:minmax(0,1.62fr) minmax(320px,1fr);
  --gap:clamp(36px,5vw,78px);
  margin:0 auto 80px;overflow-wrap:anywhere
}
.companion{--badge:#d1ead7;--label:#21553f}
.trail,.links,.credit,.controls,.caption,.tag,.download,.switch,.actions,.arrow{display:flex;align-items:center}
.trail{gap:13px;padding:25px 0;color:var(--t2);font-size:14px;flex-wrap:wrap}
.trail span{opacity:.52}
.trail strong{color:var(--t1)}
.trail a:hover,.links a:hover,.more a:hover{text-decoration:underline;text-underline-offset:4px}
.feature,.lower{display:grid;grid-template-columns:var(--columns);gap:var(--gap);align-items:center}
.viewer{min-width:0;container-type:inline-size}
.display{position:relative;overflow:hidden;border-radius:27px}
.controls{position:absolute;inset:17px 18px auto;justify-content:space-between;z-index:1;pointer-events:none}
.resource-detail button{color:inherit;border:0;background:none;padding:0;font:inherit;line-height:1.4}
.caption,.controls .switch,.stage .arrow,.stage .message{
  background:#fffdf4ed;border:1px solid #fff9;color:#302016;
  border-radius:100px;box-shadow:0 2px 5px #472f1510;
  font-size:13px;line-height:1;font-weight:600;padding:10px 14px;gap:7px
}
.controls .switch{pointer-events:auto;padding:8px 13px}
.caption i{width:7px;height:7px;background:#8e73c8;border-radius:50%}
.companion .caption i{background:#3b8d60}
.controls .switch:hover,.stage .arrow:hover{background:#fff;box-shadow:0 3px 12px #2e362629}
svg:not(.meadow){width:17px;height:17px;fill:none;stroke:currentColor;stroke-width:1.8;stroke-linecap:round;stroke-linejoin:round}
.stage{position:relative;aspect-ratio:760/440;background:#c1ddd5;isolation:isolate}
.stage img{position:absolute;width:45%;height:68%;object-fit:contain;object-position:bottom;left:50%;bottom:18%;transform:translateX(-50%);filter:drop-shadow(0 6px 3px #14281b18)}
.stage .arrow{position:absolute;top:50%;left:18px;transform:translateY(-50%);width:39px;height:39px;padding:0;justify-content:center}
.arrow svg{width:21px;height:21px}
.stage .next{left:auto;right:18px;transform:translateY(-50%) rotate(180deg)}
.stage .message{position:absolute;top:50%;left:50%;transform:translate(-50%,-50%);white-space:nowrap}
.stage .pending{top:auto;bottom:10px;transform:translateX(-50%);font-size:12px;padding:6px 12px;pointer-events:none}
.actions{gap:6px;flex-wrap:wrap;justify-content:center;margin:17px 0 10px}
.actions button{font-size:14px;padding:7px 12px;border-radius:18px;color:var(--t2)}
.actions button:hover{background:var(--card)}
.actions button[aria-pressed=true]{background:var(--t1);color:var(--bg)}
.action-bar p{text-align:center;color:var(--t2);font-size:14px;margin:10px 0 0}
.action-bar .retry{color:var(--accent);text-decoration:underline}
.info{min-width:0}
.tag{display:inline-flex;color:var(--label);background:var(--badge);gap:7px;font-size:13px;font-weight:bold;padding:5px 13px;border-radius:30px}
.info h1{font-size:clamp(38px,4.65vw,64px);font-weight:750;line-height:1.08;letter-spacing:-.045em;margin:16px 0}
.credit{gap:9px;font-size:14px;font-weight:600}
.credit span{display:grid;place-items:center;font:bold 14px Georgia;background:#ffbc82;color:#542910;width:28px;height:28px;border-radius:50%}
.description{font-size:17px;line-height:1.8;margin:18px 0 22px;color:var(--t2)}
dl{display:flex;margin:0 0 26px;border-block:1px solid var(--line);padding:16px 0}
dl div{flex:1;padding-inline:7%;border-left:1px solid var(--line)}
dl div:first-child{border:none;padding-left:0}
dl div:last-child{padding-right:0}
dt{font-size:13px;color:var(--t2)}
dd{margin:2px 0 0;font:bold 18px/1.4 Arial,sans-serif;font-variant-numeric:tabular-nums}
.download{gap:10px;font-weight:bold;justify-content:center;padding:15px 20px;border-radius:16px;background:#302016;color:#fffaf0}
html.dark .download{background:#ffb17e;color:#321e14}
.download:hover{background:#a1431d;color:#fff}
.download svg{width:21px;height:21px}
.download small{font:600 11px/1 monospace;letter-spacing:1px;border:1px solid currentColor;border-radius:5px;padding:4px 5px;opacity:.82}
.links{justify-content:space-between;margin-top:16px;color:var(--t2);font-size:14px}
.lower{align-items:start;border-top:1px solid var(--line);margin-top:46px;padding-top:36px}
.lower h2{font-size:24px;margin:0 0 22px;letter-spacing:-.03em}
.lower p{margin:4px 0 16px;color:var(--t2);line-height:1.8;font-size:15px}
#install{scroll-margin-top:20px}
ol{margin:0;padding:0;list-style:none}
li{display:flex;gap:16px;position:relative}
li span{display:grid;place-items:center;flex:none;width:30px;height:30px;background:var(--badge);color:var(--label);border-radius:50%;font-weight:bold;font-size:14px}
li:not(:last-child)::before{content:"";position:absolute;top:34px;bottom:4px;left:14px;border-left:1px dashed var(--line)}
.more a{font-size:14px;font-weight:bold;color:var(--accent)}
.more details{margin-top:16px;border-top:1px solid var(--line);padding-top:15px}
.more summary{cursor:pointer;font-size:14px}
.more details p{white-space:pre-line;font-size:13px}
@container (max-width:560px){
  .actions{gap:3px}
  .actions button{padding:6px 10px;font-size:13px}
  .stage{aspect-ratio:1.34}
  .controls{inset:12px 12px auto}
  .caption,.controls .switch{font-size:12px;padding:7px 10px}
  .stage .arrow{width:32px;height:32px;left:12px}
  .stage .next{left:auto;right:12px}
  .display{border-radius:20px}
}
@media(max-width:900px){
  .resource-detail{--columns:minmax(0,1fr);--gap:30px;max-width:720px}
  .trail{padding:18px 0;font-size:13px;gap:9px}
  .info h1{font-size:38px;margin:10px 0}
  .description{font-size:16px;margin:14px 0}
  .lower{margin-top:28px;padding-top:24px}
  .lower h2{font-size:21px;margin-bottom:16px}
  dl{margin-bottom:18px}
}
</style>
