<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { getPluginMarket, installMarketPlugin, type MarketPlugin } from '@/api/plugins'
import { usePluginsStore } from '@/stores/plugins'
import { useUiStore } from '@/stores/ui'
import { useTheme } from '@/composables/theme'
import GIcon from '@/components/icons/GIcon.vue'

const props = withDefaults(defineProps<{ hideToolbar?: boolean; query?: string }>(), { hideToolbar: false, query: '' })
const emit = defineEmits<{ manage: []; 'update:query': [value: string] }>()
const plugins = usePluginsStore()
const ui = useUiStore()
const { isLight } = useTheme()
const items = ref<MarketPlugin[]>([])
const query = computed({ get: () => props.query, set: (value: string) => emit('update:query', value) })
const detail = ref<MarketPlugin>()
const loading = ref(false)
const error = ref('')
const busy = ref('')
const failed = ref(new Set<string>())
const results = computed(() =>
  items.value.filter((p) =>
    [p.name, p.id, p.author, p.description]
      .join(' ')
      .toLowerCase()
      .includes(query.value.trim().toLowerCase()),
  ),
)
const local = (p: MarketPlugin) => plugins.external.find((x) => x.id === p.id)
function newer(p: MarketPlugin) {
  const old = local(p)?.version
  if (!old || !/^\d+\.\d+\.\d+$/.test(old)) return false
  const parts = old.split('.').map(Number)
  return (
    (p.version
      .split('.')
      .map((v, i) => Number(v) - parts[i]!)
      .find((n) => n !== 0) ?? 0) > 0
  )
}
function image(p: MarketPlugin) {
  const src = (!isLight.value && p.nightPreviewUrl) || p.previewUrl
  if (!src || !src.startsWith('https://raw.githubusercontent.com/lunar-landing/nanuk-resources/main/'))
    return ''
  if (!failed.value.has(src)) return src
  const mirror = src.replace(
    'raw.githubusercontent.com/lunar-landing/nanuk-resources/main/',
    'cdn.jsdelivr.net/gh/lunar-landing/nanuk-resources@main/',
  )
  return failed.value.has(mirror) ? '' : mirror
}
function imageError(e: Event) {
  failed.value.add((e.target as HTMLImageElement).src)
}
async function refresh() {
  loading.value = true
  error.value = ''
  failed.value.clear()
  try {
    const [data] = await Promise.all([getPluginMarket(), plugins.loadExternal()])
    items.value = data
  } catch (e) {
    items.value = []
    error.value = e instanceof Error ? e.message : String(e)
  } finally {
    loading.value = false
  }
}
async function install(p: MarketPlugin) {
  if (busy.value) return
  const action = local(p) ? '更新' : '安装'
  const ok = await ui.confirm({
    title: action + '「' + p.name + '」 v' + p.version + '？',
    message:
      (local(p) ? '更新会替换插件目录中的文件。' : '') +
      '插件可能运行本地程序或访问文件。请确认信任作者 ' +
      (p.author || p.id) +
      '。',
    confirmText: action,
  })
  if (!ok) return
  busy.value = p.id
  try {
    await installMarketPlugin(p)
    await plugins.loadExternal()
    ui.toast('success', p.name + ' 已' + action + '，新工具可在新会话中使用')
  } catch (e) {
    ui.toast('error', e instanceof Error ? e.message : String(e))
  } finally {
    busy.value = ''
  }
}
onMounted(refresh)
defineExpose({ refresh, loading })
</script>

<template>
  <section class="market">
    <div v-if="!detail && !props.hideToolbar" class="tools">
      <input v-model="query" type="search" placeholder="搜索插件名称、功能或作者" aria-label="搜索插件" />
      <button :disabled="loading || !!busy" @click="refresh">{{ loading ? '正在刷新…' : '检查更新' }}</button>
    </div>
    <button v-else class="back" @click="detail = undefined">← 返回市场</button>
    <p v-if="error" role="alert">{{ error }} <button @click="refresh">重试</button></p>
    <p v-else-if="loading" role="status">正在加载插件市场…</p>
    <p v-else-if="!results.length">{{ query ? '未找到匹配的插件' : '暂无上架插件' }}</p>
    <template v-if="!loading">
      <article v-for="p in detail ? [detail] : results" :key="p.id">
        <header>
          <button class="identity" @click="detail = p">
            <span class="icon"><GIcon name="puzzle" /></span>
            <span
              ><strong>{{ p.name }}</strong
              ><small>{{ p.author || p.id }} · v{{ p.version }}</small></span
            >
          </button>
          <button v-if="local(p) && !newer(p)" @click="$emit('manage')">已安装 · 管理</button>
          <button v-else class="primary" :disabled="!!busy" @click="install(p)">
            {{ busy === p.id ? '正在校验并安装…' : newer(p) ? '更新' : '安装' }}
          </button>
        </header>
        <p>{{ p.description }}</p>
        <small v-if="local(p)"
          >本地 v{{ local(p)?.version }} · {{ local(p)?.enabled ? '已启用' : '已停用' }}</small
        >
        <button v-if="!detail" class="link" @click="detail = p">查看详情 →</button>
        <template v-else>
          <figure v-if="image(p)">
            <img :src="image(p)" :alt="p.name + ' 预览'" referrerpolicy="no-referrer" @error="imageError" />
            <figcaption>{{ p.caption }}</figcaption>
          </figure>
          <p v-else-if="p.previewUrl">预览图暂时无法加载</p>
          <h3 v-if="p.title">{{ p.title }}</h3>
          <p v-for="(line, i) in p.paragraphs" :key="i">{{ line }}</p>
          <h3 v-if="p.usage">使用方法</h3>
          <p v-if="p.usage">{{ p.usage }}</p>
        </template>
      </article>
    </template>
  </section>
</template>

<style scoped>
.market,
article {
  display: grid;
  gap: 14px;
  min-width: 0;
  color: var(--text-primary);
  font-size: 13px;
  overflow-wrap: anywhere;
}
.tools,
header,
.identity {
  display: flex;
  align-items: center;
  gap: 12px;
}
header {
  justify-content: space-between;
  flex-wrap: wrap;
}
article {
  background: var(--bg-card);
  border: 1px solid var(--border-color);
  border-radius: 16px;
  padding: 18px;
}
button,
input {
  font: inherit;
  color: inherit;
  background: var(--bg-input);
  border: 1px solid var(--border-color);
  border-radius: 9px;
  padding: 8px 13px;
}
input {
  flex: 1;
  min-width: 0;
}
button {
  cursor: pointer;
  justify-self: start;
}
button:hover {
  border-color: var(--text-secondary);
}
button:disabled {
  opacity: 0.6;
  cursor: wait;
}
.primary {
  background: var(--accent);
  color: var(--accent-ink);
  font-weight: 600;
  padding-inline: 20px;
}
.identity,
.back,
.link {
  padding: 0;
  background: none;
  border: 0;
  text-align: left;
}
.back:hover,
.link:hover,
.identity:hover strong {
  text-decoration: underline;
}
.icon {
  display: grid;
  place-items: center;
  border-radius: 12px;
  background: var(--bg-active);
  width: 44px;
  height: 44px;
  font-size: 20px;
}
strong {
  font-size: 16px;
}
small,
figcaption {
  display: block;
  font-size: 12px;
  color: var(--text-muted);
  margin-top: 4px;
}
p,
h3,
figure {
  margin: 0;
}
p {
  color: var(--text-secondary);
  line-height: 1.7;
}
h3 {
  font-size: 14px;
}
img {
  display: block;
  width: 100%;
  border-radius: 12px;
}
</style>
