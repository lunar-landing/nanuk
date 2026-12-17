<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { archiveUnboundSessions, getArchivedOverview } from '@/api/chat'
import { useSessionStore } from '@/stores/session'
import { useWorkspaceStore } from '@/stores/workspace'
import { useUiStore } from '@/stores/ui'
import { relTime, sessionRowTime, pathBaseName } from '@/utils/format'
import type { ArchivedOverview, ArchivedWorkspace, ChatSession } from '@/types'

/**
 * 归档管理（设置 → 归档）：已归档项目 / 已归档会话两节平铺行列表。
 * 归档 = 非破坏式删除：数据本体保留，列表与侧栏隐藏；此处恢复即回原处。
 * 项目恢复 → 其绑定会话随组回到侧栏；会话恢复 → 回会话列表（若所属项目仍归档则仍随项目隐藏）。
 */
const { t } = useI18n()
const sessionStore = useSessionStore()
const ws = useWorkspaceStore()

const overview = ref<ArchivedOverview | null>(null)
const loading = ref(true)
const loadError = ref('')
const restoring = ref('')
const batching = ref(false)

const workspaces = computed(() => overview.value?.workspaces ?? [])
const sessions = computed(() => overview.value?.sessions ?? [])
const totalCount = computed(() => workspaces.value.length + sessions.value.length)
/** 未绑定会话数（侧栏默认视图已滤掉已归档，剩 workspace 为空的散会话） */
const unboundCount = computed(() => sessionStore.sessions.filter((s) => !s.workspace).length)

async function load() {
  loading.value = true
  loadError.value = ''
  try {
    overview.value = await getArchivedOverview()
  } catch (e) {
    loadError.value = e instanceof Error ? e.message : String(e)
  } finally {
    loading.value = false
  }
}
onMounted(load)

/** 批量归档未绑定会话：一次收纳散会话，非破坏式，本页即可恢复 */
async function archiveUnbound() {
  if (batching.value || !unboundCount.value) return
  const ok = await useUiStore().confirm({
    title: t('archive.batchUnboundConfirm', { n: unboundCount.value }),
    confirmText: t('archive.batchUnbound', { n: unboundCount.value }),
  })
  if (!ok) return
  batching.value = true
  try {
    const r = await archiveUnboundSessions()
    await sessionStore.loadSessions()
    await load()
    useUiStore().success(t('archive.batchUnboundDone', { n: r.archived }))
  } catch (e) {
    useUiStore().error(e instanceof Error ? e.message : String(e))
  } finally {
    batching.value = false
  }
}

/** 恢复项目：最近列表回归 + 绑定会话回侧栏 */
async function restoreWorkspace(item: ArchivedWorkspace) {
  if (restoring.value) return
  restoring.value = `ws:${item.path}`
  try {
    await ws.restoreWorkspace(item.path)
    await sessionStore.loadSessions()
    await load()
    useUiStore().success(t('archive.restored', { name: item.name }))
  } catch (e) {
    useUiStore().error(e instanceof Error ? e.message : String(e))
  } finally {
    restoring.value = ''
  }
}

/** 恢复会话：清标记回会话列表 */
async function restoreSession(s: ChatSession) {
  if (restoring.value) return
  restoring.value = `sid:${s.id}`
  try {
    await sessionStore.restoreSession(s.id)
    await load()
    useUiStore().success(t('archive.restored', { name: s.title }))
  } catch (e) {
    useUiStore().error(e instanceof Error ? e.message : String(e))
  } finally {
    restoring.value = ''
  }
}
</script>

