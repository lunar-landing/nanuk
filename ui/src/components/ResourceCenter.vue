<script setup lang="ts">
import { computed } from 'vue'
import PluginMarket from '@/components/plugins/PluginMarket.vue'
import PetLibrary from '@/components/PetLibrary.vue'
import ThemeMarketPanel from '@/components/ThemeMarketPanel.vue'
import GIcon from '@/components/icons/GIcon.vue'
import { useResourceCenterStore, type ResourceKind } from '@/stores/resourceCenter'
import { useConfigStore } from '@/stores/config'

const props = withDefaults(defineProps<{ embedded?: boolean }>(), { embedded: false })
const resources = useResourceCenterStore()
const config = useConfigStore()
const tabs: { id: ResourceKind; label: string; icon: string }[] = [
  { id: 'themes', label: '主题', icon: 'palette' },
  { id: 'plugins', label: '插件', icon: 'puzzle' },
  { id: 'pets', label: '宠物', icon: 'paw-print' },
]
const activeLabel = computed(() => tabs.find((tab) => tab.id === resources.kind)?.label || '资源')
function activatePet(id: string) {
  const current = config.config?.pet
  const pet = { enabled: true, size: 'medium', opacity: 1, bubble: true, ...(current || {}), character: id }
  return config.save({ pet }) .then(() => undefined)
}
</script>

<template>
  <section v-if="resources.open || props.embedded" class="resource-center" :class="{ embedded: props.embedded }">
    <header v-if="!props.embedded" class="resource-header">
      <div><h1>资源中心</h1><p>浏览、安装和更新 Nanuk 的主题、插件与桌面宠物</p></div>
      <button type="button" class="resource-close" title="返回工作台" @click="resources.close()"><GIcon name="x" /></button>
    </header>
    <nav class="resource-tabs" aria-label="资源类型">
      <button v-for="tab in tabs" :key="tab.id" type="button" :class="{ active: resources.kind === tab.id }" @click="resources.kind = tab.id">
        <GIcon :name="tab.icon" />{{ tab.label }}市场
      </button>
    </nav>
    <div class="resource-content">
      <div class="resource-section-title"><h2>{{ activeLabel }}市场</h2><span>统一市场入口</span></div>
      <ThemeMarketPanel v-if="resources.kind === 'themes'" />
      <PluginMarket v-else-if="resources.kind === 'plugins'" />
      <PetLibrary v-else :active="config.config?.pet?.character || 'niumou'" :activate="activatePet" :market-only="true" />
    </div>
  </section>
</template>

<style scoped>
.resource-center { position:absolute; inset:0; overflow:auto; padding:38px 48px 56px; background:var(--bg-app); color:var(--text-primary); }
.resource-center.embedded { position:static; inset:auto; overflow:visible; padding:0; background:transparent; }
.resource-header { display:flex; align-items:flex-start; justify-content:space-between; gap:24px; max-width:1160px; margin:0 auto; }
h1 { margin:0; font-size:28px; letter-spacing:-.03em; }
.resource-header p { margin:8px 0 0; color:var(--text-secondary); }
.resource-close { width:34px; height:34px; display:grid; place-items:center; border:1px solid var(--border-color); border-radius:9px; background:transparent; color:var(--text-secondary); cursor:pointer; }
.resource-tabs { display:flex; gap:6px; max-width:1160px; margin:28px auto 0; padding:4px; border:1px solid var(--border-color); border-radius:12px; background:var(--bg-input); }
.resource-tabs button { display:inline-flex; align-items:center; justify-content:center; gap:7px; flex:1; padding:10px 14px; border:0; border-radius:9px; background:transparent; color:var(--text-secondary); cursor:pointer; font:inherit; }
.resource-tabs button.active { background:var(--bg-active); color:var(--text-primary); box-shadow:0 1px 4px rgba(0,0,0,.14); }
.resource-content { max-width:1160px; margin:26px auto 0; }
.resource-section-title { display:flex; align-items:baseline; gap:10px; margin-bottom:14px; }
.resource-section-title h2 { margin:0; font-size:20px; }
.resource-section-title span { color:var(--text-muted); font-size:12px; }
@media (max-width:720px) { .resource-center { padding:24px 18px 40px; } .resource-tabs button { padding-inline:8px; } }
</style>
