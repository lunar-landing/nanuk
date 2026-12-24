<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useTheme } from '@/composables/theme'
import GIcon from '@/components/icons/GIcon.vue'

const props = withDefaults(defineProps<{ hideToolbar?: boolean; query?: string }>(), { hideToolbar: false, query: '' })
const emit = defineEmits<{ 'update:query': [value: string] }>()
const { activeTheme, setTheme, themes, loadMarketplaceThemes } = useTheme()
const loading = ref(false)
const busy = ref('')
const error = ref('')
const query = computed({ get: () => props.query, set: (value: string) => emit('update:query', value) })

const remoteThemes = computed(() => themes.value.filter((theme) => theme.source === '资源市场'))
const results = computed(() => {
  const q = query.value.trim().toLowerCase()
  if (!q) return remoteThemes.value
  return remoteThemes.value.filter((theme) => `${theme.name} ${theme.id} ${theme.preview}`.toLowerCase().includes(q))
})
const installed = (id: string) => Boolean(localStorage.getItem(`nanuk-theme-pack:${id}`) || localStorage.getItem('nanuk-theme') === id)
const installedVersion = (id: string) => {
  try { return JSON.parse(localStorage.getItem(`nanuk-theme-pack:${id}`) || '{}').version || '' } catch { return '' }
}
function newer(id: string, version: string) {
  const old = installedVersion(id).split('.').map(Number)
  const next = version.split('.').map(Number)
  for (let i = 0; i < 3; i++) {
    if ((next[i] || 0) !== (old[i] || 0)) return (next[i] || 0) > (old[i] || 0)
  }
  return false
}
async function refresh() {
  loading.value = true
  error.value = ''
  try { await loadMarketplaceThemes() } catch (e) { error.value = e instanceof Error ? e.message : String(e) } finally { loading.value = false }
}
async function activate(theme: (typeof remoteThemes.value)[number]) {
  if (busy.value) return
  busy.value = theme.id
  try { await setTheme(theme.id, true) } catch (e) { error.value = e instanceof Error ? e.message : String(e) } finally { busy.value = '' }
}
onMounted(refresh)
defineExpose({ refresh, loading })
</script>

<template>
  <section class="resource-market theme-market">
    <div v-if="!props.hideToolbar" class="resource-tools">
      <input v-model="query" type="search" placeholder="搜索主题名称或描述" aria-label="搜索主题" />
      <button type="button" :disabled="loading" @click="refresh"><GIcon name="refresh" :spin="loading" />{{ loading ? '刷新中…' : '刷新市场' }}</button>
    </div>
    <p v-if="error" class="resource-error" role="alert">{{ error }}</p>
    <p v-else-if="loading" class="resource-status" role="status">正在加载主题市场…</p>
    <p v-else-if="!results.length" class="resource-status">暂无上架主题</p>
    <div v-else class="resource-card-grid">
      <article v-for="(theme, index) in results" :key="theme.id" class="resource-card" :class="{ active: activeTheme === theme.id, applying: busy === theme.id }" :style="{ '--card-index': index }">
        <div class="resource-preview theme-preview"><img :src="theme.previewUrl" :alt="theme.name" loading="lazy" /></div>
        <div class="resource-card-body">
          <div class="resource-card-head"><div><h3>{{ theme.name }}</h3><small>主题 · v{{ theme.version }}</small></div><b v-if="activeTheme === theme.id">已启用</b></div>
          <p>{{ theme.preview }}</p>
          <button type="button" class="resource-primary" :disabled="Boolean(busy) || (activeTheme === theme.id && installed(theme.id) && !newer(theme.id, theme.version))" :aria-busy="busy === theme.id" @click="activate(theme)">
            {{ busy === theme.id ? '下载中…' : newer(theme.id, theme.version) ? '更新并启用' : installed(theme.id) ? '启用' : '下载并启用' }}
          </button>
        </div>
      </article>
    </div>
  </section>
</template>

<style scoped>
.resource-market { display:flex; flex-direction:column; gap:12px; margin-top:10px; }
.resource-tools { display:flex; gap:8px; }
.resource-tools input { flex:1; min-width:0; }
.resource-tools input, .resource-tools button { height:32px; font:inherit; color:inherit; background:var(--bg-input); border:1px solid var(--border-color); border-radius:9px; padding:0 11px; }
.resource-tools button { display:inline-flex; align-items:center; gap:7px; cursor:pointer; }
.resource-tools button:disabled { opacity:.6; cursor:wait; }
.resource-card-grid { display:grid; grid-template-columns:repeat(auto-fill,minmax(220px,280px)); gap:12px; }
.resource-card { overflow:hidden; border:1px solid var(--border-color); border-radius:12px; background:var(--bg-card); transition:border-color .16s ease, box-shadow .16s ease, transform .16s ease; animation:resource-card-in .24s cubic-bezier(.22,1,.36,1) both; animation-delay:calc(var(--card-index, 0) * 28ms); }
@keyframes resource-card-in { from { opacity:0; transform:translateY(6px); } to { opacity:1; transform:translateY(0); } }
.resource-card:hover { border-color:color-mix(in srgb,var(--text-muted) 55%,var(--border-color)); transform:translateY(-1px); }
.resource-card .resource-preview img { transition:transform .36s cubic-bezier(.22,1,.36,1), filter .36s ease; }
.resource-card:hover .resource-preview img { transform:scale(1.018); }
.resource-card.applying .resource-preview img { transform:scale(1.035); filter:saturate(1.08); }
.resource-card.active { border-color:var(--accent); box-shadow:0 0 0 2px color-mix(in srgb,var(--accent) 28%,transparent); }
.resource-preview { aspect-ratio:16 / 9; overflow:hidden; background:var(--bg-app); }
.resource-preview img { display:block; width:100%; height:100%; object-fit:cover; }
.resource-card-body { display:flex; flex-direction:column; gap:8px; padding:11px 12px 12px; }
.resource-card-head { display:flex; justify-content:space-between; gap:12px; }
h3 { margin:0; font-size:13px; }
small { display:block; margin-top:4px; color:var(--text-muted); font-size:10.5px; }
p { margin:0; color:var(--text-secondary); line-height:1.5; font-size:12px; }
.resource-card-head b { color:var(--accent); font-size:11px; white-space:nowrap; }
.resource-primary { min-height:30px; margin-top:2px; padding:0 10px; border:1px solid var(--accent); border-radius:8px; background:var(--accent); color:var(--accent-ink,#fff); cursor:pointer; font:inherit; font-size:12px; transition:opacity .16s ease, transform .1s ease; }
.resource-primary:active:not(:disabled) { transform:scale(.98); }
.resource-primary:disabled[aria-busy='true'] { opacity:.8; cursor:wait; }
.resource-primary:disabled { opacity:.65; cursor:default; }
.resource-error { color:var(--error,#d65c50); }
.resource-status { color:var(--text-muted); }
</style>
