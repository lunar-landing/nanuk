<script setup lang="ts">
/**
 * 记忆列表（记忆迁入设置后的管理视图之一，与图谱可切换）：
 * 按 全局 / 各项目 分组平铺——一个项目一组、组头即项目名，当前项目置顶带「使用中」标记；
 * 行 = 内容 + 类型 chip + 启停开关 + 编辑/删除（作用域由组头表达，行内不再重复）。
 * 动作全部走 memory store（toggleEnabled/openEdit/remove），与图谱/浮层零 props 联动。
 */
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { useMemoryStore } from '@/stores/memory'
import { useUiStore } from '@/stores/ui'
import { sessionRowTime } from '@/utils/format'
import type { Memory } from '@/types'

const mem = useMemoryStore()
const { t } = useI18n()

/** v2 过滤（父组件 MemoryView 持有状态）：类型分段 + 页头搜索（内容匹配） */
const props = defineProps<{ query?: string; filterType?: 'all' | 'preference' | 'project' }>()

const groups = computed(() => {
  const q = (props.query ?? '').trim().toLowerCase()
  const ft = props.filterType ?? 'all'
  const pass = (m: Memory) => (ft === 'all' || m.type === ft) && (!q || m.content.toLowerCase().includes(q))
  const g: { key: string; label: string; items: Memory[]; current: boolean }[] = []
  const glob = mem.globalMemories.filter(pass)
  if (glob.length) g.push({ key: 'global', label: t('mem.hubGlobal'), items: glob, current: false })
  for (const p of mem.projectGroups) {
    const items = p.memories.filter(pass)
    if (items.length) g.push({ key: p.scope, label: p.name, items, current: p.current })
  }
  return g
})

async function onDelete(m: Memory) {
  const ui = useUiStore()
  const ok = await ui.confirm({
    title: t('mem.deleteConfirm'),
    danger: true,
    confirmText: t('common.delete'),
  })
  if (!ok) return
  try {
    await mem.remove(m.id)
  } catch (e) {
    ui.error(e instanceof Error ? e.message : String(e))
  }
}
</script>

<template>
  <div class="ml-wrap">
    <div v-if="!mem.list.length" class="ml-empty">
      <i class="far fa-lightbulb"></i>
      <div class="t">{{ t('mem.emptyTitle') }}</div>
      <div class="s">{{ t('mem.emptySub') }}</div>
      <button type="button" class="ml-add" @click="mem.openCreate()">
        <GIcon name="plus" />{{ t('mem.emptyAddFirst') }}
      </button>
    </div>

    <template v-else>
      <div v-if="!groups.length" class="ml-nomatch">{{ t('mem.noMatch') }}</div>
      <section v-for="g in groups" :key="g.key" class="ml-group">
        <div class="ml-group-head">
          {{ g.label }}
          <span v-if="g.current" class="cur">{{ t('switcher.inUse') }}</span>
          <span class="n">{{ g.items.length }}</span>
        </div>
        <ul class="ml-rows">
          <li v-for="m in g.items" :key="m.id" class="ml-row" :class="{ off: !m.enabled }">
            <div class="ml-main">
              <div class="ml-content">{{ m.content }}</div>
              <div class="ml-meta">
                <span class="chip type" :class="m.type">
                  {{ m.type === 'preference' ? t('mem.typePreference') : t('mem.typeProject') }}
                </span>
                <span v-if="!m.enabled" class="chip off">{{ t('mem.legendDisabled') }}</span>
                <span class="ml-src">{{ m.source }}</span>
                <span class="ml-time">{{ sessionRowTime(m.modifiedAt) }}</span>
                <span v-for="(l, i) in m.links" :key="i" class="chip ml-link">{{ l.rel }} · {{ l.to }}</span>
              </div>
            </div>
            <div class="ml-acts">
              <label
                class="toggle-switch"
                :title="m.enabled ? t('settings.disableTip') : t('settings.enableTip')"
                @click.stop
              >
                <input type="checkbox" :checked="m.enabled" tabindex="-1" @change="mem.toggleEnabled(m)" />
                <span class="toggle-slider"></span>
              </label>
              <button type="button" class="ml-ia" :title="t('mem.actionEdit')" @click="mem.openEdit(m.id)">
                <GIcon name="pen" />
              </button>
              <button type="button" class="ml-ia danger" :title="t('mem.actionDelete')" @click="onDelete(m)">
                <GIcon name="trash" />
              </button>
            </div>
          </li>
        </ul>
      </section>
    </template>
  </div>
