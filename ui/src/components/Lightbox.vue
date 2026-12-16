<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useLightbox } from '@/composables/useLightbox'

const { currentImage, close } = useLightbox()

// ── 查看态：缩放 / 旋转 / 平移 / 三档适应（窗口·宽度·1:1）/ 下载 ──
const scale = ref(1)
const rot = ref(0)
const tx = ref(0)
const ty = ref(0)
const dragging = ref(false)
const naturalW = ref(0)
const naturalH = ref(0)
let moved = false
let px = 0
let py = 0
const MIN_SCALE = 0.2
const MAX_SCALE = 12

const overlayEl = ref<HTMLElement | null>(null)
const imgEl = ref<HTMLImageElement | null>(null)

function resetView() {
  scale.value = 1
  rot.value = 0
  tx.value = 0
  ty.value = 0
  clampPan()
}
watch(currentImage, resetView)

const transformStyle = computed(() => {
  return {
    transform: `translate(${tx.value}px, ${ty.value}px) rotate(${rot.value}deg) scale(${scale.value})`,
    transition: dragging.value ? 'none' : 'transform 0.14s ease-out',
    cursor: dragging.value ? 'grabbing' : 'grab',
  }
})
const pctText = computed(() => Math.round(scale.value * 100) + '%')

/** 平移限幅：图片中心始终留在视口内（放大后拖丢了也能拖回来） */
function clampPan() {
  const el = overlayEl.value
  if (!el) return
  const limX = el.clientWidth / 2 + 40
  const limY = el.clientHeight / 2 + 40
  tx.value = Math.max(-limX, Math.min(limX, tx.value))
  ty.value = Math.max(-limY, Math.min(limY, ty.value))
}
function zoomAt(f: number) {
  scale.value = Math.min(MAX_SCALE, Math.max(MIN_SCALE, scale.value * f))
  clampPan()
}
function rotate() {
  rot.value = (rot.value + 90) % 360
  clampPan()
}
/** 三档适应：scale = 目标显示宽 / 当前 CSS 渲染宽（offsetWidth 不含 transform，是稳定的基座） */
function fitToWidth() {
  const el = imgEl.value
  if (!el || !el.offsetWidth) return
  scale.value = Math.max(0.1, (overlayEl.value?.clientWidth ?? window.innerWidth - 32) / el.offsetWidth)
  tx.value = 0
  ty.value = 0
  clampPan()
}
function fitWindow() {
  resetView()
}
function actualSize() {
  const el = imgEl.value
  if (!el || !el.offsetWidth || !naturalW.value) return
  scale.value = Math.max(0.1, naturalW.value / el.offsetWidth)
  tx.value = 0
  ty.value = 0
  clampPan()
}
/** 下载：同名落盘（同源 API 直链，download 属性即文件名） */
function downloadImage() {
  if (!currentImage.value) return
  const a = document.createElement('a')
  a.href = currentImage.value
  a.download = decodeURIComponent(currentImage.value.split('/').pop() ?? 'image')
  document.body.appendChild(a)
  a.click()
  a.remove()
}
/** 滚轮缩放（中心为锚，非 passive 监听 preventDefault 才生效） */
function onWheel(e: WheelEvent) {
  e.preventDefault()
  zoomAt(e.deltaY < 0 ? 1.15 : 1 / 1.15)
}
/** 拖拽平移：任意缩放档都可用（fit-width 的长截图靠它滚动查看） */
function onDown(e: PointerEvent) {
  dragging.value = true
  moved = false
  px = e.clientX
  py = e.clientY
  ;(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId)
}
function onMove(e: PointerEvent) {
  if (!dragging.value) return
  const dx = e.clientX - px
  const dy = e.clientY - py
  if (Math.abs(dx) + Math.abs(dy) > 2) moved = true
  tx.value += dx
  ty.value += dy
  px = e.clientX
  py = e.clientY
  clampPan()
}
function onUp() {
  dragging.value = false
}
/** 拖拽结束的 click 不触发缩放切换；点图 = 未放大时放大、已放大时复位（背景点击/Esc 关闭） */
function onImgClick(e: MouseEvent) {
  if (moved) {
    e.stopPropagation()
    moved = false
    return
  }
  e.stopPropagation()
  if (scale.value <= 1.01) zoomAt(2.5)
  else resetView()
}
function onBackdrop(e: MouseEvent) {
  if (e.target === e.currentTarget) close()
}
function onKeydown(e: KeyboardEvent) {
  if (e.key === 'Escape' && currentImage.value) close()
  if (!currentImage.value) return
  const step = e.shiftKey ? 60 : 16
  if (e.key === '+' || e.key === '=') zoomAt(1.25)
  else if (e.key === '-') zoomAt(1 / 1.25)
  else if (e.key === 'r' || e.key === 'R') rotate()
  else if (e.key === '0') fitWindow()
  else if (e.key === 'w' || e.key === 'W') fitToWidth()
  else if (e.key === '1') actualSize()
  else if (e.key === 'ArrowLeft') { tx.value -= step; clampPan(); e.preventDefault() }
  else if (e.key === 'ArrowRight') { tx.value += step; clampPan(); e.preventDefault() }
  else if (e.key === 'ArrowUp') { ty.value -= step; clampPan(); e.preventDefault() }
  else if (e.key === 'ArrowDown') { ty.value += step; clampPan(); e.preventDefault() }
}
function onImgLoad() {
  naturalW.value = imgEl.value?.naturalWidth ?? 0
  naturalH.value = imgEl.value?.naturalHeight ?? 0
}

onMounted(() => document.addEventListener('keydown', onKeydown))
onBeforeUnmount(() => document.removeEventListener('keydown', onKeydown))
</script>

<template>
  <Teleport to="body">
    <div v-show="currentImage" ref="overlayEl" class="lightbox open lb-zoomable" @click="onBackdrop" @wheel="onWheel">
      <img
        ref="imgEl"
        :src="currentImage ?? ''"
        alt=""
        :style="transformStyle"
        draggable="false"
        @load="onImgLoad"
        @pointerdown="onDown"
        @pointermove="onMove"
        @pointerup="onUp"
        @pointercancel="onUp"
        @click="onImgClick"
      />
      <!-- 查看工具条：缩放 / 旋转 / 三档适应 / 下载（点击不冒泡关闭） -->
      <div class="lb-bar" @click.stop @dblclick.stop>
        <button type="button" title="缩小 (-)" @click="zoomAt(1 / 1.25)"><GIcon name="minus" /></button>
        <span class="lb-pct">{{ pctText }}</span>
        <button type="button" title="放大 (+)" @click="zoomAt(1.25)"><GIcon name="plus" /></button>
        <span class="lb-sep"></span>
        <button type="button" class="lb-txt" title="旋转 90° (R)" @click="rotate"><GIcon name="refresh" /></button>
        <button type="button" class="lb-txt" title="适应窗口 (0)" @click="fitWindow">适应</button>
        <button type="button" class="lb-txt" title="适应宽度 (W)" @click="fitToWidth">宽度</button>
        <button type="button" class="lb-txt" title="原始尺寸 1:1 (1)" @click="actualSize">1:1</button>
        <span class="lb-sep"></span>
        <button type="button" title="下载图片" @click="downloadImage"><GIcon name="download" /></button>
      </div>
    </div>
  </Teleport>
</template>
