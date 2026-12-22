<script setup lang="ts">
import { computed } from 'vue'
import { usePluginsStore } from '@/stores/plugins'
import { onPluginFrameLoad } from '@/utils/pluginTheme'

/**
 * 外部界面型插件整栏视图（plugin-spec-v1.1 ui 坑位）：iframe 承载插件入口页。
 * 同源加载（/plugin-ui/<id>/），插件页面可直接调用本地 /api；停用即整视图卸载。
 */
const plugins = usePluginsStore()

const current = computed(() => {
  const id = plugins.externalOpenId
  if (!id) return null
  const p = plugins.external.find((x) => x.id === id)
  if (!p || !p.ui || !plugins.isExternalEnabled(id)) return null
  const entry = (p.ui.entry || 'index.html').replace(/\\/g, '/').replace(/^\//, '')
  return {
    id,
    label: p.ui?.label || p.name,
    src: `/plugin-ui/${id}/${entry}`,
  }
})

const onFrameLoad = (e: Event) => onPluginFrameLoad(e)
</script>

<template>
  <section v-if="current" class="ext-view">
    <div class="ext-head">
      <button type="button" class="ext-back" title="返回工作台" @click="plugins.closeExternal()">←</button>
      <span class="ext-label">{{ current.label }}</span>
      <span class="ext-src">外部插件 · {{ current.id }}</span>
    </div>
    <iframe :src="current.src" class="ext-frame" data-nanuk-plugin :title="current.label" @load="onFrameLoad" />
  </section>
</template>

<style scoped>
.ext-view {
  position: absolute;
  inset: 0;
  z-index: 5;
  background: var(--bg-app, #12151c);
  display: flex;
  flex-direction: column;
  overflow: hidden;
}
.ext-head {
  display: flex;
  align-items: center;
  gap: 10px;
  height: 44px;
  padding: 0 16px;
  flex-shrink: 0;
  border-bottom: 1px solid var(--border-color);
}
.ext-back {
  width: 26px;
  height: 26px;
  border: none;
  background: transparent;
  border-radius: 7px;
  color: var(--text-secondary);
  font-size: 13px;
  cursor: pointer;
}
.ext-back:hover {
  background: var(--bg-hover);
  color: var(--text-primary);
}
.ext-label {
  font-size: 14px;
  font-weight: 650;
  color: var(--text-primary);
}
.ext-src {
  font-size: 11px;
  color: var(--text-muted);
}
.ext-frame {
  flex: 1;
  width: 100%;
  border: none;
  background: transparent;
}
</style>