<template>
  <section class="archive-view">
    <header class="av-head">
      <div class="av-title-row">
        <h1>{{ t('archive.title') }}</h1>
        <span class="av-count">{{ totalCount }} {{ t('archive.items') }}</span>
        <span class="spring"></span>
        <button
          v-if="unboundCount > 0"
          type="button"
          class="av-batch"
          :disabled="batching"
          @click="archiveUnbound"
        >
          <i v-if="batching" class="fas fa-circle-notch fa-spin"></i>
          <GIcon v-else name="archive" />
          {{ t('archive.batchUnbound', { n: unboundCount }) }}
        </button>
        <button type="button" class="av-icon" :title="t('archive.refreshHint')" @click="load()">
          <i class="fas" :class="loading ? 'fa-circle-notch fa-spin' : 'fa-rotate'"></i>
        </button>
      </div>
      <div class="av-sub">{{ t('archive.sub') }}</div>
    </header>

    <div class="av-body">
      <div v-if="loading && !overview" class="av-empty">
        <GIcon name="spinner" spin />
      </div>
      <div v-else-if="loadError" class="av-empty">
        <GIcon name="triangle-alert" />
        <div class="ave-title">{{ t('archive.loadFailed') }}</div>
        <div class="ave-hint">{{ loadError }}</div>
      </div>
      <div v-else-if="!totalCount" class="av-empty av-empty-hero">
        <span class="ave-art"><GIcon name="archive" /></span>
        <div class="ave-title">{{ t('archive.emptyTitle') }}</div>
        <div class="ave-hint">{{ t('archive.emptyHint') }}</div>
      </div>
      <template v-else>
        <!-- ===== 已归档项目 ===== -->
        <section v-if="workspaces.length" class="av-sec">
          <div class="av-sec-head">
            <GIcon name="folder" />
            <span>{{ t('archive.secWorkspaces') }}</span>
            <span class="n">{{ workspaces.length }}</span>
          </div>
          <ul class="av-list">
            <li v-for="item in workspaces" :key="item.path" class="av-row">
              <span class="av-tile"><GIcon name="folder" /></span>
              <div class="av-meta">
                <div class="av-nm">
                  {{ item.name }}
                  <span v-if="!item.exists" class="av-tag missing">{{ t('archive.missing') }}</span>
                </div>
                <div class="av-pt" :title="item.path">{{ item.path }}</div>
              </div>
              <span class="av-chip"><GIcon name="chat" />{{ t('archive.sessionCount', { n: item.sessionCount }) }}</span>
              <span class="av-time">{{ relTime(item.archivedAt) }}</span>
              <button
                type="button"
                class="av-restore"
                :disabled="restoring === `ws:${item.path}`"
                @click="restoreWorkspace(item)"
              >
                <i v-if="restoring === `ws:${item.path}`" class="fas fa-circle-notch fa-spin"></i>
                <GIcon v-else name="archive-restore" />
                {{ t('archive.restore') }}
              </button>
            </li>
          </ul>
        </section>

        <!-- ===== 已归档会话 ===== -->
        <section v-if="sessions.length" class="av-sec">
          <div class="av-sec-head">
            <GIcon name="chat" />
            <span>{{ t('archive.secSessions') }}</span>
            <span class="n">{{ sessions.length }}</span>
          </div>
          <ul class="av-list">
            <li v-for="s in sessions" :key="s.id" class="av-row">
              <span class="av-tile"><GIcon name="chat" /></span>
              <div class="av-meta">
                <div class="av-nm">{{ s.title }}</div>
                <div class="av-pt">{{ s.workspace ? pathBaseName(s.workspace) : t('archive.noWorkspace') }}</div>
              </div>
              <span class="av-time">{{ sessionRowTime(s.archivedAt) }}</span>
              <button
                type="button"
                class="av-restore"
                :disabled="restoring === `sid:${s.id}`"
                @click="restoreSession(s)"
              >
                <i v-if="restoring === `sid:${s.id}`" class="fas fa-circle-notch fa-spin"></i>
                <GIcon v-else name="archive-restore" />
                {{ t('archive.restore') }}
              </button>
            </li>
          </ul>
        </section>
      </template>
    </div>
  </section>
</template>

<style scoped>
/* ===== 整栏内嵌面板（与技能/记忆页同口径：高度交 settings-body 的 flex 子项） ===== */
.archive-view {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
}

/* ===== 页头（大标题式，对齐技能页 kv-head 规格） ===== */
.av-head {
  flex-shrink: 0;
  padding-bottom: 14px;
  border-bottom: 1px solid var(--border-color);
}
.av-title-row {
  display: flex;
  align-items: flex-end;
  gap: 10px;
}
.av-title-row h1 {
  margin: 0;
  font-size: 24px;
  font-weight: 650;
  letter-spacing: -0.02em;
  line-height: 1.2;
  color: var(--text-primary);
}
.av-count {
  font-family: 'JetBrains Mono', 'Fira Code', monospace;
  font-size: 11.5px;
  color: var(--text-muted);
  margin-bottom: 5px;
}
.spring {
  flex: 1;
}
.av-icon {
  width: 28px;
  height: 28px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border: none;
  border-radius: 8px;
  background: transparent;
  color: var(--text-muted);
  cursor: pointer;
  transition: background 0.15s ease, color 0.15s ease;
}
.av-icon:hover {
  background: var(--bg-hover);
  color: var(--text-primary);
}
.av-icon i {
  font-size: 12.5px;
}
.av-batch {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  height: 28px;
  padding: 0 12px;
  border: 1px solid var(--border-color);
  border-radius: 7px;
  background: transparent;
  color: var(--text-secondary);
  font-size: 11.5px;
  font-weight: 550;
  font-family: inherit;
  cursor: pointer;
  transition: all 0.15s ease;
}
.av-batch:hover {
  color: var(--mat-accent);
  border-color: var(--mat-accent);
  background: var(--mat-accent-wash);
}
.av-batch:disabled {
  opacity: 0.55;
  cursor: default;
}
.av-batch .g-icon {
  font-size: 12px;
}
.av-batch i {
  font-size: 11px;
}
.av-sub {
  margin-top: 8px;
  font-size: 11.5px;
  color: var(--text-muted);
  line-height: 1.6;
}

