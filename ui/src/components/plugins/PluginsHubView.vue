<script setup lang="ts">
import { computed, onMounted, watch } from 'vue'
import GIcon from '@/components/icons/GIcon.vue'
import { usePluginsStore } from '@/stores/plugins'
import { useSettingsStore } from '@/stores/settings'
import { uiModules } from '@/modules'
import { onPluginFrameLoad } from '@/utils/pluginTheme'

/**
 * 插件中心（plugin-spec 坑位 1 · 二级菜单页）：内置模块与外部界面型插件统一收敛于此。
 * 右内容区 = 选中条目的页面（内置 → 模块视图组件；外部 → iframe 插件页）。
 * 左菜单由 SidebarArea 插件分支承载（与设置菜单同一容器）；图钉开关在菜单条目上。
 */
const plugins = usePluginsStore()
const settings = useSettingsStore()

const externalItems = computed(() => plugins.external.filter((p) => p.enabled && p.ui))

const selectedId = computed(() => plugins.hubSelectedId)
const selectedBuiltin = computed(() => uiModules.find((m) => m.id === selectedId.value && plugins.isEnabled(m.id)) ?? null)
const selectedExternal = computed(() => externalItems.value.find((p) => p.id === selectedId.value) ?? null)

const iframeSrc = computed(() =>
  selectedExternal.value
    ? `/plugin-ui/${selectedExternal.value.id}/${(selectedExternal.value.ui?.entry || 'index.html').replace(/\\/g, '/').replace(/^\//, '')}`
    : '',
)

function openManager() {
  plugins.closeHub()
  settings.show('plugins')
}

const onFrameLoad = (e: Event) => onPluginFrameLoad(e)

// 选中项失效（停用/卸载）时回落第一个可用条目
watch(
  () => [plugins.external, plugins.pinned, plugins.modules] as const,
  () => {
    const builtinOk = uiModules.some((m) => m.id === selectedId.value && plugins.isEnabled(m.id))
    const externalOk = externalItems.value.some((p) => p.id === selectedId.value)
    if (!builtinOk && !externalOk) {
      const first = uiModules.find((m) => plugins.isEnabled(m.id))?.id ?? externalItems.value[0]?.id ?? ''
      plugins.selectHub(first)
    }
  },
)

onMounted(() => {
  if (!plugins.externalLoaded) void plugins.loadExternal()
})
</script>

<template>
  <section v-if="plugins.hubOpen" class="hub-pane">
    <!-- 右内容区：选中条目的页面（左菜单由 SidebarArea 插件分支承载，与设置菜单同一容器） -->
    <div class="hub-stage">
      <!-- 内置模块视图 -->
      <template v-if="selectedBuiltin">
        <div class="stage-wrap">
          <component :is="selectedBuiltin.view" />
        </div>
      </template>

      <!-- 外部插件 iframe -->
      <div v-else-if="selectedExternal" class="stage-wrap">
        <iframe :src="iframeSrc" class="stage-frame" data-nanuk-plugin :title="selectedExternal.ui?.label || selectedExternal.name" @load="onFrameLoad" />
      </div>

      <!-- 空态 -->
      <div v-else class="hub-empty">
        <GIcon name="puzzle" />
        <div>没有可显示的模块或插件</div>
        <button type="button" class="hub-install" @click="openManager">去安装插件</button>
      </div>
    </div>
  </section>
</template>

<style scoped>
.hub-pane {
  position: absolute;
  inset: 0;
  z-index: 5;
  /* 整页同一面板色（与菜单列/侧栏同源）：夜 #12151c 平涂，日侧栏同款渐变 */
  background: #12151c;
  display: flex;
  overflow: hidden;
}
body.light-theme .hub-pane {
  background: linear-gradient(180deg, #f3f5f8, #eaeef2);
}
/* 右内容区 */
.hub-stage {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
}
.stage-wrap {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  position: relative;
}
.stage-wrap > :deep(*) {
  flex: 1;
}
.stage-frame {
  flex: 1;
  width: 100%;
  border: none;
  /* 插件页未铺底色时透出宿主面：夜 #12151c，日白 */
  background: #12151c;
}
body.light-theme .stage-frame {
  background: #ffffff;
}
.hub-empty {
  flex: 1;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 8px;
  color: var(--text-muted);
  font-size: 12.5px;
}
.hub-empty svg {
  font-size: 30px;
  opacity: 0.7;
  margin-bottom: 6px;
}
.hub-install {
  margin-top: 10px;
  height: 32px;
  padding: 0 18px;
  border-radius: 9px;
  border: none;
  background: var(--accent, #8fb3d9);
  color: #0a0e14;
  font-family: inherit;
  font-size: 12.5px;
  font-weight: 600;
  cursor: pointer;
}
.hub-install:hover {
  opacity: 0.88;
}
</style>
