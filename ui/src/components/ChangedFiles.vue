<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useSessionStore } from '@/stores/session'
import { useFileExistenceStore } from '@/stores/fileExistence'
import { useWorkspaceStore } from '@/stores/workspace'
import { useUiStore } from '@/stores/ui'
import { getUndoMessageChangesStatus, undoMessageChanges } from '@/api/config'
import { reviewFiles, openChangedFilePreview } from '@/utils/autoPreview'
import { baseName } from '@/utils/steps'
import type { AgentStep, FsChange } from '@/types'

/**
 * 消息尾部变更回执。
 *
 * 视觉基准来自单文件参考图。左侧文件图标与标题，第二行显示行变更。单文件在
 * 宽卡片中直接显示操作，卡片很窄时收进三个点菜单，多文件在同一标题区下增加文件行。
 * 文件行打开原文件，「查看变更」打开本条消息的差异。
 */
const props = defineProps<{ messageId: string; steps: AgentStep[]; fsChanges?: FsChange[] }>()
const { t } = useI18n()
const ws = useWorkspaceStore()
const ui = useUiStore()
const files = computed(() => reviewFiles(props.steps, props.fsChanges))
const existence = useFileExistenceStore()
const sidOf = () => useSessionStore().currentSessionId ?? ''
const moreActionsOpen = ref(false)
const undoing = ref(false)
const undone = ref(false)
const undoAvailable = ref(true)

watch(
  () => files.value.map((f) => f.path),
  (paths) => {
    if (paths.length) void existence.probe(sidOf(), paths)
  },
  { immediate: true },
)

watch(
  () => [sidOf(), props.messageId] as const,
  async ([sid]) => {
    if (!sid) return
    try {
      const status = await getUndoMessageChangesStatus(sid, props.messageId)
      undone.value = status.restored
      undoAvailable.value = status.available || status.restored
    } catch {
      // 状态查询失败不影响手动撤回，点击时仍由 POST 接口裁决。
    }
  },
  { immediate: true },
)

function isStale(path: string): boolean {
  return existence.existsOf(sidOf(), path) === false
}

function announceUndoState(restored: boolean) {
  window.dispatchEvent(new CustomEvent('nanuk-undo-state', {
    detail: { sessionId: sidOf(), messageId: props.messageId, restored },
  }))
}

const totalStats = computed(() => ({
  known: files.value.every((file) => file.known),
  added: files.value.reduce((sum, file) => sum + file.added, 0),
  removed: files.value.reduce((sum, file) => sum + file.removed, 0),
}))

const visibleFiles = computed(() => files.value.slice(0, 3))
const hiddenFileCount = computed(() => Math.max(0, files.value.length - visibleFiles.value.length))
const canPreviewPath = (path: string) => /\.(md|markdown|html?|pptx?|docx?|xlsx?)$/i.test(path)
const canPreviewSingle = computed(() => {
  const file = files.value.at(0)
  return files.value.length === 1 && !!file && file.op !== 'delete' && canPreviewPath(file.path)
})

const title = computed(() => {
  if (!files.value.length) return ''
  if (files.value.length === 1) {
    const file = files.value.at(0)
    if (!file) return ''
    if (file.op === 'delete') return t('changes.deletedFile', { name: baseName(file.path) })
    if (file.op === 'write') return t('changes.createdFile', { name: baseName(file.path) })
    return t('changes.editedFile', { name: baseName(file.path) })
  }
  return t('changes.editedFiles', { n: files.value.length })
})

const opLabel = (op: FsChange['op']) => {
  if (op === 'delete') return t('changes.delete')
  if (op === 'write') return t('changes.write')
  return t('changes.edit')
}

const opSummary = computed(() => {
  const counts = { write: 0, edit: 0, delete: 0 }
  for (const file of files.value) counts[file.op] += 1
  return (['write', 'edit', 'delete'] as const)
    .filter((op) => counts[op] > 0)
    .map((op) => `${counts[op]} ${opLabel(op)}`)
    .join(' · ')
})

function open(file: FsChange) {
  ws.openFilePreview(file.path)
}

function openSourceSingle() {
  const file = files.value.at(0)
  if (!file || file.op === 'delete') return
  ws.openFilePreview(file.path)
}

async function previewSingle() {
  const file = files.value.at(0)
  if (!file || file.op === 'delete') return
  await openChangedFilePreview(file.path, props.steps, useSessionStore().currentSessionId)
}

async function previewFile(path: string) {
  await openChangedFilePreview(path, props.steps, useSessionStore().currentSessionId)
}