/* ===== 主体：平铺行列表 ===== */
.av-body {
  flex: 1;
  overflow-y: auto;
  padding: 18px 0 24px;
  display: flex;
  flex-direction: column;
  gap: 22px;
}
.av-sec-head {
  display: flex;
  align-items: center;
  gap: 7px;
  font-size: 12px;
  font-weight: 650;
  color: var(--text-secondary);
  margin-bottom: 9px;
}
.av-sec-head .g-icon {
  font-size: 13px;
  color: var(--text-muted);
}
.av-sec-head .n {
  font-family: 'JetBrains Mono', 'Fira Code', monospace;
  font-size: 10.5px;
  color: var(--text-muted);
  background: var(--mat-wash);
  border-radius: 5px;
  padding: 1px 7px;
}
.av-list {
  list-style: none;
  margin: 0;
  padding: 0;
  border: 1px solid var(--border-color);
  border-radius: 12px;
  background: var(--bg-surface);
  overflow: hidden;
}
.av-row {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 11px 14px;
  transition: background 0.13s ease;
}
.av-row + .av-row {
  border-top: 1px solid var(--border-color);
}
.av-row:hover {
  background: var(--bg-hover);
}
.av-tile {
  width: 30px;
  height: 30px;
  border-radius: 8px;
  background: var(--mat-accent-wash);
  color: var(--mat-accent);
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: 13px;
  flex-shrink: 0;
}
.av-meta {
  flex: 1;
  min-width: 0;
}
.av-nm {
  font-size: 12.5px;
  font-weight: 600;
  color: var(--text-primary);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.av-pt {
  margin-top: 2px;
  font-family: 'JetBrains Mono', 'Fira Code', monospace;
  font-size: 10.5px;
  color: var(--text-muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.av-tag {
  display: inline-block;
  vertical-align: 1px;
  margin-left: 7px;
  font-size: 9.5px;
  font-weight: 600;
  border-radius: 5px;
  padding: 1px 6px;
}
.av-tag.missing {
  color: var(--error);
  background: color-mix(in srgb, var(--error) 12%, transparent);
}
.av-chip {
  flex-shrink: 0;
  display: inline-flex;
  align-items: center;
  gap: 4px;
  font-family: 'JetBrains Mono', 'Fira Code', monospace;
  font-size: 10px;
  color: var(--text-muted);
  background: var(--mat-wash);
  border-radius: 5px;
  padding: 2px 7px;
}
.av-chip .g-icon {
  font-size: 9px;
}
.av-time {
  flex-shrink: 0;
  font-size: 10.5px;
  color: var(--text-muted);
  min-width: 52px;
  text-align: right;
}
.av-restore {
  flex-shrink: 0;
  display: inline-flex;
  align-items: center;
  gap: 6px;
  height: 28px;
  padding: 0 12px;
  border: 1px solid var(--border-color);
  border-radius: 7px;
  background: transparent;
  color: var(--text-secondary);
  font-size: 11.5px;
  font-weight: 550;
  font-family: inherit;
  cursor: pointer;
  transition: all 0.15s ease;
}
.av-restore:hover {
  color: var(--mat-accent);
  border-color: var(--mat-accent);
  background: var(--mat-accent-wash);
}
.av-restore:disabled {
  opacity: 0.55;
  cursor: default;
}
.av-restore .g-icon {
  font-size: 12px;
}
.av-restore i {
  font-size: 11px;
}

/* ===== 空态 ===== */
.av-empty {
  flex: 1;
  min-height: 240px;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  text-align: center;
  color: var(--text-muted);
  font-size: 12px;
  line-height: 1.9;
  padding: 24px;
}
.ave-art {
  width: 52px;
  height: 52px;
  border-radius: 14px;
  background: var(--mat-accent-wash);
  color: var(--mat-accent);
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: 24px;
  margin-bottom: 14px;
}
.ave-title {
  font-size: 15px;
  font-weight: 600;
  color: var(--text-primary);
}
.ave-hint {
  color: var(--text-secondary);
  font-size: 12.5px;
  line-height: 1.85;
  max-width: 420px;
  margin: 4px auto 0;
}
</style>