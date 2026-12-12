<script setup lang="ts">
/**
 * 首次运行向导（品牌主视觉版，docs/first-run-wizard-brand-live-v1.html 拍板落地）：
 * 深空光晕 hero + 玻璃卡配置（厂商下拉/密钥/高级折叠）→ 测连（POST /api/providers/test）
 * → 写配置（PUT /api/config，与设置页 modelsPayload 同构）→ 就绪面 → 开始使用落现有欢迎态。
 * 跳过路径走琥珀变体（本会话不再拉起，由 App 落 sessionStorage；下次启动未配置仍会询问）。
 * 日间主题随 body.light-theme 全局令牌自动换肤，零分支。
 */
import { nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { testProvider, updateConfig } from '@/api/config'
import { useConfigStore } from '@/stores/config'
import { MODEL_PRESETS, getModelPreset, PROVIDER_DOT, PROVIDER_KEY_URL, type PresetType } from '@/config/modelPresets'

const emit = defineEmits<{ done: []; skip: [] }>()
const { t, locale } = useI18n()
const config = useConfigStore()

const cur = ref('deepseek')
const curType = ref<PresetType>('pay-as-you-go')
const apiKey = ref('')
const showKey = ref(false)
const baseUrl = ref('')
const modelName = ref('')
const modelCustom = ref(false) // true = 型号自由输入（预设外手输，如 glm-5.3-flash；对齐设置页「自定义模型…」口径）
const mdInput = ref<HTMLInputElement | null>(null)

/** 切入自由输入档：自动聚焦并全选（保留当前值作起点，直接打字即覆盖） */
watch(modelCustom, async (v) => {
  if (!v) return
  await nextTick()
  mdInput.value?.focus()
  mdInput.value?.select()
})
const busy = ref(false)
const tOk = ref<null | { ms: number }>(null)
const tErr = ref('')
const saved = ref(false)
const savingErr = ref('')

const preset = (id = cur.value) => getModelPreset(id)
const keyless = () => PROVIDER_KEY_URL[cur.value] === null
const vendorLabel = (id: string) => t(getModelPreset(id).labelKey)

function applyVendor() {
  const p = preset()
  const urls = p.baseUrls as Partial<Record<PresetType, string>>
  curType.value = p.types[0] ?? 'pay-as-you-go'
  modelName.value = p.models[0] ?? ''
  modelCustom.value = false
  baseUrl.value = urls[curType.value] || ''
  apiKey.value = ''
  tOk.value = null
  tErr.value = ''
}
applyVendor()

function pickType(tp: PresetType) {
  curType.value = tp
  const p = preset()
  const urls = p.baseUrls as Partial<Record<PresetType, string>>
  baseUrl.value = urls[tp] || urls[p.types[0] ?? 'pay-as-you-go'] || ''
  tOk.value = null
  tErr.value = ''
}

/* ===== 厂商下拉 ===== */
const pvOpen = ref(false)
const pvRoot = ref<HTMLElement | null>(null)

/* ===== 厂商名视觉等宽：隐藏探针按真实排版实测各名字宽度，给每个名字尾部挂一个
   像素级 inline-block 占位块（宽 = 最宽名字 − 自身宽度），右缘零残差对齐成一条竖线。
   空格补位粒度受限于空格宽（~3px），中英混排下强迫症可辨，故改用像素占位块 ===== */
const padWidths = ref<Record<string, number>>({})

async function measureNamePads() {
  const ids = Object.keys(MODEL_PRESETS)
  const texts = ids.map((id) => t(getModelPreset(id).labelKey))
  const fontFamily = getComputedStyle(document.body).fontFamily
  try {
    // 思源黑体按 unicode-range 懒分片：先显式加载这些名字用到的字块，实测才准
    await Promise.all(texts.map((tx) => document.fonts.load(`12px ${fontFamily}`, tx)))
  } catch { /* 字体加载失败时退回回退字体度量，仅影响对齐精度 */ }
  const probe = document.createElement('div')
  probe.style.cssText = `position:absolute;left:-9999px;top:0;visibility:hidden;white-space:pre;font-size:12px;font-family:${fontFamily};`
  const spans = texts.map((tx) => {
    const s = document.createElement('span')
    s.textContent = tx
    probe.appendChild(s)
    return s
  })
  document.body.appendChild(probe)
  const widths = spans.map((s) => s.getBoundingClientRect().width)
  probe.remove()
  const target = Math.max(...widths)
  const pads: Record<string, number> = {}
  ids.forEach((id, i) => { pads[id] = Math.max(0, target - widths[i]!) })
  padWidths.value = pads
}
watch(locale, () => nextTick(measureNamePads))
onMounted(() => { document.fonts.ready.then(measureNamePads) })

/* ===== 型号下拉 ===== */
const mdOpen = ref(false)
const mdRoot = ref<HTMLElement | null>(null)

function onDocClick(e: MouseEvent) {
  if (pvRoot.value && !pvRoot.value.contains(e.target as Node)) pvOpen.value = false
  if (mdRoot.value && !mdRoot.value.contains(e.target as Node)) mdOpen.value = false
}
onMounted(() => document.addEventListener('click', onDocClick))
onUnmounted(() => document.removeEventListener('click', onDocClick))

/* ===== 测连 → 保存 → 就绪 ===== */
const CTA_TEXT = '测试连接并开始'
const ctaText = ref(CTA_TEXT)

async function runTest() {
  if (busy.value || saved.value) return
  busy.value = true
  tOk.value = null
  tErr.value = ''
  ctaText.value = t('ob.testing', { name: vendorLabel(cur.value) })
  try {
    const res = await testProvider({
      provider: cur.value,
      baseUrl: baseUrl.value.trim(),
      apiKey: apiKey.value.trim(),
      model: modelName.value,
    })
    if (res.ok) {
      tOk.value = { ms: res.latencyMs ?? 0 }
      await persist()
      saved.value = true
    } else {
      tErr.value = res.error || t('ob.errGeneric')
    }
  } catch (e) {
    tErr.value = String((e as Error)?.message ?? e)
  } finally {
    busy.value = false
    ctaText.value = CTA_TEXT
  }
}

/** 写配置（与 SettingsPage.modelsPayload / PUT /api/config 契约同构）；失败不进就绪面 */
async function persist() {
  const name = modelName.value
  try {
    await updateConfig({
      defaultModel: name,
      models: [
        {
          name,
          provider: cur.value,
          type: curType.value,
          model: modelName.value,
          baseUrl: baseUrl.value.trim(),
          apiKey: apiKey.value.trim(),
        },
      ],
    })
    await config.loadAll()
  } catch (e) {
    savingErr.value = String((e as Error)?.message ?? e)
    tErr.value = savingErr.value
    throw e
  }
}
</script>

<template>
  <div class="ob-root">
    <div class="glow"></div>
    <div class="inner">
      <div class="hero">
        <img src="/brand-512.png" alt="Nanook" draggable="false" />
        <div class="nm">Nanook</div>
        <div class="sl">{{ t('switcher.brandSlogan') }} · {{ t('ob.localRun') }}</div>
        <div class="trust">
          <GIcon name="shield-check" />
          {{ t('ob.trust') }}
        </div>
      </div>

      <div class="formcol">
        <!-- 单一表单：厂商/密钥/型号/计费/接入点 常驻可见；测连通过后按钮原地变「开始使用」 -->
          <div class="fld">
            <div class="clabel">{{ t('ob.vendor') }}</div>
            <div ref="pvRoot" class="custom-select" :class="{ open: pvOpen }">
              <button class="custom-select-trigger" type="button" @click.stop="pvOpen = !pvOpen">
                <span class="tl">
                  <span class="mc" :style="{ background: PROVIDER_DOT[cur] }"></span>
                  <span class="trigger-text">{{ vendorLabel(cur) }}</span>
                </span>
                <GIcon class="trigger-arrow" name="chevron-down" />
              </button>
              <div v-if="pvOpen" class="custom-select-dropdown">
                <div
                  v-for="(p, id) in MODEL_PRESETS"
                  :key="id"
                  class="custom-option"
                  :class="{ active: id === cur }"
                  @click.stop="cur = String(id); applyVendor(); pvOpen = false"
                >
                  <span class="ol">
                    <span class="mc" :style="{ background: PROVIDER_DOT[String(id)] }"></span>
                    <span class="pname">{{ t(p.labelKey) }}<i
                      v-if="padWidths[String(id)]"
                      class="npad"
                      :style="{ width: `${padWidths[String(id)]}px` }"
                    ></i></span>
                  </span>
                  <GIcon v-if="id === cur" name="check" class="ck-ico" />
                </div>
              </div>
            </div>
          </div>

          <div class="fld">
            <div class="clabel">
              {{ t('ob.apiKey') }}
              <a v-if="!keyless()" class="lk" :href="PROVIDER_KEY_URL[cur] || undefined" target="_blank" rel="noreferrer">
                {{ t('ob.getKey') }}
                <GIcon name="external" />
              </a>
            </div>
            <div class="keywrap">
              <input
                v-model="apiKey"
                class="cinp mono"
                :type="showKey ? 'text' : 'password'"
                :placeholder="keyless() ? t('ob.noKeyNeeded') : t('ob.keyPlaceholder')"
                :disabled="keyless()"
                spellcheck="false"
                autocomplete="off"
                @keyup.enter="runTest()"
              />
              <button v-if="!keyless()" class="eye" type="button" :title="t('ob.toggleKey')" @click="showKey = !showKey">
                <GIcon name="eye" />
              </button>
            </div>
          </div>

          <div class="crow">
            <div class="cfld model-fld">
              <div class="clabel">{{ t('ob.model') }}</div>
              <input
                v-if="modelCustom"
                ref="mdInput"
                v-model="modelName"
                class="cinp mono"
                spellcheck="false"
                autocomplete="off"
                :placeholder="t('ob.modelPlaceholder')"
                @keyup.enter="runTest()"
              />
              <div v-else ref="mdRoot" class="custom-select" :class="{ open: mdOpen }">
                <button class="custom-select-trigger" type="button" @click.stop="mdOpen = !mdOpen">
                  <span class="tl"><span class="trigger-text mono">{{ modelName }}</span></span>
                  <GIcon class="trigger-arrow" name="chevron-down" />
                </button>
                <div v-if="mdOpen" class="custom-select-dropdown">
                  <div
                    v-for="m in preset().models"
                    :key="m"
                    class="custom-option"
                    :class="{ active: m === modelName }"
                    @click.stop="modelName = m; mdOpen = false"
                  >
                    <span class="ol"><span class="mono-sm">{{ m }}</span></span>
                    <GIcon v-if="m === modelName" name="check" class="ck-ico" />
                  </div>
                  <div class="custom-option opt-custom" @click.stop="modelCustom = true; mdOpen = false">
                    <span class="ol"><GIcon name="pen" /><span>{{ t('settings.modelCustom') }}</span></span>
                  </div>
                </div>
              </div>
            </div>
            <div class="cfld bill-fld">
              <div class="clabel">{{ t('ob.billing') }}</div>
              <div class="chips">
                <button
                  v-for="tp in preset().types"
                  :key="tp"
                  class="chip"
                  :class="{ on: tp === curType }"
                  type="button"
                  @click="pickType(tp)"
                >{{ t(tp === 'pay-as-you-go' ? 'settings.typePayAsYouGo' : tp === 'token-plan' ? 'settings.typeTokenPlan' : 'settings.typeFree') }}</button>
              </div>
            </div>
          </div>

          <div class="fld">
            <div class="clabel">
              {{ t('ob.baseUrl') }}
              <span class="lk" style="color: var(--text-muted); text-decoration: none;">{{ t('ob.baseUrlHint') }}</span>
            </div>
            <input v-model="baseUrl" class="cinp mono" spellcheck="false" autocomplete="off" @keyup.enter="runTest()" />
          </div>

        <!-- 主按钮/结果行/脚注常驻：测连通过后按钮原地变「开始使用」，表单始终只有一张 -->
        <button class="cta" type="button" :disabled="busy" @click="saved ? emit('done') : runTest()">
          <GIcon v-if="saved" name="check" />
          <GIcon v-else name="refresh" :spin="busy" />
          {{ saved ? t('ob.start') : ctaText }}
        </button>
        <div class="tstate" :class="{ ok: !!tOk, err: !!tErr }">
          <template v-if="tOk">
            <GIcon name="circle-check" />
            {{ t('ob.okTest') }} <span class="lat">{{ tOk.ms }}ms</span>
          </template>
          <template v-else-if="tErr">
            <GIcon name="circle-x" />
            {{ tErr }}
          </template>
        </div>
        <div class="foot-row">
          <GIcon name="shield-check" class="fgi" />
          {{ t('ob.keyLocal') }}
          <button v-if="!saved" class="skip" type="button" @click="emit('skip')">{{ t('ob.skip') }}</button>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.ob-root {
  position: fixed;
  inset: 0;
  z-index: 50;
  background: var(--bg-app);
  overflow: hidden;
}
.glow { position: absolute; inset: 0; pointer-events: none; }
.glow::before {
  content: '';
  position: absolute;
  inset: 0;
  background:
    radial-gradient(ellipse 62% 42% at 50% 16%, rgba(74, 173, 128, 0.14), transparent 70%),
    radial-gradient(ellipse 44% 34% at 74% 74%, rgba(43, 91, 180, 0.10), transparent 70%),
    radial-gradient(ellipse 40% 30% at 20% 82%, rgba(74, 173, 128, 0.06), transparent 70%);
}
.glow::after {
  content: '';
  position: absolute;
  inset: 0;
  background: radial-gradient(ellipse 56% 36% at 50% 20%, rgba(74, 173, 128, 0.10), transparent 72%);
  animation: ob-breathe 11s ease-in-out infinite alternate;
}
@keyframes ob-breathe {
  from { opacity: 0.55; }
  to { opacity: 1; }
}
@media (prefers-reduced-motion: reduce) {
  .glow::after { animation: none; }
}

.inner {
  position: relative;
  z-index: 1;
  height: 100%;
  display: flex;
  flex-direction: column;
  align-items: center;
  overflow-y: auto;
  padding: 0 24px;
}
.hero { text-align: center; padding-top: 8vh; user-select: none; flex-shrink: 0; }
.hero img { width: 96px; height: 96px; border-radius: 22px; filter: drop-shadow(0 14px 36px rgba(0, 0, 0, 0.6)); }
.hero .nm { font-size: 26px; font-weight: 700; letter-spacing: 1px; margin-top: 16px; color: var(--text-primary); }
.hero .sl { font-size: 13px; color: var(--text-secondary); margin-top: 6px; }
.hero .trust {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  margin-top: 12px;
  font-size: 11.5px;
  color: var(--text-secondary);
  border: 1px solid var(--border-color);
  background: rgba(255, 255, 255, 0.02);
  border-radius: 20px;
  padding: 4px 14px;
}
.hero .trust :deep(svg) { color: var(--green); }

.formcol {
  width: 600px;
  max-width: calc(100vw - 48px);
  margin-top: 30px;
  margin-bottom: 24px;
  background: #12151c;
  border: 1px solid rgba(255, 255, 255, 0.08);
  border-radius: 10px;
  padding: 18px 20px 16px;
  text-align: left;
  flex-shrink: 0;
}
body.light-theme .formcol { background: #ffffff; border-color: var(--border-color); }

.crow { display: flex; gap: 12px; }
.cfld { flex: 1; min-width: 0; }
.model-fld { flex: 1.35; }
.bill-fld { flex: 1; }
/* F4 敞开式：无卡无边框，字段直接立底上，16px 段距 */
.fld { margin-top: 14px; }
.fld:first-child { margin-top: 0; }
.crow { margin-top: 14px; }
.clabel { font-size: 12px; color: var(--text-secondary); margin-bottom: 7px; display: flex; align-items: center; gap: 6px; }
.clabel .lk { color: var(--green); font-size: 11px; text-decoration: none; margin-left: auto; display: inline-flex; align-items: center; gap: 3px; }
.clabel .lk:hover { text-decoration: underline; }
/* 下划线输入：无框，仅 14% 白下划线定界 */
.cinp {
  width: 100%;
  background: none;
  border: none;
  border-bottom: 1px solid rgba(255, 255, 255, 0.14);
  border-radius: 0;
  padding: 8px 2px;
  font-size: 13px;
  color: var(--text-primary);
  font-family: inherit;
  outline: none;
  transition: border-color 0.15s ease;
}
.cinp.mono { font-family: var(--mono, Consolas, monospace); font-size: 12.5px; }
.cinp:focus { border-bottom-color: rgba(230, 237, 243, 0.45); }
.cinp:disabled { opacity: 0.45; cursor: not-allowed; }
body.light-theme .cinp { border-bottom-color: rgba(31, 35, 40, 0.3); }
body.light-theme .cinp:focus { border-bottom-color: rgba(31, 35, 40, 0.55); }
.keywrap { position: relative; }
.keywrap .cinp { padding-right: 62px; }
.keywrap .eye {
  position: absolute;
  right: 2px;
  top: 50%;
  transform: translateY(-50%);
  background: none;
  border: none;
  color: var(--text-muted);
  cursor: pointer;
  padding: 4px 6px;
  border-radius: 5px;
  display: flex;
  align-items: center;
}
.keywrap .eye:hover { color: var(--text-secondary); background: var(--bg-hover); }

/* custom-select：现役口径（SettingsPage 同语言） */
.custom-select { position: relative; }
.custom-select-trigger {
  display: flex;
  text-align: left;
  align-items: center;
  justify-content: space-between;
  background: none;
  border: none;
  border-bottom: 1px solid rgba(255, 255, 255, 0.14);
  border-radius: 0;
  padding: 8px 2px;
  font-size: 13px;
  color: var(--text-primary);
  cursor: pointer;
  transition: border-color 0.15s ease;
  gap: 8px;
  width: 100%;
  font-family: inherit;
}
.custom-select-trigger:hover,
.custom-select.open .custom-select-trigger { border-bottom-color: rgba(230, 237, 243, 0.45); }
body.light-theme .custom-select-trigger { border-bottom-color: rgba(31, 35, 40, 0.3); }
body.light-theme .custom-select-trigger:hover,
body.light-theme .custom-select.open .custom-select-trigger { border-bottom-color: rgba(31, 35, 40, 0.55); }
.custom-select-trigger .tl { display: flex; align-items: center; gap: 8px; min-width: 0; flex: 1; }
.custom-select-trigger .mc { width: 10px; height: 10px; border-radius: 50%; flex-shrink: 0; }
.custom-select-trigger .trigger-text { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; }
.custom-select-trigger .trigger-text.mono { font-family: var(--mono, Consolas, monospace); font-size: 12.5px; }
.custom-select-trigger .trigger-arrow { transition: transform 0.2s ease; flex-shrink: 0; color: var(--text-muted); }
.custom-select.open .trigger-arrow { transform: rotate(180deg); }
.custom-select-dropdown {
  position: absolute;
  top: calc(100% + 4px);
  left: 0;
  right: 0;
  background: #12151c;
  border: 1px solid var(--border-color);
  border-radius: 8px;
  padding: 4px;
  box-shadow: var(--shadow-pop);
  z-index: 100;
  display: flex;
  flex-direction: column;
  gap: 2px;
  max-height: 250px;
  overflow-y: auto;
}
body.light-theme .custom-select-dropdown { background: var(--bg-pop, #ffffff); }
.custom-option {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 6px 10px;
  border-radius: 6px;
  font-size: 12px;
  color: var(--text-secondary);
  cursor: pointer;
  transition: background 0.15s ease, color 0.15s ease;
  gap: 8px;
}
.custom-option:hover { background: var(--bg-hover); color: var(--text-primary); }
.custom-option.active { color: var(--text-primary); background: var(--bg-active); }
.custom-option .ol { display: flex; align-items: center; gap: 8px; min-width: 0; }
.custom-option .pname { white-space: pre; } /* 名字内的空格（如「月之暗面 Kimi」）保真渲染 */
.custom-option .npad { display: inline-block; height: 0; } /* 等宽占位块：height:0 不撑行高，贴在基线上 */
.custom-option .mc { width: 9px; height: 9px; border-radius: 50%; flex-shrink: 0; }
.custom-option .mono-sm { font-family: var(--mono, Consolas, monospace); font-size: 10.5px; color: var(--text-muted); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.custom-option.active .mono-sm { color: var(--text-primary); }
.opt-custom { border-top: 1px solid var(--border-color); margin-top: 2px; padding-top: 7px; }
.opt-custom .ol { color: var(--text-secondary); }
.opt-custom :deep(svg) { color: var(--text-muted); }
.ck-ico { color: var(--success, #34d399); }

/* 高级折叠（仅接入点 Base URL：厂商预设值已自动填好，改自建网关/中转才需要动） */
.adv-hint { margin-top: 7px; font-size: 11px; color: var(--text-muted); }
.chips { display: flex; gap: 6px; }
.chip {
  font-size: 11px;
  color: var(--text-secondary);
  border: 1px solid var(--border-color);
  background: var(--bg-input);
  padding: 5px 12px;
  border-radius: 6px;
  cursor: pointer;
  font-family: inherit;
  transition: all 0.15s ease;
}
.chip.on { color: var(--green); border-color: rgba(74, 173, 128, 0.4); background: var(--green-soft, rgba(74, 173, 128, 0.14)); font-weight: 600; }

/* CTA 与结果行 */
.cta {
  width: 100%;
  margin-top: 20px;
  padding: 10px 0;
  font-size: 13.5px;
  font-weight: 600;
  font-family: inherit;
  color: #0a130d;
  background: var(--terminal-success, #7ee787);
  border: none;
  border-radius: 7px;
  cursor: pointer;
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  transition: background 0.15s ease, opacity 0.15s ease;
}
body.light-theme .cta { color: #ffffff; background: var(--green, #4aad80); }
.cta:hover:not(:disabled) { filter: brightness(1.05); }
.cta:disabled { opacity: 0.6; cursor: default; }
.tstate { font-size: 12px; min-height: 20px; margin-top: 9px; display: flex; align-items: center; gap: 6px; color: var(--text-secondary); }
.tstate.ok { color: var(--terminal-success, #7ee787); }
.tstate.err { color: #e5695e; }
.tstate .lat { font-family: var(--mono, Consolas, monospace); font-size: 11px; color: var(--text-secondary); }
.foot-row {
  margin-top: 10px;
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 11px;
  color: var(--text-muted);
}
.foot-row .fgi { color: var(--green); }
.foot-row .skip {
  margin-left: auto;
  background: none;
  border: none;
  color: var(--text-muted);
  font-size: 11px;
  font-family: inherit;
  cursor: pointer;
  text-decoration: underline;
  text-underline-offset: 3px;
  padding: 0;
}
.foot-row .skip:hover { color: var(--text-secondary); }
</style>
