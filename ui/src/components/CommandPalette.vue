<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useSessionStore } from '@/stores/session'
import { useConfigStore } from '@/stores/config'
import { useSkillsStore } from '@/stores/skills'
import { useMaterialsStore } from '@/stores/materials'
import { useSchedulesStore } from '@/stores/schedules'
import { useCommandPalette } from '@/composables/cmdk'
import { sessionRowTime } from '@/utils/format'

/**
 * 全局搜索面板（原型 v0.4 ⑤ 命令面板口径）：一个框搜 会话/技能/模型/资料库/任务 五域。
 * 侧栏「全局搜索」菜单行或 Ctrl+K 唤起；↑↓ 选择、↵ 打开、Esc 关闭。
 * 技能项跳设置弹窗技能页（openSettings 带 tab），资料/任务行切整栏视图，模型行直接选中。
 */
const emit = defineEmits<{ openSettings: [tab?: string] }>()

const { t } = useI18n()
const sessionStore = useSessionStore()
const config = useConfigStore()
const skills = useSkillsStore()
const materials = useMaterialsStore()
const sched = useSchedulesStore()
const { open, hide, toggle } = useCommandPalette()

const query = ref('')
const inputEl = ref<HTMLInputElement | null>(null)
const listEl = ref<HTMLElement | null>(null)

// 打开时补拉惰性数据（技能/资料/任务为进入视图才加载的域），不阻塞渲染
watch(open, (v) => {
  if (!v) return
  query.value = ''
  sel.value = 0
  void nextTick(() => inputEl.value?.focus())
  if (!skills.list.length) void skills.load().catch(() => {})
  void materials.loadList().catch(() => {})
  void sched.load().catch(() => {})
})

interface Row {
  key: string
  icon: string
  title: string
  sub: string
  run: () => void
}

/** 五域分组结果；功能入口组置顶（设置各页 + 整栏视图，点击直达），空查询时会话域出最近 8 条当快速切换器 */
const groups = computed(() => {
  const q = query.value.trim().toLowerCase()
  const hit = (...fields: string[]) => !q || fields.some((f) => f.toLowerCase().includes(q))
  // 功能标签双向匹配：搜「技能管理」也能命中标签「技能」（query 包含标签即算命中）
  const hitFeat = (label: string) => !q || label.toLowerCase().includes(q) || q.includes(label.toLowerCase())
  // 空查询 = 空状态（不预铺入口列表，输入才出结果）
  if (!q) return []
  const out: { key: string; label: string; rows: Row[] }[] = []

  // 功能入口：定时任务/资料中心整栏视图 + 设置弹窗各页（tab 经 openSettings 透传，技能等入口直达对应页）
  const featRows: Row[] = [
    {
      key: 'f-sched',
      icon: 'fas fa-clock',
      title: t('sched.title'),
      sub: '',
      run: () => {
        sched.toggleView()
        hide()
      },
    },
    {
      key: 'f-materials',
      icon: 'fas fa-book',
      title: t('materials.title'),
      sub: '',
      run: () => {
        materials.toggleView()
        hide()
      },
    },
    ...(
      [
        { tab: 'models', icon: 'fas fa-robot' },
        { tab: 'mcp', icon: 'fas fa-server' },
        { tab: 'tools', icon: 'fas fa-wrench' },
        { tab: 'skills', icon: 'fas fa-brain' },
        { tab: 'memory', icon: 'fas fa-lightbulb' },
        { tab: 'app', icon: 'fas fa-gears' },
        { tab: 'archive', icon: 'fas fa-box-archive' },
        { tab: 'personalize', icon: 'fas fa-palette' },
        { tab: 'about', icon: 'fas fa-circle-info' },
      ] as { tab: string; icon: string }[]
    ).map((f) => ({
      key: `f-${f.tab}`,
      icon: f.icon,
      title: t(`settings.tab${f.tab.charAt(0).toUpperCase()}${f.tab.slice(1)}`),
      sub: '',
      run: () => {
        hide()
        emit('openSettings', f.tab)
      },
    })),
  ].filter((r) => hitFeat(r.title))
  if (featRows.length) {
    out.push({ key: 'features', label: t('cmdk.features'), rows: featRows })
  }

  const sessions = sessionStore.sessions.filter((s) => hit(s.title)).slice(0, q ? 12 : 8)
  if (sessions.length) {
    out.push({
      key: 'sessions',
      label: t('cmdk.sessions'),
      rows: sessions.map((s) => ({
        key: `s-${s.id}`,
        icon: 'far fa-comment',
        title: s.title,
        sub: sessionRowTime(s.createdAt),
        run: () => {
          void sessionStore.switchTo(s.id)
          hide()
        },
      })),
    })
  }

  const models = config.models.filter((m) => hit(`${m.name} ${m.model}`))
  if (models.length) {
    out.push({
      key: 'models',
      label: t('cmdk.models'),
      rows: models.map((m) => ({
        key: `m-${m.model}`,
        icon: 'fas fa-bolt',
        title: m.name || m.model,
        sub: m.model,
        run: () => {
          config.selectModel(m.model)
          hide()
        },
      })),
    })
  }

  const sk = skills.list.filter((s) => hit(`${s.name} ${s.description}`)).slice(0, 8)
  if (sk.length) {
    out.push({
      key: 'skills',
      label: t('cmdk.skills'),
      rows: sk.map((s) => ({
        key: `k-${s.name}`,
        icon: 'fas fa-shapes',
        title: s.name,
        sub: s.description,
        run: () => {
          hide()
          emit('openSettings', 'skills')
        },
      })),
    })
  }

  const mats = materials.list.filter((m) => hit(`${m.name} ${m.description}`)).slice(0, 8)
  if (mats.length) {
    out.push({
      key: 'materials',
      label: t('cmdk.materials'),
      rows: mats.map((m) => ({
        key: `mat-${m.id}`,
        icon: 'fas fa-book',
        title: m.name,
        sub: t('cmdk.matSub', { n: m.articleCount }),
        run: () => {
          materials.toggleView()
          hide()
        },
      })),
    })
  }

  const tasks = sched.list.filter((d) => hit(`${d.title} ${d.cronText}`)).slice(0, 8)
  if (tasks.length) {
    out.push({
      key: 'tasks',
      label: t('cmdk.tasks'),
      rows: tasks.map((d) => ({
        key: `t-${d.id}`,
        icon: 'fas fa-clock',
        title: d.title,
        sub: d.cronText,
        run: () => {
          sched.toggleView()
          hide()
        },
      })),
    })
  }

  return out
})

