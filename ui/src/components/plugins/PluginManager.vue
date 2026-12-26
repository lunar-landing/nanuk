<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import PluginMarket from './PluginMarket.vue'
import GIcon from '@/components/icons/GIcon.vue'
import { uiModules } from '@/modules'
import { usePluginsStore } from '@/stores/plugins'
import { useUiStore } from '@/stores/ui'
import { installGit, installZip, type ExternalPluginInfo } from '@/api/plugins'

/**
 * 插件管理（设置 → 插件）：内置模块运行时装卸 + 外部插件安装/启停/卸载，均不重启。
 * 停用 = 导航入口、整栏视图与后台接口三层同时消失（后端门禁 + 前端过滤）；
 * 状态持久化在 ~/.nanuk/plugins.json，重启后保持。模型工具坑位在登记表中预留（v0 均未接入）。
 * 外部插件（v1）：工具型（MCP），zip 包或 git 仓库安装，装卸即时生效（新会话装配工具）。
 */
const plugins = usePluginsStore()
const ui = useUiStore()
const props = defineProps<{ marketDisabled?: boolean }>()
const market = ref(plugins.openMarketOnEntry)
if (props.marketDisabled) market.value = false
plugins.openMarketOnEntry = false
const busyId = ref('')

// ── 外部插件（状态源 = plugins store.external，导航栏同源渲染，装卸即时联动） ──
const extList = computed(() => plugins.external)
const extLoaded = ref(false)
const installOpen = ref(false)
const installMenuOpen = ref(false)
const installMode = ref<'zip' | 'git'>('zip')
const gitUrl = ref('')
const installBusy = ref(false)
const zipInput = ref<HTMLInputElement | null>(null)

function selectInstallMode(mode: 'zip' | 'git') {
  installMode.value = mode
  installOpen.value = true
  installMenuOpen.value = false
}

function openPluginMarket() {
  installMenuOpen.value = false
  installOpen.value = false
  market.value = true
}

async function loadExt() {
  await plugins.loadExternal()
  extLoaded.value = true
}

async function toggleExternal(p: ExternalPluginInfo) {
  if (busyId.value) return
  busyId.value = p.id
  try {
    if (p.enabled) {
      await plugins.disableExternal(p.id)
      ui.toast('success', `插件「${p.name}」已停用：导航入口、界面与工具已即时卸下`)
    } else {
      await plugins.enableExternal(p.id)
      ui.toast('success', `插件「${p.name}」已启用`)
    }
  } catch (e) {
    ui.toast('error', e instanceof Error ? e.message : String(e))
  } finally {
    busyId.value = ''
  }
}

async function removeExternal(p: ExternalPluginInfo) {
  if (busyId.value) return
  const ok = await ui.confirm({
    title: `卸载插件「${p.name}」？`,
    message: '将删除插件目录与全部本地状态，卸载后其工具不可再用。内置模块不受影响。',
    danger: true,
    confirmText: '卸载',
  })
  if (!ok) return
  busyId.value = p.id
  try {
    await plugins.uninstallExternal(p.id)
    ui.toast('success', `插件「${p.name}」已卸载`)
  } catch (e) {
    ui.toast('error', e instanceof Error ? e.message : String(e))
  } finally {
    busyId.value = ''
  }
}

function pickZip() {
  zipInput.value?.click()
}

async function onZipPicked(e: Event) {
  const input = e.target as HTMLInputElement
  const file = input.files?.[0]
  input.value = ''
  if (!file) return
  installBusy.value = true
  try {
    const r = await installZip(file)
    ui.toast('success', `插件「${r.plugin.name}」安装成功，已自动装载`)
    installOpen.value = false
    await loadExt()
  } catch (err) {
    ui.toast('error', err instanceof Error ? err.message : String(err))
  } finally {
    installBusy.value = false
  }
}

async function onGitInstall() {
  if (installBusy.value || !gitUrl.value.trim()) return
  installBusy.value = true
  try {
    const r = await installGit(gitUrl.value.trim())
    ui.toast('success', `插件「${r.plugin.name}」安装成功，已自动装载`)
    installOpen.value = false
    gitUrl.value = ''
    await loadExt()
  } catch (err) {
    ui.toast('error', err instanceof Error ? err.message : String(err))
  } finally {
    installBusy.value = false
  }
}

