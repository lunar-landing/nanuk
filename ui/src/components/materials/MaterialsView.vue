<script setup lang="ts">
import { useMaterialsStore } from '@/stores/materials'
import MaterialListPage from './MaterialListPage.vue'
import MaterialDetailPage from './MaterialDetailPage.vue'

/**
 * 资料整栏视图（聊天区 + 工作区面板之上的覆盖层，双页结构）：
 * 列表页（全部资料卡片）⇄ 详情页（文章树 + 预览阅读区）。
 * 入口在侧栏底部「设置」右侧小图标钮；上传/失败汇总走全局 toast（stores/ui）。
 */
const materials = useMaterialsStore()
</script>

<template>
  <section v-if="materials.open" class="materials-view">
    <MaterialListPage v-if="!materials.currentId" />
    <MaterialDetailPage v-else />
  </section>
</template>

<style scoped>
.materials-view {
  position: absolute;
  inset: 0;
  z-index: 45;
  background: var(--bg-content, var(--bg-app));
}
</style>