const flat = computed(() => groups.value.flatMap((g) => g.rows))
const sel = ref(0)
watch(query, () => {
  sel.value = 0
})
watch(flat, () => {
  if (sel.value >= flat.value.length) sel.value = 0
})
// 键盘选择随动：选中项滚入可视区（面板内局部滚动）
watch(sel, () => {
  void nextTick(() => listEl.value?.querySelector('.cmdk-item.on')?.scrollIntoView({ block: 'nearest' }))
})

function move(delta: number) {
  const n = flat.value.length
  if (!n) return
  sel.value = (sel.value + delta + n) % n
}

// 全局键：Ctrl/Cmd+K 开合；Esc 在面板打开时关闭（输入框 keydown 另管方向键与回车）
function onDocKeydown(e: KeyboardEvent) {
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
    e.preventDefault()
    toggle()
    return
  }
  if (open.value && e.key === 'Escape') {
    e.preventDefault()
    hide()
  }
}

function onInputKeydown(e: KeyboardEvent) {
  if (e.key === 'ArrowDown') {
    e.preventDefault()
    move(1)
  } else if (e.key === 'ArrowUp') {
    e.preventDefault()
    move(-1)
  } else if (e.key === 'Enter') {
    e.preventDefault()
    flat.value[sel.value]?.run()
  }
}

onMounted(() => document.addEventListener('keydown', onDocKeydown))
onBeforeUnmount(() => document.removeEventListener('keydown', onDocKeydown))
</script>

