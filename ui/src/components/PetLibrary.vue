<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { http } from '@/api/http'
import GIcon from '@/components/icons/GIcon.vue'

interface Pet {
  id: string
  name: string
  version: string
  author: string
  description: string
  license?: string
  source?: string
  attribution?: string
  builtin?: boolean
  base?: string
  preview?: string
  previewUrl?: string
  animations?: Record<string, string>
}

const props = defineProps<{ active: string; activate: (id: string) => Promise<void>; marketOnly?: boolean; marketDisabled?: boolean; openMarket?: () => void }>()
const { t, locale } = useI18n()
const label = (zh: string, en: string) => locale.value.startsWith('zh') ? zh : en
const mine = ref<Pet[]>([])
const catalog = ref<Pet[]>([])
const market = ref(Boolean(props.marketOnly))
const busy = ref(false)
const error = ref('')
const input = ref<HTMLInputElement>()
const visible = computed(() => market.value ? catalog.value : mine.value)
const local = (p: Pet) => mine.value.find(x => x.id === p.id)
const name = (p: Pet) => p.id === 'niumou' ? t('settings.petCharNiumou') : p.name
function newer(p: Pet) {
  const old = local(p)
  if (!old || old.builtin) return false
  const parts = old.version.split('.').map(Number)
  return (p.version.split('.').map((v,i) => Number(v) - (parts[i] ?? 0)).find(n => n !== 0) ?? 0) > 0
}

async function run(fn: () => Promise<void>) {
  if (busy.value) return
  busy.value = true
  error.value = ''
  try { await fn() }
  catch (e) { error.value = e instanceof Error ? e.message : String(e) }
  finally { busy.value = false }
}
async function refresh() {
  mine.value = await http.get<Pet[]>('/api/pets')
}
function notify() {
  if ('BroadcastChannel' in window) {
    const channel = new BroadcastChannel('nanuk-pets')
    channel.postMessage('refresh')
    channel.close()
  }
}
function browse(remote: boolean) {
  return run(async () => {
    market.value = remote
    await refresh()
    if (remote) catalog.value = await http.get<Pet[]>('/api/pets/market')
  })
}
function importZip() {
  const file = input.value?.files?.[0]
  if (!file || !input.value) return
  input.value.value = ''
  void run(async () => {
    if (!window.confirm(label('导入将替换相同 ID 的已安装宠物。继续吗？', 'Import replaces any installed pet with the same ID. Continue?'))) return
    const body = new FormData()
    body.append('file', file)
    await http.postForm('/api/pets/install', body)
    market.value = false
    await refresh()
    notify()
  })
}
function choose(p: Pet) {
  return run(async () => {
    if (!local(p) || newer(p)) {
      await http.post('/api/pets/market/install', { id: p.id, version: p.version })
      await refresh()
    } else await props.activate(p.id)
    notify()
  })
}
function remove(p: Pet) {
  if (!window.confirm(label('卸载', 'Uninstall ') + name(p) + '?')) return
  return run(async () => {
    await http.delete('/api/pets/' + p.id)
    await refresh()
  })
}
onMounted(() => browse(Boolean(props.marketOnly)))
</script>

<template>
  <section class="library" :aria-busy="busy">
    <div class="actions">
      <template v-if="!props.marketOnly">
        <button v-if="!props.marketDisabled" :aria-pressed="!market" :disabled="busy" @click="browse(false)">{{ label('我的宠物','My pets') }}</button>
        <button v-if="!props.marketDisabled" :aria-pressed="market" :disabled="busy" @click="browse(true)">{{ label('全部宠物','All pets') }}</button>
        <button class="import" :disabled="busy" @click="input?.click()">{{ label('导入 ZIP','Import ZIP') }}</button>
        <button v-if="props.marketDisabled" class="market-link" :disabled="busy" @click="props.openMarket?.()"><GIcon name="store" />{{ label('浏览宠物市场','Browse pet market') }}</button>
      </template>
      <input ref="input" hidden type="file" accept=".zip" @change="importZip">
    </div>
    <p v-if="error" role="alert">{{ error }}</p>
    <small v-if="busy" role="status">{{ label('处理中…','Working…') }}</small>
    <p v-else-if="!visible.length && !error">{{ label('暂无宠物','No pets available') }}</p>
    <div class="pets">
      <article v-for="p in visible" :key="p.id" :class="{ selected: p.id === active }">
        <img loading="lazy" :alt="name(p)" :src="market ? p.previewUrl : (p.base || '') + (p.preview || p.animations?.idle || '') + '?v=' + p.version">
        <strong>{{ name(p) }}</strong>
        <small>{{ p.author }} · v{{ p.version }}</small>
        <details v-if="p.description || p.license">
          <summary>{{ p.license || label('详情','Details') }}</summary>
          <p>{{ p.description }}</p>
          <small>{{ p.attribution }}</small>
          <a v-if="p.source?.startsWith('https://')" :href="p.source" target="_blank" rel="noopener noreferrer">{{ label('来源','Source') }}</a>
        </details>
        <div class="actions">
          <button :disabled="busy || (active === p.id && !newer(p))" @click="choose(p)">
            {{ !local(p) ? label('安装','Install') : newer(p) ? label('更新','Update') : active === p.id ? label('使用中','Active') : label('使用','Use') }}
          </button>
          <button v-if="!market && !p.builtin && active !== p.id" :disabled="busy" @click="remove(p)">{{ label('卸载','Remove') }}</button>
        </div>
      </article>
    </div>
  </section>
</template>

<style scoped>
.library { padding: 4px 0 18px; font-size: 13px; }
.actions { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }
button { min-height: 30px; border: 1px solid transparent; background: color-mix(in srgb,currentColor 6%,transparent); color: inherit; padding: 0 11px; border-radius: 8px; cursor:pointer; font: inherit; transition: background .16s ease, border-color .16s ease, color .16s ease, transform .1s ease; }
button:hover:not(:disabled), button[aria-pressed=true], article.selected { border-color: var(--accent,#5287db); background: color-mix(in srgb,var(--accent,#5287db) 8%,transparent); }
button:active:not(:disabled) { transform: scale(.98); }
button:disabled { cursor: default; opacity: .65; }
.import { margin-left: auto; }
.market-link { display:inline-flex; align-items:center; gap:6px; }
.pets { display:grid; grid-template-columns:repeat(auto-fill,minmax(154px,1fr)); gap:12px; margin-top:14px; }
article { display:flex; flex-direction:column; align-items:center; gap:5px; border:1px solid color-mix(in srgb,currentColor 13%,transparent); border-radius:12px; padding:12px; overflow-wrap:anywhere; min-width:0; transition: border-color .16s ease, background .16s ease, transform .16s ease; }
article:hover { transform: translateY(-1px); border-color: color-mix(in srgb, var(--text-muted) 55%, transparent); }
article .actions { margin-top:auto; padding-top:7px; justify-content:center; }
img { width:100%; height:100px; object-fit:contain; }
small, details { opacity:.8; font-size:12px; }
summary { cursor:pointer; text-align:center; }
[role=alert] { color:#db6252; }
</style>
