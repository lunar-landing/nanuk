<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useChatStore } from '@/stores/chat'
import { useSessionStore } from '@/stores/session'
import { useConfigStore } from '@/stores/config'
import { useWorkspaceStore } from '@/stores/workspace'
import { useChatStream, tryConsumeQueue } from '@/composables/useChatStream'
import { uploadAttachment } from '@/api/attachment'
import { getContextInfo, truncateMessages } from '@/api/chat'
import { rewriteSkillMessage, joinSkillNames } from '@/utils/skillSlash'
import { docIconMeta, formatBytes, relTime } from '@/utils/format'
import { useUiStore } from '@/stores/ui'
import ModelSelector from '@/components/ModelSelector.vue'
import ModeSelector from '@/components/ModeSelector.vue'
import PermSelector from '@/components/PermSelector.vue'
import ContextMeter from '@/components/ContextMeter.vue'
import QueuedPanel from '@/components/QueuedPanel.vue'
import InteractionDock from '@/components/InteractionDock.vue'
import type { ContextInfo, PendingAttachment, SkillInfo } from '@/types'

const MAX_ATTACHMENTS = 4
const MAX_IMAGE_BYTES = 5 * 1024 * 1024
const MAX_DOC_BYTES = 20 * 1024 * 1024

const { t, locale } = useI18n()

const sessionStore = useSessionStore()
const chat = useChatStore()
const ws = useWorkspaceStore()
const { send, stop } = useChatStream()

const sid = computed(() => sessionStore.currentSessionId)
const processing = computed(() => (sid.value ? chat.isProcessing(sid.value) : false))
const placeholder = computed(() =>
  processing.value
    ? t('input.queuePlaceholder')
    : configStore.mode === 'readonly'
      ? t('input.placeholderAsk')
      : t('input.placeholder'),
)

const input = ref('')
const textareaEl = ref<HTMLTextAreaElement | null>(null)
const fileEl = ref<HTMLInputElement | null>(null)
/** 上传回执（发送只带 ID，对齐旧 pendingAttachments） */
const pending = ref<PendingAttachment[]>([])

// ===== 编辑重发预填：watch ui.inputDraft（响应式投放，按 sid 认领取走即清） =====
const uiStore = useUiStore()
// 切会话/清空输入 = 放弃编辑（历史不动）
watch(sid, () => uiStore.clearEdit())
watch(input, (v) => {
  if (!v.trim()) uiStore.clearEdit(sid.value ?? '')
})
watch(
  () => uiStore.inputDraft,
  () => {
    const draft = uiStore.takeDraft(sid.value ?? '')
    if (draft != null) {
      input.value = draft
      nextTick(() => {
        autoResize()
        textareaEl.value?.focus()
      })
    }
  },
  { immediate: true },
)

/** 对齐旧 autoResize：空值回基准高（单行 52px），非空压回基准再按 scrollHeight 伸缩（52~200） */
function autoResize() {
  const el = textareaEl.value
  if (!el) return
  if (!el.value) {
    el.style.height = '52px'
    return
  }
  el.style.height = '52px'
  el.style.height = `${Math.max(52, Math.min(el.scrollHeight, 200))}px`
}

const configStore = useConfigStore()

// ===== 上下文视图数据：只读信号条（ContextMeter）消费（切会话即拉取；流收尾 processing 边沿刷新） =====
const ctx = ref<ContextInfo | null>(null)
async function refreshCtx() {
  const cur = sid.value
  if (!cur) {
    ctx.value = null
    return
  }
  try {
    const info = await getContextInfo(cur)
    // 竞态守卫：慢响应返回时会话已切走则丢弃，防上一会话读数覆盖当前会话
    if (sid.value === cur) ctx.value = info
  } catch {
    /* 静默：状态条取数失败不提示 */
  }
}
// 切会话先清空读数：新会话在拉取完成前不残留上一会话的占用条
watch(sid, () => {
  ctx.value = null
  refreshCtx()
}, { immediate: true })
// 压缩预算/触发线改动（设置页保存）→ 占用条窗口与刻度位置即时刷新
watch(
  () => [configStore.config?.compactTriggerPct, configStore.config?.maxContextTokens],
  () => refreshCtx(),
)

