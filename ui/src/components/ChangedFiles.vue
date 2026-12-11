<script setup lang="ts">
import { computed, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useSessionStore } from '@/stores/session'
import { useFileExistenceStore } from '@/stores/fileExistence'
import { mergeChangedFiles, openChangedFilePreview } from '@/utils/autoPreview'
import { baseName } from '@/utils/steps'
import type { AgentStep, FsChange } from '@/types'

/**
 * 消息尾部附件注脚（极简注脚方向，方向板 v5-D 拍板）：
 * 一行常驻——📎 N 个文件：文件名虚线链接 + 微型 op 标（写入/修改），删除文件删线无链接。
 * 点击经 openChangedFilePreview 归面板浏览器（渲染页/代码视图），不占聊天区。
 * 清单来源 = 工具步骤派生 + 回合快照 diff 合并（mergeChangedFiles）：脚本（bash/node）产出的
 * 文件没有工具步骤，由服务端回合前后工作区快照差集（fsChanges）补齐。
 */
const props = defineProps<{ steps: AgentStep[]; fsChanges?: FsChange[] }>()
const { t } = useI18n()

const OP_LABEL = computed<Record<string, string>>(() => ({
  write: t('changes.write'),
  edit: t('changes.edit'),
  delete: t('changes.delete'),
}))

interface ChangedFile {
  path: string
  op: 'write' | 'edit' | 'delete'
}

/** 文件终态 op（对齐审查面板 fileState）：末步 delete > 含 edit > write */
function opOf(steps: AgentStep[]): ChangedFile['op'] {
  if (steps[steps.length - 1]?.toolName === 'delete') return 'delete'
  return steps.some((s) => s.toolName === 'edit') ? 'edit' : 'write'
}

/** 清单 = 快照 diff 落底 + 工具步骤派生覆盖 */
const files = computed<ChangedFile[]>(() => mergeChangedFiles(props.steps, props.fsChanges))

// ===== 过时标记：清单内文件批量探测存在性，已删除的灰显删线禁点（不再点击踩「文件不存在」） =====
const existence = useFileExistenceStore()
const sidOf = () => useSessionStore().currentSessionId ?? ''
watch(
  () => files.value.map((f) => f.path),
  (paths) => {
    if (paths.length) void existence.probe(sidOf(), paths)
  },
  { immediate: true },
)
/** false = 探测确认已删除（null=未知按现存处理） */
function isStale(path: string): boolean {
  return existence.existsOf(sidOf(), path) === false
}

/**
 * 预览路由（diff 差异文件 → 面板浏览器）：html/md 渲染页内容源两级
 * ①本条消息 steps 里的写入内容（历史文件可能已不在磁盘，消息内容是唯一可靠源）
 * ②磁盘现读（edit 只改片段的文件走这里）③两者都无 → 文件模式签（FilePreview 渲染，
 * 文件缺失时其内有错误态）。非 html/md 文件直接文件模式签（代码/图片预览）。
 */
async function open(f: ChangedFile) {
  await openChangedFilePreview(f.path, props.steps, useSessionStore().currentSessionId)
}
</script>

<template>
  <div v-if="files.length" class="cfd-foot">
    <span class="cfd-clip">📎</span>
    <span class="cfd-cnt">{{ t('changes.files', { n: files.length }) }}</span>
    <template v-for="(f, i) in files" :key="f.path">
      <span v-if="i > 0" class="cfd-sep">·</span>
      <span
        class="cfd-link"
        :class="{ del: f.op === 'delete' || isStale(f.path) }"
        :title="isStale(f.path) ? t('changes.stale') : f.path"
        @click="f.op !== 'delete' && !isStale(f.path) && open(f)"
      >{{ baseName(f.path) }}</span>
      <span v-if="f.op !== 'delete'" class="cfd-op" :class="f.op">{{ OP_LABEL[f.op] }}</span>
    </template>
  </div>
</template>

<style>
/* 消息尾部附件注脚（极简注脚方向 v5-D）：一行常驻；文件名=虚线下划链接，op 微型标；删除行删线无链接 */
.cfd-foot { margin-top: 6px; display: flex; align-items: center; gap: 6px; flex-wrap: wrap; color: var(--text-secondary); font-size: 11.5px; }
.cfd-clip { color: var(--text-muted); font-size: 11px; }
.cfd-cnt { color: var(--text-muted); }
.cfd-sep { color: var(--text-muted); }
.cfd-link { color: var(--text-secondary); border-bottom: 1px dashed var(--text-muted); cursor: pointer; transition: color 0.12s, border-color 0.12s; }
.cfd-link:hover { color: var(--text-primary); border-bottom-color: var(--text-secondary); }
.cfd-link.del { text-decoration: line-through; color: var(--text-muted); cursor: default; border-bottom-color: transparent; }
.cfd-op { font-size: 10px; padding: 0 5px; border-radius: 4px; line-height: 1.5; }
.cfd-op.write { color: #34d399; background: color-mix(in srgb, #34d399 12%, transparent); }
.cfd-op.edit { color: #f59e0b; background: color-mix(in srgb, #f59e0b 12%, transparent); }
body.light-theme .cfd-op.write { color: #059669; background: color-mix(in srgb, #059669 12%, transparent); }
body.light-theme .cfd-op.edit { color: #b45309; background: color-mix(in srgb, #b45309 12%, transparent); }
</style>