async function undoChanges() {
  if (undoing.value || undone.value || !undoAvailable.value) return
  const sid = sidOf()
  if (!sid || !files.value.length) return
  const confirmed = await ui.confirm({
    title: t('changes.undoConfirmTitle'),
    message: t('changes.undoConfirmMessage', { n: files.value.length }),
    confirmText: t('changes.undo'),
    cancelText: t('common.cancel'),
    danger: true,
  })
  if (!confirmed) return
  undoing.value = true
  try {
    const result = await undoMessageChanges(sid, props.messageId)
    const conflicts = result.conflicts ?? []
    if (conflicts.length) {
      ui.error(t('changes.undoConflict', { n: conflicts.length }))
    } else if (result.restored > 0 || result.alreadyUndone) {
      undone.value = true
      announceUndoState(true)
      ui.success(t('changes.undoSuccess'))
    } else {
      ui.info(t('changes.undoUnavailable'))
    }
    await ws.loadFileTree(sid).catch(() => undefined)
    await existence.probe(sid, files.value.map((file) => file.path))
  } catch (error) {
    ui.error(error instanceof Error ? error.message : t('changes.undoUnavailable'))
  } finally {
    undoing.value = false
  }
}

function closeMoreActions() {
  moreActionsOpen.value = false
}

function runMoreAction(action: 'changes' | 'preview') {
  closeMoreActions()
  if (action === 'changes') ws.reviewMessageChanges(props.messageId)
  else void previewSingle()
}

</script>

<template>
  <div v-if="files.length" class="cfd-foot" :class="{ 'cfd-single': files.length === 1, 'cfd-large-batch': files.length > 3 }" @click="closeMoreActions">
    <div class="cfd-head" :class="{ 'cfd-head-clickable': files.length === 1 }" @click="files.length === 1 && openSourceSingle()">
      <div class="cfd-file-icon" aria-hidden="true">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
          <rect x="4.5" y="4.5" width="15" height="15" rx="3" />
          <path d="M12 8.5v7M8.5 12h7" />
        </svg>
      </div>
      <div class="cfd-summary">
        <div class="cfd-title-line">
          <div class="cfd-title">{{ title }}</div>
          <span v-if="undone" class="cfd-undo-state">{{ t('changes.undone') }}</span>
        </div>
        <div v-if="totalStats.known" class="cfd-diff">
          <span class="plus">+{{ totalStats.added }}</span>
          <span class="minus">-{{ totalStats.removed }}</span>
        </div>
        <div v-else class="cfd-diff cfd-op-fallback">{{ files.length === 1 ? opLabel(files.at(0)?.op ?? 'edit') : opSummary }}</div>
      </div>
      <div class="cfd-actions" @click.stop>
        <template v-if="files.length === 1">
          <div class="cfd-direct-actions">
            <button class="cfd-undo" type="button" :disabled="undoing || undone || !undoAvailable" :aria-busy="undoing" @click="undoChanges">
              {{ undoing ? t('changes.undoing') : undone ? t('changes.undone') : t('changes.undo') }} <span class="cfd-undo-arrow">↶</span>
            </button>
            <button class="cfd-view" type="button" @click="ws.reviewMessageChanges(messageId)">{{ t('changes.viewChanges') }}</button>
            <button v-if="canPreviewSingle" class="cfd-view" type="button" @click="previewSingle">{{ t('changes.preview') }}</button>
          </div>
          <div class="cfd-more-wrap">
            <button
              class="cfd-more-trigger"
              type="button"
              :aria-label="t('changes.moreActions')"
              :title="t('changes.moreActions')"
              :aria-expanded="moreActionsOpen"
              aria-haspopup="menu"
              @click="moreActionsOpen = !moreActionsOpen"
            >
              <svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="5" cy="12" r="1.5" /><circle cx="12" cy="12" r="1.5" /><circle cx="19" cy="12" r="1.5" /></svg>
            </button>
            <div v-if="moreActionsOpen" class="cfd-more-menu" role="menu">
              <button type="button" role="menuitem" class="cfd-more-item" @click="runMoreAction('changes')">{{ t('changes.viewChanges') }}</button>
              <button v-if="canPreviewSingle" type="button" role="menuitem" class="cfd-more-item" @click="runMoreAction('preview')">{{ t('changes.preview') }}</button>
              <button type="button" role="menuitem" class="cfd-more-item" :disabled="undoing || undone || !undoAvailable" @click="closeMoreActions(); undoChanges()">
                {{ undoing ? t('changes.undoing') : undone ? t('changes.undone') : t('changes.undo') }} <span class="cfd-undo-arrow">↶</span>
              </button>
            </div>
          </div>
        </template>
        <template v-else>
          <button class="cfd-undo" type="button" :disabled="undoing || undone || !undoAvailable" :aria-busy="undoing" @click="undoChanges">
            {{ undoing ? t('changes.undoing') : undone ? t('changes.undone') : t('changes.undo') }} <span class="cfd-undo-arrow">↶</span>
          </button>
          <button class="cfd-view" type="button" @click="ws.reviewMessageChanges(messageId)">{{ t('changes.viewChanges') }}</button>
        </template>
      </div>
    </div>

    <div v-if="files.length > 1" class="cfd-files">
      <div
        v-for="file in visibleFiles"
        :key="file.path"
        class="cfd-row"
        :class="{ stale: file.op === 'delete' || isStale(file.path) }"
        :title="isStale(file.path) ? t('changes.stale') : file.path"
        @click="file.op !== 'delete' && !isStale(file.path) && open(file)"
      >
        <span class="cfd-path">{{ file.path }}</span>
        <span class="cfd-row-actions" @click.stop>
          <span v-if="file.known" class="cfd-row-diff">
            <span class="plus">+{{ file.added }}</span>
            <span class="minus">-{{ file.removed }}</span>
          </span>
          <span v-else class="cfd-row-op" :class="file.op">{{ opLabel(file.op) }}</span>
          <button
            v-if="file.op !== 'delete' && !isStale(file.path) && canPreviewPath(file.path)"
            class="cfd-row-preview"
            type="button"
            @click="previewFile(file.path)"
          >{{ t('changes.preview') }}</button>
        </span>
      </div>
      <button v-if="hiddenFileCount" type="button" class="cfd-overflow-row" @click="ws.reviewMessageChanges(messageId)">
        <span>{{ t('changes.remainingFiles', { n: hiddenFileCount }) }}</span>
        <span class="cfd-overflow-arrow" aria-hidden="true">→</span>
      </button>
    </div>
  </div>