watch(processing, (now, prev) => {
  if (prev && !now) refreshCtx()
})

// ===== 压缩进度：COMPRESS 帧驱动（不进消息流）；每批推进后占用即降，信号条就地反映压缩结果 =====
const compressBatch = computed(() =>
  sid.value && processing.value ? chat.streamOf(sid.value).compressBatch : null,
)
watch(compressBatch, () => refreshCtx())

// ===== 工作区 chip（唯一设置入口）：下拉完成最近打开/移除，浏览更多才开选择弹窗 =====
/** 当前会话工作区（ws store 镜像；无会话视同未设置） */
// chip 显示 = 工作区镜像全态跟随（含草稿态的继承预显：prepareDraft 已把最近项目写进镜像，
// 旧版 sid 守卫会把草稿态打成「沙箱」，与「新会话默认项目」的可见性相悖）
const bound = computed(() => ws.current)
/** 锁定：已产生对话（后端 locked 标记，无论是否绑定）——chip 只读，不再弹菜单 */
const locked = computed(() => !!sessionStore.currentSession?.locked)
const bindMenuOpen = ref(false)
const bindHold = ref<HTMLElement | null>(null)
/** 请求进行中（快速绑定/移除共用） */
const binding = ref(false)

function toggleBindMenu() {
  // 锁定态（已产生对话）不再整体封闭菜单：已绑定时仍可开——里面只留「解绑回沙箱」单向退出口，
  // 换项目入口（最近列表/浏览更多）继续隐藏；未绑定的锁定会话无事可做，维持封闭
  if (processing.value || (locked.value && !bound.value)) return
  bindMenuOpen.value = !bindMenuOpen.value
  // 打开即拉取最近打开列表（轻量幂等；失败静默，列表区留空不影响浏览入口）
  if (bindMenuOpen.value) void ws.refresh().catch(() => {})
}

/** 最近打开列表（方案 A）：当前项置顶可见（勾选+使用中徽标），其余按最近顺序；上限 5 */
const recentQuick = computed(() => {
  const curPath = ws.current?.path ?? ''
  const cur = curPath.toLowerCase()
  const items = ws.recent.filter((it) => it.exists !== false)
  // 当前项不在历史中（如启动后直接来自会话绑定）时补一条合成条目，保证「当前在哪」始终可见
  const head = curPath && !items.some((it) => it.path.toLowerCase() === cur)
    ? [{ path: curPath, name: ws.current!.name, lastOpened: new Date().toISOString() }]
    : []
  const ordered = [
    ...items.filter((it) => it.path.toLowerCase() === cur),
    ...items.filter((it) => it.path.toLowerCase() !== cur),
  ]
  return [...head, ...ordered].slice(0, 5)
})

function isCurrent(path: string): boolean {
  return path.toLowerCase() === (ws.current?.path ?? '').toLowerCase()
}

/** 快速绑定最近项目：无会话先静默创建；409 等错误 toast 透传（对齐 unbind） */
async function pickRecent(path: string) {
  if (binding.value) return
  binding.value = true
  try {
    if (!sid.value) await sessionStore.createSession()
    await sessionStore.bindSession(sessionStore.currentSessionId!, path)
    bindMenuOpen.value = false
  } catch (e) {
    useUiStore().error(e instanceof Error ? e.message : String(e))
  } finally {
    binding.value = false
  }
}

/** 浏览更多：打开绑定选择弹窗（App 层渲染 WorkspaceSwitcher），关闭本菜单 */
function openPicker() {
  bindMenuOpen.value = false
  ws.openPicker()
}

/** 解绑：会话态=删 binding.json 回沙箱（锁定态后端放行，toast 透传原因）；
 * 草稿态=清继承预显 + 清继承源 lastWorkspace——只清镜像不够，发送时 createSession
 * 会按 lastWorkspace 把项目重新绑回去，用户看到的「解绑」就是假的 */