<template>
  <Teleport to="body">
    <div v-if="open" class="cmdk-mask" @click="hide()">
      <div class="cmdk" @click.stop>
        <div class="cmdk-input">
          <GIcon name="search" />
          <input
            ref="inputEl"
            v-model="query"
            type="text"
            :placeholder="t('cmdk.placeholder')"
            @keydown="onInputKeydown"
          />
          <span class="cmdk-esc">Esc</span>
        </div>
        <div ref="listEl" class="cmdk-list">
          <template v-for="g in groups" :key="g.key">
            <div class="cmdk-grp">{{ g.label }}</div>
            <button
              v-for="r in g.rows"
              :key="r.key"
              class="cmdk-item"
              :class="{ on: flat[sel]?.key === r.key }"
              @click="r.run()"
              @mousemove="sel = flat.findIndex((x) => x.key === r.key)"
            >
              <i :class="r.icon"></i>
              <span class="ci-title">{{ r.title }}</span>
              <span class="ci-sub">{{ r.sub }}</span>
            </button>
          </template>
          <div v-if="!flat.length" class="cmdk-empty">
            <GIcon name="search" />
            <span>{{ query.trim() ? t('cmdk.empty') : t('cmdk.hint') }}</span>
          </div>
        </div>
        <div class="cmdk-foot">
          <span><kbd>↑↓</kbd> {{ t('cmdk.nav') }}</span>
          <span><kbd>↵</kbd> {{ t('cmdk.run') }}</span>
          <span><kbd>Esc</kbd> {{ t('cmdk.close') }}</span>
        </div>
      </div>
    </div>
  </Teleport>
</template>

<style scoped>
/* 遮罩：对齐 --bg-mask 夜间口径（日间降档由主题 token 承担） */
.cmdk-mask {
  position: fixed;
  inset: 0;
  z-index: var(--z-dlg);
  background: var(--bg-mask, rgba(0, 0, 0, 0.4));
}

/* 面板：顶部 14vh 悬浮。不透明拍板（12-08）：夜间实心 #12151c（=夜间浮层同色去 alpha）、日间纯白，
   不走 --bg-pop 玻璃半透；搜索弹窗内容密度高，实心底读感更稳 */
.cmdk {
  width: 560px;
  max-width: calc(100vw - 48px);
  margin: 14vh auto 0;
  background: #12151c;
  border: 1px solid var(--border-color);
  border-radius: var(--radius-lg);
  box-shadow: var(--shadow-pop);
  overflow: hidden;
}

body.light-theme .cmdk {
  background: #ffffff;
}

.cmdk-input {
  display: flex;
  align-items: center;
  gap: 9px;
  padding: 11px 13px;
  border-bottom: 1px solid var(--border-color);
}
.cmdk-input > i {
  font-size: 12.5px;
  color: var(--text-muted);
}
.cmdk-input input {
  flex: 1;
  min-width: 0;
  background: transparent;
  border: none;
  outline: none;
  padding: 0;
  color: var(--text-primary);
  font-size: 13px;
  font-family: inherit;
}
.cmdk-input input::placeholder {
  color: var(--text-muted);
}
.cmdk-esc {
  font-size: 10px;
  color: var(--text-muted);
  border: 1px solid var(--border-color);
  border-radius: 4px;
  padding: 1px 5px;
}

.cmdk-list {
  max-height: 46vh;
  overflow-y: auto;
  padding: 5px;
}
.cmdk-grp {
  padding: 7px 9px 3px;
  font-size: 10.5px;
  letter-spacing: 0.05em;
  color: var(--text-muted);
}
.cmdk-item {
  display: flex;
  align-items: center;
  gap: 9px;
  width: 100%;
  padding: 8px 9px;
  background: transparent;
  border: none;
  border-radius: var(--radius-sm);
  color: var(--text-secondary);
  font-size: 12.5px;
  font-family: inherit;
  text-align: left;
  cursor: pointer;
}
.cmdk-item > i {
  width: 16px;
  text-align: center;
  font-size: 12px;
  color: var(--text-muted);
  flex: none;
}
.cmdk-item.on {
  background: var(--bg-hover);
  color: var(--text-primary);
}
.cmdk-item.on > i {
  color: var(--text-secondary);
}
.ci-title {
  flex: 0 1 auto;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.ci-sub {
  margin-left: auto;
  flex: 0 1 auto;
  max-width: 45%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 11px;
  color: var(--text-muted);
}

.cmdk-empty {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 8px;
  padding: 34px 0 30px;
  color: var(--text-muted);
  font-size: 11.5px;
}
.cmdk-empty i {
  font-size: 16px;
  opacity: 0.7;
}

.cmdk-foot {
  display: flex;
  gap: 14px;
  padding: 8px 13px;
  border-top: 1px solid var(--border-color);
  font-size: 10.5px;
  color: var(--text-muted);
}
.cmdk-foot kbd {
  font-family: inherit;
  font-size: 10px;
  color: var(--text-secondary);
  border: 1px solid var(--border-color);
  border-radius: 4px;
  padding: 0 4px;
  margin-right: 3px;
}
</style>