</template>

<style scoped>
.ml-wrap {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding-bottom: 16px;
}
.ml-group + .ml-group {
  margin-top: 20px;
}
.ml-group-head {
  display: flex;
  align-items: center;
  gap: 7px;
  font-size: 11px;
  font-weight: 600;
  letter-spacing: 0.4px;
  color: var(--text-muted);
  min-height: 28px;
  padding: 2px 10px 8px;
}
.ml-group-head .n {
  font-family: 'JetBrains Mono', Consolas, monospace;
  font-weight: 400;
  font-size: 10px;
  padding: 2px 6px;
  border-radius: var(--radius-full);
  background: var(--bg-hover);
}
/* 当前项目标记：组头级小胶囊（与绑定菜单「使用中」同语义） */
.ml-group-head .cur {
  font-size: 9.5px;
  font-weight: 550;
  padding: 2px 7px;
  border-radius: var(--radius-full);
  color: var(--mat-accent);
  background: var(--mat-accent-wash);
}
.ml-rows {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.ml-row {
  display: flex;
  align-items: center;
  gap: 12px;
  min-height: 64px;
  padding: 11px 12px;
  border: 1px solid var(--border-color);
  border-radius: var(--radius-lg);
  background: var(--bg-card);
  transition: opacity 0.15s ease, border-color 0.15s ease, background 0.15s ease, box-shadow 0.15s ease;
}
.ml-row:hover {
  border-color: color-mix(in srgb, var(--text-muted) 52%, var(--border-color));
  background: var(--bg-hover);
  box-shadow: 0 3px 12px rgba(0, 0, 0, 0.06);
}
.ml-row.off .ml-content {
  color: var(--text-muted);
  text-decoration: line-through;
  text-decoration-color: var(--text-muted);
}
.ml-main {
  flex: 1;
  min-width: 0;
}
.ml-content {
  font-size: 12.5px;
  line-height: 1.6;
  color: var(--text-primary);
  word-break: break-word;
}
.ml-meta {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px;
  row-gap: 4px;
  margin-top: 5px;
}
.chip {
  font-size: 10px;
  line-height: 1;
  padding: 3px 8px;
  border-radius: var(--radius-full);
  color: var(--text-secondary);
  background: var(--bg-hover);
  white-space: nowrap;
}
.chip.type.preference {
  color: var(--mat-accent);
  background: var(--mat-accent-wash);
}
.chip.type.project {
  color: var(--text-primary);
  background: var(--bg-active);
}
.chip.off {
  color: var(--text-muted);
  border: 1px dashed var(--text-muted);
  background: transparent;
}
/* v2 行内 meta：来源/时间弱化小字，links 胶囊 */
.ml-src {
  font-size: 10.5px;
  color: var(--text-muted);
  white-space: nowrap;
}
.ml-time {
  font-family: 'JetBrains Mono', Consolas, monospace;
  font-size: 10px;
  color: var(--text-muted);
  white-space: nowrap;
}
.ml-link {
  color: var(--text-secondary);
}
.ml-nomatch {
  padding: 26px 0;
  text-align: center;
  font-size: 12px;
  color: var(--text-muted);
}
.ml-acts {
  display: flex;
  align-items: center;
  gap: 4px;
  flex-shrink: 0;
}
.ml-ia {
  width: 28px;
  height: 28px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border: none;
  background: transparent;
  border-radius: var(--radius-sm);
  color: var(--text-secondary);
  font-size: 12px;
  cursor: pointer;
  transition: background 0.15s ease, color 0.15s ease;
}
.ml-ia:hover {
  background: var(--bg-hover);
  color: var(--text-primary);
}
.ml-ia.danger:hover {
  color: var(--error);
}
.ml-empty {
  height: 100%;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 8px;
  color: var(--text-muted);
  text-align: center;
  padding: 24px;
}
.ml-empty i {
  font-size: 26px;
  opacity: 0.55;
}
.ml-empty .t {
  font-size: 13px;
  font-weight: 600;
  color: var(--text-secondary);
}
.ml-empty .s {
  font-size: 11.5px;
  line-height: 1.7;
  max-width: 380px;
}
.ml-add {
  margin-top: 8px;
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
  transition: opacity 0.16s ease;
}
.ml-add:hover {
  opacity: 0.86;
}
</style>