</template>

<style>
/* 参考图 1:1 视觉基线。颜色与尺寸对应深色参考图，宽度随消息容器收缩。 */
.cfd-foot {
  width: 100%;
  max-width: none;
  overflow: hidden;
  container-type: inline-size;
  margin-top: 12px;
  border: 1px solid var(--border-color);
  border-radius: 10px;
  background: var(--bg-content);
  color: var(--text-primary);
  box-shadow: var(--shadow-card, 0 1px 0 rgba(255, 255, 255, 0.025) inset);
}
.cfd-foot.cfd-single { max-width: 737px; }
.cfd-foot.cfd-single { overflow: visible; }
.cfd-foot.cfd-single .cfd-head { min-height: 64px; border-bottom: 0; }
/* .msg 是 flex 行，活动列默认按内容收缩。多文件卡片需要拿到整列宽度。 */
.msg.codex > .act-col { width: 100%; min-width: 0; }
.cfd-head {
  position: relative;
  min-height: 65px;
  border-bottom: 1px solid var(--border-color);
  background: var(--bg-card);
  font-weight: 400;
}
.cfd-head-clickable { cursor: pointer; border-radius: 10px; }
.cfd-head-clickable:hover { background: var(--bg-hover); }
.cfd-file-icon {
  position: absolute;
  left: 11px;
  top: 11px;
  width: 40px;
  height: 40px;
  display: grid;
  place-items: center;
  border-radius: 11px;
  background: var(--bg-input);
  color: var(--text-secondary);
}
.cfd-file-icon svg { width: 20px; height: 20px; }
.cfd-summary { position: absolute; left: 61px; top: 12px; }
.cfd-title-line { display: flex; align-items: center; gap: 8px; min-width: 0; }
.cfd-title {
  height: 18px;
  color: var(--text-primary);
  font-size: 14px;
  font-weight: 400;
  line-height: 18px;
  letter-spacing: -0.02em;
  white-space: nowrap;
}
.cfd-diff {
  display: flex;
  gap: 4px;
  margin-top: 10px;
  font-size: 12px;
  font-weight: 400;
  line-height: 16px;
}
.cfd-op-fallback { color: var(--text-muted); font-size: 11px; font-weight: 400; }
.cfd-undo-state { color: var(--text-muted); font-size: 11px; font-weight: 400; line-height: 18px; white-space: nowrap; }
.plus { color: var(--success); }
.minus { color: var(--error); }
.cfd-actions {
  position: absolute;
  right: 11px;
  top: 17px;
  display: flex;
  align-items: center;
  gap: 8px;
}
.cfd-undo {
  padding: 0;
  border: 0;
  background: transparent;
  color: var(--text-muted);
  font-size: 12px;
  font-weight: 400;
  line-height: 28px;
  white-space: nowrap;
  cursor: pointer;
}
.cfd-undo:hover:not(:disabled) { color: var(--text-primary); }
.cfd-undo:disabled { cursor: default; opacity: 0.62; }
.cfd-undo-arrow { margin-left: 3px; font-size: 15px; vertical-align: -1px; }
.cfd-view {
  height: 28px;
  padding: 0 12px;
  border: 1px solid var(--border-line-2);
  border-radius: 10px;
  background: var(--bg-hover);
  color: var(--text-primary);
  font-size: 12px;
  font-weight: 400;
  line-height: 26px;
  cursor: pointer;
  box-shadow: 0 1px 0 rgba(255, 255, 255, 0.04) inset;
}
.cfd-view:hover { background: var(--bg-active); border-color: var(--border-active); }
.cfd-direct-actions { display: flex; align-items: center; gap: 8px; }
.cfd-more-wrap { position: relative; }
.cfd-single .cfd-more-wrap { display: none; }
.cfd-more-trigger {
  width: 28px;
  height: 28px;
  padding: 0;
  display: grid;
  place-items: center;
  border: 1px solid var(--border-line-2);
  border-radius: 10px;
  background: var(--bg-hover);
  color: var(--text-primary);
  font-size: 12px;
  font-weight: 400;
  cursor: pointer;
}
.cfd-more-trigger:hover { background: var(--bg-active); border-color: var(--border-active); }
.cfd-more-trigger svg { width: 16px; height: 16px; fill: currentColor; }
.cfd-more-menu {
  position: absolute;
  top: calc(100% + 6px);
  right: 0;
  z-index: 5;
  min-width: 132px;
  padding: 5px;
  border: 1px solid var(--border-line-2);
  border-radius: 9px;
  background: var(--bg-pop);
  box-shadow: var(--shadow-pop);
}
.cfd-more-item {
  width: 100%;
  display: flex;
  align-items: center;
  justify-content: space-between;
  min-height: 29px;
  padding: 0 9px;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: var(--text-primary);
  font: inherit;
  font-size: 12px;
  text-align: left;
  cursor: pointer;
}
.cfd-more-item:hover:not(:disabled) { background: var(--bg-hover); }
.cfd-more-item:disabled { color: var(--text-muted); cursor: default; }
@container (max-width: 560px) {
  .cfd-single .cfd-direct-actions { display: none; }
  .cfd-single .cfd-more-wrap { display: block; }
}
.cfd-files { background: var(--bg-content); }
.cfd-row {
  position: relative;
  min-height: 37px;
  display: flex;
  align-items: center;
  padding: 0 11px;
  color: var(--text-secondary);
  font-size: 13px;
  line-height: 37px;
  cursor: pointer;
}
.cfd-row + .cfd-row { border-top: 1px solid rgba(255, 255, 255, 0.018); }
.cfd-row:hover { background: var(--bg-hover); }
.cfd-path { min-width: 0; overflow: hidden; padding-right: 155px; text-overflow: ellipsis; white-space: nowrap; }
.cfd-row-actions { position: absolute; right: 11px; display: flex; align-items: center; gap: 8px; }
.cfd-row-diff { display: flex; gap: 5px; font-size: 12px; line-height: 37px; }
.cfd-row-op { font-size: 11px; line-height: 37px; }
.cfd-row-preview {
  height: 24px;
  padding: 0 8px;
  border: 1px solid var(--border-line-2);
  border-radius: 7px;
  background: var(--bg-hover);
  color: var(--text-secondary);
  font-size: 11px;
  font-weight: 600;
  cursor: pointer;
}
.cfd-row-preview:hover { color: var(--text-primary); background: var(--bg-active); border-color: var(--border-active); }
.cfd-row-op.write { color: var(--success); }
.cfd-row-op.edit { color: var(--warning, #d29922); }
.cfd-row-op.delete { color: var(--error); }
.cfd-row.stale .cfd-path { color: var(--text-muted); text-decoration: line-through; }
.cfd-overflow-row {
  width: 100%;
  border: 0;
  font: inherit;
  min-height: 34px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 0 11px;
  border-top: 1px solid var(--border-color);
  background: var(--bg-card);
  color: var(--text-secondary);
  font-size: 11px;
  cursor: pointer;
}
.cfd-overflow-row strong { color: var(--text-primary); font-weight: 700; }
.cfd-overflow-arrow { color: var(--accent-light, var(--text-secondary)); font-size: 14px; line-height: 1; }
.cfd-overflow-row:hover { background: var(--bg-hover); }
</style>
