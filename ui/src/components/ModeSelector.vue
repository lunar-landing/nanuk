<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useConfigStore } from '@/stores/config'
import { useExclusivePopup } from '@/composables/useExclusivePopup'

const { t } = useI18n()
const config = useConfigStore()
const open = ref(false)

/** 浮层互斥：本浮层打开时关闭 model/perm 悬浮窗 */
const { broadcast } = useExclusivePopup('mode', () => (open.value = false))
function toggle() {
  open.value = !open.value
  if (open.value) broadcast()
}

function onDocClick() {
  open.value = false
}
onMounted(() => document.addEventListener('click', onDocClick))
onBeforeUnmount(() => document.removeEventListener('click', onDocClick))

/** 模式两档：操作模式（读写权限另由 PermSelector 管）/ 只读问答 */
function pick(mode: 'operation' | 'readonly') {
  config.setMode(mode)
  open.value = false
}
</script>

<template>
  <!-- 会话模式切换：ghost chip + 上拉菜单。chip 对齐 model-selector，浮层规格对齐 model-dropdown/slash-menu；
       着色规则：当前选中恒为主题强调色（--accent，日间近黑/夜间近白），未选中恒灰。菜单项带一行说明，新手引导内建 -->
  <div class="mode-selector" :class="{ open }" :title="t('input.modeTitle')" @click.stop="toggle">
    <i class="fas mode-icon" :class="config.mode === 'readonly' ? 'fa-comment' : 'fa-bolt'"></i>
    <span class="mode-name">{{ config.mode === 'readonly' ? t('input.modeAsk') : t('input.modeOperation') }}</span>
    <GIcon name="chevron-down" class="mode-arrow" />
    <div class="mode-dropdown" v-show="open">
      <div class="mode-dropdown-item" :class="{ active: config.mode !== 'readonly' }" @click.stop="pick('operation')">
        <GIcon name="bolt" class="item-icon" />
        <span class="item-body">
          <span class="item-name">
            {{ t('input.modeOperation') }}
            <GIcon name="check" class="check-icon" />
          </span>
          <span class="item-desc">{{ t('input.modeOperationDesc') }}</span>
        </span>
      </div>
      <div class="mode-dropdown-item" :class="{ active: config.mode === 'readonly' }" @click.stop="pick('readonly')">
        <GIcon name="chat" class="item-icon" />
        <span class="item-body">
          <span class="item-name">
            {{ t('input.modeAsk') }}
            <GIcon name="check" class="check-icon" />
          </span>
          <span class="item-desc">{{ t('input.modeAskDesc') }}</span>
        </span>
      </div>
    </div>
  </div>
</template>
