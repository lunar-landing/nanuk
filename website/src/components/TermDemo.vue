<script setup>
import { onMounted, onUnmounted, ref } from 'vue'

const LINES = [
  { t: '$ nanuk 修复登录超时的 bug', p: '$ ' },
  { t: '⏸ 读  src/auth/session.rs' },
  { t: '⏸ 改  2 files  +14 −6' },
  { t: '⏸ 跑  cargo test' },
  { t: '✓ 47 passed · 会话留在 ~/.nanuk', ok: true },
]

const rows = ref([])
let disposed = false
let timer = 0

const wrap = (l, body, caret) => {
  if (l.ok) return '<span class="ok">' + body + '</span>' + caret
  return (l.p ? '<span class="p">$ </span>' : '') + body + caret
}

function typeLoop() {
  if (disposed) return
  rows.value = []
  let li = 0
  const nextLine = () => {
    if (disposed) return
    if (li >= LINES.length) {
      timer = setTimeout(() => {
        if (disposed) return
        rows.value = [{ html: '<span class="p">$ </span><span class="caret"></span>' }]
        timer = setTimeout(typeLoop, 2600)
      }, 1600)
      return
    }
    const l = LINES[li]
    const body = l.ok ? l.t : l.t.replace(/^\$ /, '')
    const idx = rows.value.push({ html: '' }) - 1
    let ci = 0
    const tick = () => {
      if (disposed) return
      if (ci <= body.length) {
        rows.value[idx].html = wrap(l, body.slice(0, ci), '<span class="caret"></span>')
        ci++
        timer = setTimeout(tick, 26)
      } else {
        rows.value[idx].html = wrap(l, body, '')
        li++
        timer = setTimeout(nextLine, 420)
      }
    }
    tick()
  }
  nextLine()
}

onMounted(() => {
  if (window.matchMedia('(prefers-reduced-motion: reduce)').matches) {
    rows.value = LINES.map((l) => ({
      html: l.ok
        ? '<span class="ok">✓ ' + l.t.replace('✓ ', '') + '</span>'
        : (l.p ? '<span class="p">$ </span>' + l.t.replace(/^\$ /, '') : l.t),
    }))
    return
  }
  typeLoop()
})
onUnmounted(() => {
  disposed = true
  clearTimeout(timer)
})
</script>

<template>
  <div class="term" aria-hidden="true">
    <p v-for="(r, i) in rows" :key="i" class="ln" v-html="r.html" />
  </div>
</template>
