<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useConfigStore } from '@/stores/config'
import { useExclusivePopup } from '@/composables/useExclusivePopup'

const { t } = useI18n()
const config = useConfigStore()
const open = ref(false)

/** 浮层互斥：本浮层打开时关闭 model/mode 悬浮窗 */
const { broadcast } = useExclusivePopup('perm', () => (open.value = false))
function toggle() {
  open.value = !open.value
  if (open.value) broadcast()
}

function onDocClick() {
  open.value = false
}
onMounted(() => document.addEventListener('click', onDocClick))
onBeforeUnmount(() => document.removeEventListener('click', onDocClick))

/** 读写权限两档（仅操作模式下出现）：每次询问（默认）/ 完全访问 */
type Perm = 'ask_every' | 'full'
const PERMS: { key: Perm; icon: string; name: string; desc: string }[] = [
  { key: 'ask_every', icon: 'triangle-alert', name: t('input.permAskEvery'), desc: t('input.permAskEveryDesc') },
  { key: 'full', icon: 'bolt', name: t('input.permFull'), desc: t('input.permFullDesc') },
]
const ICONS: Record<Perm, string> = { ask_every: 'triangle-alert', full: 'bolt' }

function pick(p: Perm) {
  config.setPerm(p)
  open.value = false
}
</script>

<template>
  <!-- 读写权限切换（操作模式专属）：ghost chip + 上拉菜单，规格对齐 ModeSelector -->
  <div class="mode-selector perm-selector" :class="{ open }" :title="t('input.permTitle2')" @click.stop="toggle">
    <!-- trigger 图标走 GIcon 字形（triangle-alert/bolt 是 sprite 名，fas 类不存在会渲染空白） -->
    <GIcon :name="ICONS[config.perm as Perm] || 'triangle-alert'" class="mode-icon" />
    <span class="mode-name">{{ PERMS.find((p) => p.key === config.perm)?.name || t('input.permAskEvery') }}</span>
    <GIcon name="chevron-down" class="mode-arrow" />
    <div class="mode-dropdown" v-show="open">
      <div
        v-for="p in PERMS"
        :key="p.key"
        class="mode-dropdown-item"
        :class="{ active: config.perm === p.key }"
        @click.stop="pick(p.key)"
      >
        <GIcon :name="ICONS[p.key]" class="item-icon" />
        <span class="item-body">
          <span class="item-name">
            {{ p.name }}
            <GIcon v-if="config.perm === p.key" name="check" class="check-icon" />
          </span>
          <span class="item-desc">{{ p.desc }}</span>
        </span>
      </div>
    </div>
  </div>
</template>
