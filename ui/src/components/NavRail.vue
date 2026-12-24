<script setup lang="ts">
import { computed } from 'vue'
import GIcon from '@/components/icons/GIcon.vue'
import { useSettingsStore } from '@/stores/settings'
import { usePluginsStore, PLUGINS_HUB_ID } from '@/stores/plugins'
import { useUiStore } from '@/stores/ui'
import { useResourceCenterStore } from '@/stores/resourceCenter'
import { uiModules } from '@/modules'

/**
 * 左侧 60px 导航栏（plugin-spec 坑位 1）：工作台 + 内置模块 + 图钉插件 + 插件中心 + 设置。
 * 外部界面型插件默认收敛到「插件」中心页（二级页列出全部插件入口）；
 * 用户图钉固定后升格为导航栏独立入口（Codex 同款模式：默认收敛 + 图钉提升）。
 * 互斥规则：同时只开一个整栏视图；设置 = 菜单底部双态切换。
 */
const settings = useSettingsStore()
const ui = useUiStore()
const plugins = usePluginsStore()
const resources = useResourceCenterStore()

/** 内置模块入口（插件停用即卸） */
const builtinEntries = computed(() =>
  uiModules
    .filter((m) => plugins.isEnabled(m.id))
    .map((m) => ({ id: m.id, icon: m.icon, label: m.label })),
)
/** 图钉固定的条目（内置模块 + 外部界面型插件混合，按图钉顺序；停用即卸） */
const pinnedEntries = computed(() =>
  plugins.pinned
    .map((id) => {
      const builtin = uiModules.find((m) => m.id === id)
      if (builtin && plugins.isEnabled(id)) {
        return { id, icon: builtin.icon, label: builtin.label }
      }
      const ext = plugins.external.find((p) => p.id === id && p.enabled && p.ui)
      if (ext) {
        return { id, icon: ext.ui?.icon || 'puzzle', label: ext.ui?.label || ext.name }
      }
      return null
    })
    .filter((x): x is { id: string; icon: string; label: string } => !!x),
)
/** 全部导航项：工作台 + 图钉条目 + 插件中心 */
const navItems = computed(() => [
  { id: 'workbench', icon: 'panel', label: '工作台' },
  ...pinnedEntries.value,
  { id: PLUGINS_HUB_ID, icon: 'puzzle', label: '插件' },
  { id: 'resource-center', icon: 'store', label: '资源中心' },
])

/** 导航栏右缘分隔线：插件中心/设置页等「菜单+内容」页显示（与左菜单列区分）；
 * 仅在外部插件全屏视图或内置模块整栏打开时隐藏 */
const railBleed = computed(() => {
  if (plugins.hubOpen || settings.open) return false
  if (plugins.externalOpenId) return true
  return uiModules.some((m) => m.isOpen() && plugins.isEnabled(m.id))
})

/** 是否停留在工作台（无任何整栏覆盖视图打开） */
const onWorkbench = () =>
  !settings.open &&
  !plugins.hubOpen &&
  !plugins.externalOpenId &&
  !builtinEntries.value.some((m) => uiModules.find((x) => x.id === m.id)?.isOpen())

function isActive(id: string): boolean {
  if (id === 'workbench') return onWorkbench()
  if (id === 'resource-center') return resources.open
  if (id === PLUGINS_HUB_ID) return plugins.hubOpen
  if (plugins.externalOpenId === id) return true
  return uiModules.find((m) => m.id === id)?.isOpen() ?? false
}

function go(id: string) {
  // 坑位互斥：先收起全部整栏覆盖
  settings.close()
  resources.close()
  uiModules.forEach((m) => m.close())
  plugins.closeExternal()
  plugins.closeHub()
  if (id === 'workbench') return
  if (id === 'resource-center') {
    resources.show()
    return
  }
  if (id === PLUGINS_HUB_ID) {
    plugins.openHub()
    return
  }
  const builtin = uiModules.find((m) => m.id === id)
  if (builtin) {
    builtin.open()
    return
  }
  // 图钉固定的外部界面型插件：直达其整栏视图
  if (pinnedEntries.value.some((e) => e.id === id)) {
    plugins.openExternal(id)
  }
}

/** 设置（菜单底部）：双态切换——开设置模式 / 返回工作台；
 * 有待装新版本时直达关于页（原侧栏入口的升级感知行为迁入） */
function toggleSettings() {
  if (settings.open) {
    settings.close()
  } else {
    resources.close()
    if (ui.updateAvailable) settings.tab = 'about'
    settings.show()
  }
}
</script>

<template>
  <nav
    class="nav-rail"
    :class="{ 'rail-bleed': railBleed }"
  >
    <button
      v-for="it in navItems"
      :key="it.id"
      class="rail-item"
      :class="{ active: isActive(it.id) }"
      :title="it.label"
      @click="go(it.id)"
    >
      <GIcon :name="it.icon" class="rail-ico" />
    </button>

    <button
      class="rail-item rail-settings"
      :class="{ active: settings.open }"
      title="设置"
      @click="toggleSettings"
    >
      <span class="rail-ico-wrap">
        <GIcon name="settings" class="rail-ico" />
        <span v-if="ui.updateAvailable && !settings.open" class="rail-dot"></span>
      </span>
    </button>
  </nav>
</template>