async function unbind() {
  if (!bound.value || binding.value) return
  if (!sid.value) {
    sessionStore.lastWorkspace = null
    useWorkspaceStore().applySessionWorkspace(null)
    bindMenuOpen.value = false
    return
  }
  binding.value = true
  try {
    await sessionStore.bindSession(sid.value, null)
    bindMenuOpen.value = false
  } catch (e) {
    useUiStore().error(e instanceof Error ? e.message : String(e))
  } finally {
    binding.value = false
  }
}

// document 级点击关闭：chip/菜单内部点击忽略（对齐 ModelSelector 委托模式）
function onDocClick(e: MouseEvent) {
  const el = e.target as Element
  if (bindMenuOpen.value) {
    if (bindHold.value?.contains(el) || el.closest('.bind-menu')) return
    bindMenuOpen.value = false
  }
}

onMounted(() => document.addEventListener('click', onDocClick))
onBeforeUnmount(() => document.removeEventListener('click', onDocClick))

/** 已选技能（菜单采纳后以 chip 列表展示，可多选；发送时组装改写指令） */
const selectedSkills = ref<SkillInfo[]>([])

/** /技能 菜单：输入整体为单个 /token 时弹出（采纳后清空输入转 chip；Esc 仅关闭当前 token） */
const slashDismissed = ref(false)
const slashIdx = ref(0)
const slashOpen = computed(() => /^\/[^\s]*$/.test(input.value) && !slashDismissed.value)
const slashQuery = computed(() => (slashOpen.value ? input.value.slice(1).toLowerCase() : ''))
const slashHits = computed(() => {
  const q = slashQuery.value
  return configStore.skills
    .filter((s) => `${s.name} ${s.dir ?? ''} ${s.description}`.toLowerCase().includes(q))
    .slice(0, 8)
})
// 每次候选集变化重置：重新键入即解除 Esc 关闭，高亮回首个
watch(slashHits, () => {
  slashDismissed.value = false
  slashIdx.value = 0
})

function acceptSlash(s: SkillInfo) {
  // 追加去重：同一技能不重复入列表
  const key = s.dir || s.name
  if (!selectedSkills.value.some((x) => (x.dir || x.name) === key)) {
    selectedSkills.value.push(s)
  }
  input.value = ''
  // 清空是程序赋值不触发 input 事件，且此刻 v-model 尚未刷到 DOM，
  // 同步量高会读到旧多行文本把高度撑回去；等 DOM 更新后再收缩
  nextTick(autoResize)
  textareaEl.value?.focus()
}

function onKeydown(e: KeyboardEvent) {
  // /技能 菜单优先接管导航键（输入法选词中的回车不接管）
  if (slashOpen.value && !e.isComposing && e.keyCode !== 229) {
    const n = slashHits.value.length
    if (e.key === 'ArrowDown' && n) {
      e.preventDefault()
      slashIdx.value = (slashIdx.value + 1) % n
      return
    }
    if (e.key === 'ArrowUp' && n) {
      e.preventDefault()
      slashIdx.value = (slashIdx.value - 1 + n) % n
      return
    }
    if ((e.key === 'Enter' || e.key === 'Tab') && n) {
      e.preventDefault()
      const hit = slashHits.value[slashIdx.value]
      if (hit) acceptSlash(hit)
      return
    }
    if (e.key === 'Escape') {
      e.preventDefault()
      slashDismissed.value = true
      return
    }
  }
  // 回车发送（Shift+Enter 换行）；输入法选词中的回车（isComposing / keyCode 229）不触发
  if (e.key === 'Enter' && !e.shiftKey && !e.isComposing && e.keyCode !== 229) {
    e.preventDefault()
    void doSend()
  }
}