// ── 内置模块 ──
async function toggle(id: string, to: boolean) {
  if (busyId.value) return
  busyId.value = id
  try {
    if (to) await plugins.enable(id)
    else {
      await plugins.disable(id)
      ui.toast('success', '插件已停用：导航入口、界面与接口已即时卸下')
    }
  } catch (e) {
    ui.toast('error', e instanceof Error ? e.message : String(e))
  } finally {
    busyId.value = ''
  }
}

/** 路由数展示用（登记表自省） */
function routeCount(id: string): number {
  return plugins.modules.find((m) => m.id === id)?.routes.length ?? 0
}

onMounted(() => {
  if (!plugins.loaded) void plugins.load()
  void loadExt()
})
</script>

<template>
  <div class="pg-wrap">
    <nav v-if="!props.marketDisabled" class="pg-tabs" aria-label="插件管理">
      <button class="pg-btn" :class="{ primary: !market }" :aria-pressed="!market" @click="market = false">我的插件</button>
      <button class="pg-btn" :class="{ primary: market }" :aria-pressed="market" @click="market = true">全部插件</button>
    </nav>
    <PluginMarket v-if="market" @manage="market = false" />
    <template v-else>
    <div class="pg-note">
      <GIcon name="circle-info" />
      <span>装卸即时生效，无需重启。停用 = 导航入口、整栏视图与后台接口全部卸下；状态已持久化，重启后保持。</span>
    </div>

    <!-- 外部插件 -->
    <div class="pg-sec">
      <div class="pg-sec-hd">
        <span>外部插件</span>
        <span class="cnt" v-if="extList.length">{{ extList.length }}</span>
        <span class="sp"></span>
        <div class="pg-install-menu-wrap">
          <button class="pg-btn primary" @click="installMenuOpen = !installMenuOpen">
            <GIcon name="plus" />安装插件<GIcon name="chevron-down" />
          </button>
          <div v-if="installMenuOpen" class="pg-install-menu">
            <button type="button" @click="selectInstallMode('zip')"><GIcon name="folder-plus" />从 ZIP 包安装</button>
            <button type="button" @click="selectInstallMode('git')"><GIcon name="code" />从 Git 仓库安装</button>
            <button type="button" @click="openPluginMarket"><GIcon name="store" />前往插件市场</button>
          </div>
        </div>
      </div>

      <!-- 安装面板：zip / git 两种来源 -->
      <div v-if="installOpen" class="pg-install">
        <div v-if="installMode === 'zip'" class="pg-install-body">
          <input ref="zipInput" type="file" accept=".zip" style="display: none" @change="onZipPicked" />
          <button class="pg-btn" :disabled="installBusy" @click="pickZip">
            <GIcon name="folder-plus" />{{ installBusy ? '安装中…' : '选择 zip 包并安装' }}
          </button>
          <span class="hint">包内根目录（或唯一子目录）需含 plugin.json，type=mcp</span>
        </div>
        <div v-else class="pg-install-body">
          <input
            v-model="gitUrl"
            class="pg-input"
            type="text"
            placeholder="https://github.com/you/your-plugin.git"
            @keyup.enter="onGitInstall"
          />
          <button class="pg-btn primary" :disabled="installBusy || !gitUrl.trim()" @click="onGitInstall">
            {{ installBusy ? '克隆安装中…' : '克隆并安装' }}
          </button>
          <span class="hint">浅克隆（--depth 1），仓库根或子目录需含 plugin.json</span>
        </div>
      </div>

      <div v-if="extLoaded && extList.length === 0" class="pg-empty">尚未安装外部插件</div>
      <div v-for="p in extList" :key="p.id" class="pg-card" :class="{ off: !p.enabled }">
        <div class="pg-ic"><GIcon name="puzzle" /></div>
        <div class="pg-bd">
          <div class="pg-hd">
            <span class="nm">{{ p.name }}</span>
            <span class="mid">{{ p.id }} · v{{ p.version || '?' }}</span>
          </div>
          <div class="desc">{{ p.description || '（无描述）' }}</div>
          <div v-if="p.author" class="meta">{{ p.author }}</div>
        </div>
        <div class="pg-acts">
          <label class="toggle-switch" :title="p.enabled ? '停用' : '启用'">
            <input
              type="checkbox"
              :checked="p.enabled"
              :disabled="busyId === p.id"
              :aria-label="p.name"
              @change="toggleExternal(p)"
            />
            <span class="toggle-slider"></span>
          </label>
          <button class="pg-btn danger" :disabled="busyId === p.id" @click="removeExternal(p)">卸载</button>
        </div>
      </div>
    </div>

    <!-- 内置模块 -->
    <div class="pg-sec">
      <div class="pg-sec-hd"><span>内置模块</span><span class="cnt">{{ uiModules.length }}</span></div>
      <div class="pg-list">
        <div v-for="m in uiModules" :key="m.id" class="pg-card" :class="{ off: !plugins.isEnabled(m.id) }">
          <div class="pg-ic"><GIcon :name="m.icon" /></div>
          <div class="pg-bd">
            <div class="pg-hd">
              <span class="nm">{{ m.label }}</span>
              <span class="mid">{{ m.id }}</span>
            </div>
            <div class="desc">{{ m.desc }}</div>
            <div class="meta">
              <span>接口 {{ routeCount(m.id) }} 条</span>
              <span class="d">·</span>
              <span>模型工具坑位 {{ (plugins.modules.find((x) => x.id === m.id)?.tools.length ?? 0) ? '已接入' : '预留' }}</span>
            </div>
          </div>
          <label class="toggle-switch" :title="plugins.isEnabled(m.id) ? '停用' : '启用'">
            <input
              type="checkbox"
              :checked="plugins.isEnabled(m.id)"
              :disabled="busyId === m.id"
              :aria-label="m.label"
              @change="toggle(m.id, ($event.target as HTMLInputElement).checked)"
            />
            <span class="toggle-slider"></span>
          </label>
        </div>
      </div>
    </div>

    <div class="pg-note">
      <GIcon name="circle-info" />
      <span>安装或卸载插件后无需重启应用。新安装的插件提供的工具可在新会话中使用。</span>
    </div>
    </template>
  </div>
