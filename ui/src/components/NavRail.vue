<script setup lang="ts">
import { computed } from 'vue'
import GIcon from '@/components/icons/GIcon.vue'
import { useSettingsStore } from '@/stores/settings'
import { useMaterialsStore } from '@/stores/materials'
import { useSchedulesStore } from '@/stores/schedules'
import { useUiStore } from '@/stores/ui'

/**
 * 左侧 60px 导航栏：功能入口逐个上架（工作台 / 设置，后续逐个追加）。
 * 工作台 = 主工作视图（聊天 + 工作区），点击收起设置/资料/任务整栏覆盖；
 * 设置 = 菜单底部双态切换（开设置模式 / 返回工作台，原侧栏底部入口迁入），
 * 更新可用绿点钉在图标右上角。
 */
const settings = useSettingsStore()
const materials = useMaterialsStore()
const sched = useSchedulesStore()
const ui = useUiStore()

/** 导航项注册表：新增功能入口在此逐个追加 */
const items = [
  { id: 'workbench', icon: 'panel', label: '工作台' },
  { id: 'needsme', icon: 'bell', label: '需要我' },
  { id: 'schedules', icon: 'clock', label: '自动化' },
  { id: 'materials', icon: 'book', label: '资料库' },
]

/** 是否停留在工作台（无任何整栏覆盖视图打开） */
const onWorkbench = computed(() => !settings.open && !materials.open && !sched.open && !ui.needsmeOpen)

function isActive(id: string): boolean {
  if (id === 'workbench') return onWorkbench.value
  if (id === 'needsme') return ui.needsmeOpen
  if (id === 'schedules') return sched.open
  if (id === 'materials') return materials.open
  return false
}

function go(id: string) {
  // 互斥收起其余整栏视图（设置/资料/任务/需要我）
  if (id !== 'workbench') settings.close()
  if (id !== 'needsme') ui.closeNeedsMe()
  if (id !== 'schedules') sched.closeView()
  if (id !== 'materials') materials.closeView()
  if (id === 'needsme') ui.openNeedsMe()
  if (id === 'schedules') sched.openView()
  if (id === 'materials') materials.openView()
}

/** 设置（菜单底部）：双态切换——开设置模式 / 返回工作台；
 * 有待装新版本时直达关于页（原侧栏入口的升级感知行为迁入） */
function toggleSettings() {
  if (settings.open) {
    settings.close()
  } else {
    if (ui.updateAvailable) settings.tab = 'about'
    settings.show()
  }
}
</script>

<template>
  <nav
    class="nav-rail"
    :class="{ 'rail-bleed': sched.open || materials.open || ui.needsmeOpen }"
  >
    <button
      v-for="it in items"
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