async function doSend() {
  const raw = input.value.trim()
  const attachments = pending.value.slice()
  if (!raw && !selectedSkills.value.length && attachments.length === 0) return
  // 编辑重发结算：真正发送才截断旧历史（点「编辑」时只预填不动历史）；清空输入/切会话即放弃
  const pe = uiStore.pendingEdit
  if (pe && pe.sid === sid.value && raw) {
    try {
      await truncateMessages(pe.sid, pe.userIndex)
      chat.truncateFrom(pe.sid, pe.msgId)
      uiStore.clearEdit()
    } catch (e) {
      uiStore.error(e instanceof Error ? e.message : String(e))
      return
    }
  } else if (pe && pe.sid === sid.value) {
    uiStore.clearEdit()
  }
  // 已选技能 → 组装改写指令（发送/回显/历史的唯一事实源）；手敲 /token 由 send 内兑底解析
  let text = raw
  if (selectedSkills.value.length) {
    const names = selectedSkills.value.map((s) => s.name)
    const label =
      names.length > 1
        ? joinSkillNames(names, locale.value.startsWith('zh'))
        : (names[0] ?? '')
    const tpl =
      names.length > 1
        ? t('input.skillRewriteMulti', { name: label })
        : t('input.skillRewrite', { name: label })
    text = rewriteSkillMessage(raw, tpl)
  }
  // 流进行中 → 入队待发送队列（回复完成后自动接发）；上限满则提示
  if (processing.value) {
    if (sid.value && chat.enqueue(sid.value, text, attachments)) {
      releaseObjectUrls(attachments)
      clearDraft()
    } else useUiStore().error(t('input.queueFull'))
    return
  }
  // 空闲但队列非空（刷新恢复/编辑暂停挂起）→ 同样入队后立即消费，保证 FIFO 顺序
  if (sid.value && chat.queueOf(sid.value).length) {
    if (chat.enqueue(sid.value, text, attachments)) {
      releaseObjectUrls(attachments)
      clearDraft()
      tryConsumeQueue(sid.value)
    } else {
      useUiStore().error(t('input.queueFull'))
    }
    return
  }
  clearDraft()
  void send(text, attachments).then(() => textareaEl.value?.focus())
}

/** 发送/入队后统一清空草稿（对齐旧版：视觉即时反馈，流状态由 useChatStream 管理）；高度收缩等 v-model 刷到 DOM 后再量 */
function clearDraft() {
  input.value = ''
  selectedSkills.value = []
  pending.value = []
  nextTick(autoResize)
}

/** 入队后释放 blob 预览：队列条目只留上传回执元数据，objectUrl 不再被引用（发送走服务端附件） */
function releaseObjectUrls(list: PendingAttachment[]) {
  for (const a of list) if (a.objectUrl) URL.revokeObjectURL(a.objectUrl)
}

/** 上传换回执，失败逐个 toast（对齐旧 addAttachmentFiles 的限额与降级） */
async function addFiles(files: FileList | File[]) {
  for (const file of Array.from(files)) {
    if (pending.value.length >= MAX_ATTACHMENTS) {
      useUiStore().error(t('input.maxAttachments'))
      break
    }
    const isImage = !!file.type && file.type.startsWith('image/')
    if (isImage && file.size > MAX_IMAGE_BYTES) {
      useUiStore().error(t('input.imageTooLarge', { name: file.name }))
      continue
    }
    if (!isImage && file.size > MAX_DOC_BYTES) {
      useUiStore().error(t('input.docTooLarge', { name: file.name }))
      continue
    }
    try {
      let target = sid.value
      if (!target) target = (await sessionStore.createSession()).id
      const receipt = await uploadAttachment(target, file)
      if (receipt.status !== 'ready' || !receipt.id) {
        useUiStore().error(
          t('input.parseFailed', {
            name: file.name,
            reason: receipt.error || t('input.unknownReason'),
          }),
        )
        continue
      }
      const att: PendingAttachment = {
        id: receipt.id,
        name: receipt.name,
        type: receipt.type ?? 'document',
        size: file.size,
      }
      if (att.type === 'image') att.objectUrl = URL.createObjectURL(file)
      pending.value.push(att)
    } catch (err) {
      useUiStore().error(t('input.uploadFailed', { name: file.name, reason: err instanceof Error ? err.message : String(err) }))
    }
  }
}

