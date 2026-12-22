<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useConfigStore } from '@/stores/config'
import { useExclusivePopup } from '@/composables/useExclusivePopup'

const { t } = useI18n()
const config = useConfigStore()
const open = ref(false)

/** 浮层互斥：本浮层打开时关闭 mode/perm 悬浮窗 */
const { broadcast } = useExclusivePopup('model', () => (open.value = false))
function toggle() {
  open.value = !open.value
  if (open.value) broadcast()
}

function onDocClick() {
  open.value = false
}
onMounted(() => document.addEventListener('click', onDocClick))
onBeforeUnmount(() => document.removeEventListener('click', onDocClick))

// 选中模型在新列表中不存在时回退默认（模型被删改名的保存场景，对齐旧 refreshModelSelector）
watch(
  () => config.models,
  (models) => {
    if (models.length && !models.some((m) => m.name === config.selectedModel)) {
      config.selectModel(config.defaultModel)
    }
  },
  { immediate: true },
)

const displayName = computed(() => config.selectedModel || t('model.notConfigured'))

function pick(name: string) {
  config.selectModel(name)
  open.value = false
}
</script>

<template>
  <!-- 点击切换下拉，点击外部关闭（document 委托；自身 @click.stop 防误关） -->
  <div class="model-selector" :class="{ open }" @click.stop="toggle">
    <span class="model-icon"></span>
    <span class="model-name">{{ displayName }}</span>
    <GIcon name="chevron-down" class="model-arrow" />
    <div class="model-dropdown" v-show="open">
      <div
        v-for="m in config.models"
        :key="m.name"
        class="model-dropdown-item"
        :class="{ active: m.name === config.selectedModel }"
        @click.stop="pick(m.name)"
      >
        <span>
          {{ m.name }}<span v-if="m.name === config.defaultModel" class="default-badge">{{ t('model.defaultBadge') }}</span>
        </span>
        <!-- 每行右侧深度思考三段开关：点击只改该模型档位（auto 不发参数走模型默认），不切换选中 -->
        <span class="thinking-seg" :title="t('model.thinking')" @click.stop>
          <button
            v-for="opt in (['auto', 'on', 'off'] as const)"
            :key="opt"
            class="thinking-opt"
            :class="{ active: (config.thinkingMap[m.name] ?? 'auto') === opt }"
            @click.stop="config.setThinking(m.name, opt)"
          >{{ t('model.thinking_' + opt) }}</button>
        </span>
      </div>
    </div>
  </div>
</template>