</template>

<style scoped>
.pg-tabs {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  align-self: flex-start;
  padding: 3px;
  border: 1px solid var(--border-color);
  border-radius: 10px;
  background: var(--bg-input);
}
.pg-wrap {
  display: flex;
  flex-direction: column;
  gap: 14px;
}
.pg-note {
  display: flex;
  align-items: flex-start;
  gap: 9px;
  font-size: 12px;
  color: var(--text-secondary);
  background: var(--bg-blockquote);
  border-radius: 10px;
  padding: 10px 14px;
  line-height: 1.7;
}
.pg-note svg {
  flex-shrink: 0;
  margin-top: 2px;
  color: var(--accent);
}
.pg-sec {
  display: flex;
  flex-direction: column;
  gap: 10px;
}
.pg-sec-hd {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 13px;
  font-weight: 650;
  color: var(--text-primary);
}
.pg-sec-hd .cnt {
  font-family: 'JetBrains Mono', monospace;
  font-size: 10.5px;
  color: var(--text-secondary);
  background: var(--bg-input);
  border-radius: 9px;
  padding: 1px 8px;
}
.pg-sec-hd .sp {
  flex: 1;
}
.pg-list {
  display: flex;
  flex-direction: column;
  gap: 10px;
}
.pg-card {
  display: flex;
  align-items: center;
  gap: 13px;
  padding: 14px 16px;
  background: var(--bg-card);
  border: 1px solid var(--border-color);
  border-radius: 12px;
  transition: opacity 0.15s ease, border-color 0.16s ease, transform 0.16s ease;
}
.pg-card:hover {
  border-color: color-mix(in srgb, var(--text-muted) 55%, var(--border-color));
  transform: translateY(-1px);
}
.pg-card.off > * {
  opacity: 0.62;
}
.pg-ic {
  width: 38px;
  height: 38px;
  border-radius: 10px;
  background: var(--bg-blockquote);
  display: flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
  color: var(--accent);
}
.pg-bd {
  flex: 1;
  min-width: 0;
}
.pg-hd {
  display: flex;
  align-items: center;
  gap: 8px;
}
.pg-hd .nm {
  font-size: 13.5px;
  font-weight: 650;
  color: var(--text-primary);
}
.pg-hd .mid,
.meta .mono {
  font-family: 'JetBrains Mono', monospace;
  font-size: 10.5px;
  color: var(--text-muted);
}
.desc {
  font-size: 12px;
  color: var(--text-secondary);
  line-height: 1.6;
  margin-top: 4px;
}
.meta {
  display: flex;
  align-items: center;
  gap: 7px;
  margin-top: 5px;
  font-size: 11px;
  color: var(--text-muted);
}
.meta .d {
  color: var(--text-muted);
  opacity: 0.6;
}
.pg-acts {
  display: flex;
  gap: 7px;
  flex-shrink: 0;
}
.pg-btn {
  flex-shrink: 0;
  display: inline-flex;
  align-items: center;
  gap: 6px;
  height: 30px;
  padding: 0 14px;
  border-radius: 9px;
  border: 1px solid var(--border-color);
  background: transparent;
  color: var(--text-secondary);
  font-family: inherit;
  font-size: 12px;
  font-weight: 500;
  cursor: pointer;
  transition: all 0.15s ease;
}
.pg-btn svg {
  font-size: 11px;
}
.pg-btn:hover {
  color: var(--text-primary);
  border-color: var(--text-secondary);
}
.pg-btn.primary {
  background: var(--accent);
  border-color: var(--accent);
  color: var(--accent-ink, #0a0e14);
  font-weight: 600;
}
.pg-btn.primary:hover {
  opacity: 0.88;
}
.pg-btn.danger:hover {
  color: var(--error, #e5534b);
  border-color: var(--error, #e5534b);
}
.pg-btn:disabled {
  opacity: 0.5;
  cursor: default;
}
.pg-install {
  background: var(--bg-blockquote);
  border-radius: 12px;
  padding: 12px 14px;
  display: flex;
  flex-direction: column;
  gap: 10px;
}
.pg-install-menu-wrap { position: relative; }
.pg-install-menu { position: absolute; z-index: 10; top: calc(100% + 7px); right: 0; min-width: 190px; padding: 5px; border: 1px solid var(--border-color); border-radius: 11px; background: var(--bg-card); box-shadow: 0 12px 30px rgba(0,0,0,.18); }
.pg-install-menu button { display: flex; align-items: center; gap: 8px; width: 100%; padding: 8px 10px; border: 0; border-radius: 7px; background: transparent; color: var(--text-primary); font: inherit; font-size: 12px; text-align: left; cursor: pointer; }
.pg-install-menu button:hover { background: var(--bg-active); }
.pg-tabs button {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  height: 30px;
  padding: 0 13px;
  border: 0;
  border-radius: 7px;
  background: transparent;
  color: var(--text-secondary);
  font-family: inherit;
  font-size: 12px;
  line-height: 1;
  cursor: pointer;
}
.pg-tabs button.primary,
.pg-tabs button[aria-pressed='true'] {
  border-color: transparent;
  background: var(--bg-active);
  color: var(--text-primary);
  box-shadow: 0 1px 3px rgba(0, 0, 0, .18);
}
.pg-install-body {
  display: flex;
  align-items: center;
  gap: 10px;
  flex-wrap: wrap;
}
.pg-input {
  flex: 1;
  min-width: 260px;
  height: 32px;
  padding: 0 10px;
  background: var(--bg-input);
  border: none;
  border-radius: 8px;
  color: var(--text-primary);
  font-family: inherit;
  font-size: 12.5px;
  outline: none;
}
.pg-hint,
.hint {
  font-size: 11px;
  color: var(--text-muted);
  line-height: 1.6;
}
.pg-empty {
  text-align: center;
  font-size: 12px;
  color: var(--text-muted);
  padding: 14px 0;
  background: var(--bg-card);
  border-radius: 10px;
}
</style>