function removeAttachment(idx: number) {
  const att = pending.value[idx]
  if (att?.objectUrl) URL.revokeObjectURL(att.objectUrl)
  pending.value.splice(idx, 1)
}

/** 支持直接粘贴截图 */
function onPaste(e: ClipboardEvent) {
  const items = e.clipboardData?.items
  if (!items) return
  const files: File[] = []
  for (const item of Array.from(items)) {
    if (item.type && item.type.startsWith('image/')) {
      const file = item.getAsFile()
      if (file) files.push(file)
    }
  }
  if (files.length) {
    e.preventDefault()
    void addFiles(files)
  }
}

/** 文件选择：处理后重置 input 以便重复选同一文件 */
function onFileChange() {
  if (fileEl.value?.files?.length) void addFiles(fileEl.value.files)
  if (fileEl.value) fileEl.value.value = ''
}

</script>

<template>
  <div class="input-hold">
    <!-- 附件预览条：图片缩略 / 文档卡片同规格（CSS 默认 display:none，有附件时显式 flex） -->
    <div class="image-preview" :style="{ display: pending.length ? 'flex' : 'none' }">
      <div
        v-for="(att, idx) in pending"
        :key="att.id"
        class="preview-item"
        :class="{ doc: att.type !== 'image' }"
      >
        <img v-if="att.type === 'image'" :src="att.objectUrl" alt="" />
        <template v-else>
          <div class="doc-body">
            <i class="fas" :class="[docIconMeta(att.name).icon, docIconMeta(att.name).cls]"></i>
          </div>
          <div class="doc-foot">
            <div class="n" :title="att.name">{{ att.name }}</div>
            <div class="s">{{ docIconMeta(att.name).ext }} · {{ formatBytes(att.size) }}</div>
          </div>
        </template>
        <button class="preview-remove" :title="t('input.remove')" @click="removeAttachment(idx)">
          <GIcon name="x" />
        </button>
      </div>
    </div>

    <!-- 交互停靠面板：审批/反问挂起时出现在输入框正上方（A1 条型 + S2 序号行，docs/perm-dock-board-v1） -->
    <InteractionDock />

    <div class="input-wrapper">
      <!-- 待发送队列：卡片内部首段，与输入区同背景/边框/阴影/hover（v3 极简稿） -->
      <QueuedPanel variant="bubble" />
      <!-- 已选技能 chips：菜单可多选累积，独立于正文展示，可单独移除；发送时组装为改写指令 -->
      <div v-if="selectedSkills.length" class="skill-chips">
        <div v-for="(s, i) in selectedSkills" :key="s.dir || s.name" class="skill-chip selected">
          <GIcon name="bolt" />
          <span>{{ s.name }}</span>
          <button type="button" class="chip-x" :title="t('input.remove')" @click="selectedSkills.splice(i, 1)">
            <GIcon name="x" />
          </button>
        </div>
      </div>
      <textarea
        ref="textareaEl"
        v-model="input"
        rows="1"
        :placeholder="placeholder"
        @input="autoResize"
        @keydown="onKeydown"
        @paste="onPaste"
      ></textarea>
      <!-- /技能 菜单：输入为单个 /token 时向上弹出（浮层规格对齐 model-dropdown） -->
      <div v-if="slashOpen" class="slash-menu">
        <template v-if="slashHits.length">
          <button
            v-for="(s, i) in slashHits"
            :key="s.dir || s.name"
            type="button"
            class="slash-item"
            :class="{ active: i === slashIdx }"
            @mousedown.prevent
            @click="acceptSlash(s)"
            @mousemove="slashIdx = i"
          >
            <GIcon name="bolt" />
            <span class="si-name">/{{ s.dir || s.name }}</span>
            <span class="si-desc">{{ s.description }}</span>
          </button>
        </template>
        <div v-else class="slash-empty">{{ t('input.slashNoMatch') }}</div>
        <div class="slash-foot">{{ t('input.slashHint') }}</div>
      </div>
      <div class="input-tools">
        <!-- 工作区 chip：未绑定时虚线描边显示「沙箱」（当前状态），点击下拉可选绑定；已绑定实底项目名 -->
        <div ref="bindHold" class="bind-hold">
          <button
            type="button"
            class="bind-chip"
            :class="{ bound: !!bound, open: bindMenuOpen, locked: locked, disabled: processing }"
            :title="locked ? t('input.lockedTip') : (bound ? bound.path : t('input.bindTitle'))"
            @click="toggleBindMenu"
          >
            <i class="fas" :class="locked ? 'fa-lock' : (bound ? 'fa-folder-open' : 'fa-folder-plus')"></i>
            <span class="bc-name">{{ bound ? bound.name : t('input.chipNone') }}</span>
          </button>
          <div v-if="bindMenuOpen" class="bind-menu">
            <!-- 最近打开（方案 A）：当前项置顶可见，点其他项即切换，移除弱化沉底；锁定态隐藏（只留解绑） -->
            <template v-if="recentQuick.length && !locked">
              <div class="bm-label">{{ t('input.recentWorkspaces') }}</div>
              <div
                v-for="it in recentQuick"
                :key="it.path"
                class="bm-item"
                :class="{ current: isCurrent(it.path), recent: !isCurrent(it.path) }"
                :title="it.path"
                @click="!isCurrent(it.path) && pickRecent(it.path)"
              >
                <GIcon :name="isCurrent(it.path) ? 'check' : 'folder'" />
                <span class="bm-name">{{ it.name }}</span>
                <span v-if="isCurrent(it.path)" class="cur-tag">{{ t('switcher.inUse') }}</span>
                <span v-else class="bm-time">{{ relTime(it.lastOpened) }}</span>
              </div>
            </template>
            <div v-if="!locked" class="bm-sep"></div>
            <button v-if="!locked" type="button" class="bm-item" @click="openPicker">
              <GIcon name="folder-plus" /><span>{{ t('input.browseMore') }}</span>
            </button>
            <button v-if="bound" type="button" class="bm-item muted" :disabled="binding" @click="unbind">
              <i class="fas fa-link-slash"></i><span>{{ t('input.unbind') }}</span>
            </button>
          </div>
        </div>
        <button
          class="tool-btn"
          :title="t('input.attachTitle')"
          @click="fileEl?.click()"
        >
          <GIcon name="paperclip" />
        </button>
        <ContextMeter :info="ctx" :busy="!!compressBatch" :session-id="sid" @refresh="refreshCtx" />
        <!-- 压缩进度：上下文超阈值触发分批摘要时就地亮出批次，占用随批次下降见信号条 -->
        <span v-if="compressBatch" class="compress-hint">
          <GIcon name="spinner" class="ch-spin" />
          <span>{{ compressBatch > 1 ? t('input.compressBatch', { n: compressBatch }) : t('input.compressing') }}</span>
        </span>
        <ModelSelector />
        <ModeSelector />
        <PermSelector v-if="configStore.mode !== 'readonly'" />
        <!-- 生成期间切换为红色停止态（仅断开前端流） -->
        <button
          class="send-btn"
          :class="{ stop: processing }"
          :title="processing ? t('input.stop') : t('input.send')"
          @click="processing ? stop() : doSend()"
        >
          <i class="fas" :class="processing ? 'fa-stop' : 'fa-arrow-up'"></i>
        </button>
      </div>
      <input
        ref="fileEl"
        type="file"
        accept="image/png,image/jpeg,image/gif,image/webp,.pdf,.docx,.txt,.md,.markdown,.csv,.json,.xml,.yml,.yaml,.log,.properties,.sql,.html,.js,.ts,.java,.py,.go,.c,.cpp,.h,.sh,.bat"
        multiple
        hidden
        @change="onFileChange"
      />
    </div>
  </div>
</template>
