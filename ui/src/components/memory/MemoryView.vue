<script setup lang="ts">
/**
 * 记忆管理（设置弹窗「扩展 → 记忆」）：列表单视图。
 * 图谱视图已按拍板移除——径向画布对记忆量级与多项目场景不友好，
 * 列表的「全局 + 每项目一组（当前项目置顶标记）」分组已完整表达归属关系。
 * 新建/编辑浮层由 memory store 的 dialog 开合，挂在本视图内。挂载即拉数据。
 */
import { computed, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useMemoryStore } from '@/stores/memory'
import MemoryList from '@/components/memory/MemoryList.vue'
import MemoryDialog from '@/components/memory/MemoryDialog.vue'

const mem = useMemoryStore()
const { t } = useI18n()

/** v2 增强：页头搜索 + 类型分段过滤（前端内存过滤，传给 MemoryList） */
const query = ref('')
const filterType = ref<'all' | 'preference' | 'project'>('all')

/** 空库：页头统计归零 */
const isEmpty = computed(() => mem.list.length === 0)

/** 页头统计：总条数 · 全局 n · 项目组数（每项目一组，组数即有记忆的项目个数） */
const statLine = computed(() => {
  if (isEmpty.value) return t('mem.statEmpty')
  const parts = [t('mem.statTotal', { n: mem.list.length }), t('mem.statGlobal', { n: mem.globalMemories.length })]
  if (mem.projectGroups.length) parts.push(t('mem.statProjects', { n: mem.projectGroups.length }))
  return parts.join(' · ')
})

// 挂载即拉数据
onMounted(() => {
  void mem.load()
})
</script>

<template>
  <section class="memory-view">
    <!-- 页头：筛选、统计、搜索和新增统一在一行 -->
    <header class="mv-bar">
      <div class="mv-toolbar">
        <div class="mv-chips" role="tablist" :aria-label="t('mem.filterAll')">
          <button type="button" :class="{ on: filterType === 'all' }" @click="filterType = 'all'">{{ t('mem.filterAll') }}</button>
          <button type="button" :class="{ on: filterType === 'preference' }" @click="filterType = 'preference'">{{ t('mem.typePreference') }}</button>
          <button type="button" :class="{ on: filterType === 'project' }" @click="filterType = 'project'">{{ t('mem.typeProject') }}</button>
        </div>
        <span class="cnt">{{ statLine }}</span>
        <span class="spring"></span>
        <div class="mv-search">
          <GIcon name="search" />
          <input v-model="query" :placeholder="t('mem.searchPlaceholder')" spellcheck="false" />
        </div>
        <button class="mv-new" @click="mem.openCreate()"><GIcon name="plus" />{{ t('mem.add') }}</button>
      </div>
    </header>

    <div class="mv-body">
      <MemoryList :query="query" :filter-type="filterType" />
    </div>

    <MemoryDialog />
  </section>
</template>

<style scoped>
.memory-view {
  flex: 1;
  min-height: 0;
  position: relative; /* 浮层的定位基准 */
  display: flex;
  flex-direction: column;
}
/* 头带：内嵌设置面板后由 settings-body 兜外距 */
.mv-bar {
  padding: 0;
  flex: none;
  margin-bottom: 14px;
}
.mv-toolbar {
  display: flex;
  align-items: center;
  gap: 10px;
  width: 100%;
}
.spring {
  flex: 1;
}
.mv-bar .cnt {
  font-family: 'JetBrains Mono', Consolas, monospace;
  font-size: 10px;
  color: var(--text-muted);
  white-space: nowrap;
  flex-shrink: 0;
}
.mv-new {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  height: 30px;
  padding: 0 13px;
  border: none;
  border-radius: 9px;
  background: var(--text-primary);
  color: var(--bg-app);
  font-size: 12.5px;
  font-weight: 600;
  cursor: pointer;
  white-space: nowrap;
  flex-shrink: 0;
  transition: opacity 0.16s ease;
}
.mv-new:hover {
  opacity: 0.86;
}
.mv-body {
  flex: 1;
  display: flex;
  min-height: 0;
}
/* v2：页头搜索 + 类型分段 */
.mv-search {
  width: 220px;
  height: 30px;
  display: flex;
  align-items: center;
  gap: 6px;
  background: var(--bg-input);
  border: 1px solid var(--border-color);
  border-radius: 8px;
  padding: 0 10px;
  flex-shrink: 0;
}
.mv-search:focus-within {
  border-color: var(--accent);
}
.mv-search :deep(.g-icon) {
  width: 12px;
  height: 12px;
  color: var(--text-muted);
  flex-shrink: 0;
}
.mv-search input {
  flex: 1;
  min-width: 0;
  border: none;
  background: none;
  outline: none;
  color: var(--text-primary);
  font-size: 12px;
}
.mv-chips {
  display: flex;
  align-items: center;
  gap: 2px;
  padding: 3px;
  border-radius: 10px;
  background: var(--mat-wash);
  flex-shrink: 0;
}
.mv-chips button {
  border: none;
  background: transparent;
  color: var(--text-secondary);
  font-size: 11.5px;
  height: 30px;
  padding: 0 12px;
  border-radius: 8px;
  cursor: pointer;
  transition: background 0.15s ease, color 0.15s ease;
}
.mv-chips button:hover {
  background: var(--bg-hover);
}
.mv-chips button.on {
  background: var(--bg-surface);
  color: var(--text-primary);
  font-weight: 600;
  box-shadow: 0 1px 3px rgba(0, 0, 0, 0.08);
}
@media (max-width: 720px) {
  .mv-toolbar { flex-wrap: wrap; }
  .mv-toolbar .spring { display: none; }
  .mv-search { flex: 1; min-width: 160px; }
}
</style>
