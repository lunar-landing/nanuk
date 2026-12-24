<script setup lang="ts">
import { computed, ref } from 'vue'
import PluginMarket from '@/components/plugins/PluginMarket.vue'
import PetLibrary from '@/components/PetLibrary.vue'
import ThemeMarketPanel from '@/components/ThemeMarketPanel.vue'
import GIcon from '@/components/icons/GIcon.vue'
import { useResourceCenterStore, type ResourceKind } from '@/stores/resourceCenter'
import { useConfigStore } from '@/stores/config'

const props = withDefaults(defineProps<{ embedded?: boolean }>(), { embedded: false })
const resources = useResourceCenterStore()
const config = useConfigStore()
const marketQuery = ref('')
const themeMarket = ref<{ refresh: () => Promise<void>; loading: boolean }>()
const pluginMarket = ref<{ refresh: () => Promise<void>; loading: boolean }>()
const tabs: { id: ResourceKind; label: string; icon: string }[] = [
  { id: 'themes', label: '主题', icon: 'palette' },
  { id: 'plugins', label: '插件', icon: 'puzzle' },
  { id: 'pets', label: '宠物', icon: 'paw-print' },
]
const activeLabel = computed(() => tabs.find((tab) => tab.id === resources.kind)?.label || '资源')
const refreshing = computed(() => resources.kind === 'themes' ? Boolean(themeMarket.value?.loading) : Boolean(pluginMarket.value?.loading))
function selectResource(kind: ResourceKind) {
  resources.kind = kind
  marketQuery.value = ''
}
function refreshActiveMarket() {
  if (resources.kind === 'themes') return themeMarket.value?.refresh()
  if (resources.kind === 'plugins') return pluginMarket.value?.refresh()
  return undefined
}
function activatePet(id: string) {
  const current = config.config?.pet
  const pet = { enabled: true, size: 'medium', opacity: 1, bubble: true, ...(current || {}), character: id }
  return config.save({ pet }) .then(() => undefined)
}
</script>

<template>
  <section v-if="resources.open || props.embedded" class="resource-center" :class="{ embedded: props.embedded }">
    <header v-if="!props.embedded" class="resource-header">
      <div><h1>资源</h1><p>浏览、安装和更新 Nanuk 的主题、插件与桌面宠物</p></div>
      <button type="button" class="resource-close" title="返回工作台" @click="resources.close()"><GIcon name="x" /></button>
    </header>
    <div class="resource-toolbar">
      <nav class="resource-tabs" aria-label="资源类型">
        <button v-for="tab in tabs" :key="tab.id" type="button" :class="{ active: resources.kind === tab.id }" :aria-current="resources.kind === tab.id ? 'page' : undefined" @click="selectResource(tab.id)">
          <GIcon :name="tab.icon" />{{ tab.label }}
        </button>
      </nav>
      <div v-if="resources.kind !== 'pets'" class="resource-market-controls">
        <input v-model="marketQuery" type="search" :placeholder="`搜索${activeLabel}名称或描述`" :aria-label="`搜索${activeLabel}`" />
        <button type="button" class="resource-refresh" :disabled="refreshing" @click="refreshActiveMarket"><GIcon name="refresh" :spin="refreshing" />{{ refreshing ? '刷新中' : '刷新' }}</button>
      </div>
      <span v-else class="resource-toolbar-note">市场资源</span>
    </div>
    <div class="resource-content">
      <div class="resource-section-title"><div><h2>{{ activeLabel }}</h2><p>从资源市场获取并安装 {{ activeLabel }} 资源</p></div></div>
      <ThemeMarketPanel v-if="resources.kind === 'themes'" ref="themeMarket" :hide-toolbar="true" :query="marketQuery" @update:query="marketQuery = $event" />
      <PluginMarket v-else-if="resources.kind === 'plugins'" ref="pluginMarket" :hide-toolbar="true" :query="marketQuery" @update:query="marketQuery = $event" />
      <PetLibrary v-else :active="config.config?.pet?.character || 'niumou'" :activate="activatePet" :market-only="true" />
    </div>
  </section>
</template>

<style scoped>
.resource-center { position:absolute; inset:0; overflow:auto; padding:32px 42px 52px; background:var(--bg-app); color:var(--text-primary); }
.resource-center.embedded { position:static; inset:auto; overflow:visible; padding:0; background:transparent; }
.resource-header { display:flex; align-items:flex-start; justify-content:space-between; gap:24px; max-width:1160px; margin:0 auto; }
h1 { margin:0; font-size:26px; letter-spacing:-.03em; }
.resource-header p { margin:8px 0 0; color:var(--text-secondary); }
.resource-close { width:34px; height:34px; display:grid; place-items:center; border:1px solid var(--border-color); border-radius:9px; background:transparent; color:var(--text-secondary); cursor:pointer; }
.resource-toolbar { display:flex; align-items:center; gap:12px; max-width:1160px; margin:24px auto 0; }
.resource-tabs { display:flex; gap:3px; width:max-content; padding:3px; border:1px solid var(--border-color); border-radius:11px; background:var(--bg-input); }
.resource-tabs button { display:inline-flex; align-items:center; justify-content:center; gap:7px; min-width:92px; padding:8px 15px; border:0; border-radius:8px; background:transparent; color:var(--text-secondary); cursor:pointer; font:inherit; font-size:13px; }
.resource-tabs button.active { background:var(--bg-active); color:var(--text-primary); box-shadow:0 1px 4px rgba(0,0,0,.14); }
.resource-toolbar-note { color:var(--text-muted); font-size:12px; }
.resource-market-controls { display:flex; align-items:center; gap:8px; margin-left:auto; min-width:320px; }
.resource-market-controls input { flex:1; min-width:0; padding:8px 11px; border:1px solid var(--border-color); border-radius:9px; background:var(--bg-input); color:var(--text-primary); font:inherit; font-size:12px; outline:none; }
.resource-market-controls input:focus { border-color:var(--accent); box-shadow:0 0 0 2px color-mix(in srgb,var(--accent) 16%,transparent); }
.resource-refresh { display:inline-flex; align-items:center; gap:6px; padding:8px 11px; border:1px solid var(--border-color); border-radius:9px; background:var(--bg-card); color:var(--text-secondary); cursor:pointer; font:inherit; font-size:12px; white-space:nowrap; }
.resource-refresh:hover:not(:disabled) { border-color:var(--accent); color:var(--text-primary); background:var(--bg-active); }
.resource-refresh:disabled { opacity:.6; cursor:wait; }
.resource-content { max-width:1160px; margin:22px auto 0; }
.resource-section-title { display:flex; align-items:baseline; gap:10px; margin-bottom:16px; }
.resource-section-title h2 { margin:0; font-size:19px; letter-spacing:-.02em; }
.resource-section-title p { margin:5px 0 0; color:var(--text-muted); font-size:12px; }
.resource-center.embedded .resource-toolbar { margin-top:0; }
@media (max-width:720px) { .resource-center { padding:24px 18px 40px; } .resource-toolbar { align-items:stretch; flex-direction:column; } .resource-tabs { width:100%; } .resource-tabs button { flex:1; min-width:0; padding-inline:8px; } .resource-market-controls { margin-left:0; min-width:0; } }
</style>
