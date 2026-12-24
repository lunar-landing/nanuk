<template>
  <svg
    class="g-icon"
    :class="{ 'g-icon--spin': spin }"
    :data-name="name"
    viewBox="0 0 24 24"
    aria-hidden="true"
    fill="none"
    stroke="currentColor"
    stroke-width="1.8"
    stroke-linecap="round"
    stroke-linejoin="round"
    v-html="paths[name] || paths['puzzle'] || ''"
  />
</template>

<script setup lang="ts">
withDefaults(defineProps<{ name: string; spin?: boolean }>(), { spin: false })

// 全局图标字典：24 网格 / 1.8 线宽 / 圆角端点 / 纯描边 currentColor
// 设计规格与逐枚预览：docs/global-icon-set-v1.html（v1 · 高频 45 枚，长尾 FontAwesome 留守）
const paths: Record<string, string> = {
  // ── 会话与输入 ──
  chat: '<path d="M12 4c-4.7 0-8.5 3.2-8.5 7.2 0 2 .9 3.8 2.4 5.2-.1 1.2-.6 2.4-1.5 3.3 1.6-.1 3.1-.7 4.3-1.6 1 .3 2.1.5 3.3.5 4.7 0 8.5-3.2 8.5-7.4S16.7 4 12 4z"/>',
  plus: '<path d="M12 5.5v13M5.5 12h13"/>',
  send: '<path d="M12 18.5v-13M6.5 11 12 5.5 17.5 11"/>',
  stop: '<rect x="7.5" y="7.5" width="9" height="9" rx="2"/>',
  paperclip: '<path d="m21.44 11.05-9.19 9.19a6 6 0 0 1-8.49-8.49l8.57-8.57A4 4 0 1 1 18 8.84l-8.59 8.57a2 2 0 0 1-2.83-2.83l8.49-8.48"/>',
  compress: '<path d="M4 14.5h6v6M20 9.5h-6v-6M13.7 9.7l6.7-6.7M3.6 20.4l6.7-6.7"/>',
  terminal: '<path d="M5.5 7.5 10 12l-4.5 4.5M12.5 16.5H18"/>',
  // ── 导航与视图 ──
  search: '<circle cx="11" cy="11" r="6.5"/><path d="M15.8 15.8 20.5 20.5"/>',
  'chart-line': '<path d="M3.5 3.5v15a2 2 0 0 0 2 2h15"/><path d="M7 15.5l3.5-4.5 3.5 3 4.5-6"/>',
  refresh: '<path d="M3 12a9 9 0 0 1 15-6.706L21 8"/><path d="M21 3v5h-5"/><path d="M21 12a9 9 0 0 1-15 6.706L3 16"/><path d="M3 21v-5h5"/>',
  panel: '<rect x="3.5" y="4.5" width="17" height="15" rx="2.5"/><path d="M9.5 4.5v15"/>',
  list: '<path d="M9 6.5h10.5M9 12h10.5M9 17.5h10.5M5 6.5h.01M5 12h.01M5 17.5h.01"/>',
  'chevron-down': '<path d="m7 10 5 5 5-5"/>',
  'chevron-right': '<path d="m10 7 5 5-5 5"/>',
  'chevron-up': '<path d="m7 14 5-5 5 5"/>',
  // ── 资源与对象 ──
  folder: '<path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z"/>',
  archive: '<rect x="3.5" y="4" width="17" height="4.5" rx="1.5"/><path d="M5 8.5V18a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8.5"/><path d="M10 12h4"/>',
  'archive-restore': '<rect x="3.5" y="4" width="17" height="4.5" rx="1.5"/><path d="M5 8.5V18a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8.5"/><path d="M12 16.5v-5M9.8 13.2 12 11l2.2 2.2"/>',
  'paw-print': '<circle cx="11" cy="4.5" r="1.9"/><circle cx="17.8" cy="8" r="1.9"/><circle cx="19.8" cy="15.2" r="1.9"/><path d="M9.2 10.6a5.2 5.2 0 0 1 5.2 5.2v2.4a3.4 3.4 0 0 1-6.65.95L7 17.6l-1.35-1.35a3.4 3.4 0 0 1 .64-5.06l2.91-1.58z"/>',
  'folder-plus': '<path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z"/><path d="M12 11.5v5.5M9.25 14.2h5.5"/>',
  file: '<path d="M14.5 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7.5L14.5 2z"/><path d="M14 2v6h6"/>',
  'file-code': '<path d="M14.5 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7.5L14.5 2z"/><path d="M14 2v6h6"/><path d="m10 12.5-2 2.5 2 2.5M14 12.5l2 2.5-2 2.5"/>',
  book: '<path d="M4 19.5V5a2 2 0 0 1 2-2h14v16H6a2 2 0 0 0-2 2zm0 0a2 2 0 0 0 2 2h14"/><path d="M9 7h7"/>',
  'book-open': '<path d="M12 6.8c-1.5-1.4-3.5-2-5.8-2H3.6V18h2.6c2.3 0 4.3.6 5.8 2 1.5-1.4 3.5-2 5.8-2h2.6V4.8H17.8c-2.3 0-4.3.6-5.8 2z"/><path d="M12 6.8v13"/>',
  cpu: '<rect x="6.5" y="6.5" width="11" height="11" rx="2"/><rect x="10" y="10" width="4" height="4" rx="1"/><path d="M12 3.5v3M12 17.5v3M3.5 12h3M17.5 12h3"/>',
  bell: '<path d="M18 8A6 6 0 0 0 6 8c0 7-3 9-3 9h18s-3-2-3-9"/><path d="M13.73 21a2 2 0 0 1-3.46 0"/>',
  server: '<rect x="4.5" y="4" width="15" height="6.5" rx="2"/><rect x="4.5" y="13.5" width="15" height="6.5" rx="2"/><path d="M7.5 7.25h.01M7.5 16.75h.01"/>',
  palette: '<path d="M12 3.5c-4.8 0-8.6 3.5-8.6 7.9 0 4.5 3.6 7.6 8.2 7.6 1.3 0 2.2-.9 2.2-2 0-.7-.4-1.2-.8-1.7-.2-.3-.4-.6-.4-.9 0-.8.7-1.4 1.5-1.4h1.7c2.4 0 4.7-1.5 4.7-4.2 0-3.4-3.4-5.3-8.5-5.3z"/><path d="M8 8.2h.01M12 6.8h.01M16 8.2h.01M6.8 12h.01"/>',
  database: '<ellipse cx="12" cy="6" rx="7.5" ry="2.8"/><path d="M4.5 6v12M19.5 6v12M4.5 12c0 1.5 3.4 2.8 7.5 2.8s7.5-1.3 7.5-2.8M4.5 18c0 1.5 3.4 2.8 7.5 2.8s7.5-1.3 7.5-2.8"/>',
  bolt: '<path d="M13.5 3.5 6 13.5h5.5L10 20.5 18 10h-5.5l1-6.5z"/>',
  wrench: '<path d="M14.7 6.3a1 1 0 0 0 0 1.4l1 1a1 1 0 0 0 1.4 0l3.77-3.77a6 6 0 0 1-7.94 7.94l-6.91 6.91a2.12 2.12 0 0 1-3-3l6.91-6.91a6 6 0 0 1 7.94-7.94l-3.76 3.76z"/>',
  puzzle: '<path d="M10.2 3.6a1.8 1.8 0 0 1 3.6 0v1.6h3.4a1.4 1.4 0 0 1 1.4 1.4v3.4h1.6a1.8 1.8 0 0 1 0 3.6h-1.6v3.4a1.4 1.4 0 0 1-1.4 1.4h-3.4v-1.6a1.8 1.8 0 0 0-3.6 0v1.6H6.8a1.4 1.4 0 0 1-1.4-1.4v-3.4H3.8a1.8 1.8 0 0 1 0-3.6h1.6V6.6a1.4 1.4 0 0 1 1.4-1.4h3.4V3.6z"/>',
  globe: '<circle cx="12" cy="12" r="8.5"/><path d="M3.5 12h17M12 3.5c2.5 2.3 3.8 5.2 3.8 8.5s-1.3 6.2-3.8 8.5c-2.5-2.3-3.8-5.2-3.8-8.5s1.3-6.2 3.8-8.5z"/>',
  store: '<path d="M4 10v9.5h16V10M3 10l1.8-5h14.4L21 10"/><path d="M3 10a3 3 0 0 0 6 0 3 3 0 0 0 6 0 3 3 0 0 0 6 0M9 19.5v-5h6v5"/>',
  image: '<rect x="3.5" y="5" width="17" height="14.5" rx="2.5"/><circle cx="8.7" cy="10" r="1.7"/><path d="m4.5 17.5 4.7-4.5 4.3 4.1M13.6 15.6l3-2.8 3.9 3.6"/>',
  code: '<path d="M8.5 7 3.5 12l5 5M15.5 7l5 5-5 5"/>',
  // ── 操作 ──
  pen: '<path d="M17 3a2.85 2.85 0 1 1 4 4L7.5 20.5 2 22l1.5-5.5L17 3z"/><path d="m14.5 5.5 4 4"/>',
  copy: '<rect x="8" y="8" width="14" height="14" rx="2"/><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"/>',
  trash: '<path d="M4.5 6.5h15M8.7 6.5V5.2c0-.9.7-1.6 1.6-1.6h3.4c.9 0 1.6.7 1.6 1.6v1.3M6.2 6.5l.7 12.1c.1 1 .9 1.9 1.9 1.9h6.4c1 0 1.8-.9 1.9-1.9l.7-12.1"/>',
  retry: '<path d="M3.5 12a8.5 8.5 0 1 0 2.49-6.01M3.5 3.5v5.2h5.2"/>',
  download: '<path d="M12 4v11M7 10.5l5 5 5-5M4.5 19.5h15"/>',
  minus: '<path d="M5.5 12h13"/>',
  maximize: '<path d="M8 3.5H5A1.5 1.5 0 0 0 3.5 5v3M16 3.5h3A1.5 1.5 0 0 1 20.5 5v3M8 20.5H5A1.5 1.5 0 0 1 3.5 19v-3M16 20.5h3a1.5 1.5 0 0 0 1.5-1.5v-3"/>',
  pin: '<path d="M9.3 4h5.4l-.6 5.6 2.9 3.4H7l2.9-3.4L9.3 4zM12 13v7"/>',
  eye: '<path d="M2.5 12S6 5.8 12 5.8 21.5 12 21.5 12 18 18.2 12 18.2 2.5 12 2.5 12z"/><circle cx="12" cy="12" r="2.6"/>',
  external: '<path d="M7 17 17 7M8.5 7H17v8.5"/>',
  settings: '<circle cx="7.3" cy="7.3" r="2.9"/><path d="M10.5 7.3h9.2M4.5 16.7h6.5"/><circle cx="16.7" cy="16.7" r="2.9"/>',
  // ── 状态与系统 ──
  check: '<path d="M4.5 12.8l4.7 4.7L19.5 6.8"/>',
  'circle-check': '<circle cx="12" cy="12" r="8.5"/><path d="m8.2 12.4 2.7 2.7 5-5.3"/>',
  x: '<path d="M6 6l12 12M18 6 6 18"/>',
  'circle-x': '<circle cx="12" cy="12" r="8.5"/><path d="m9.3 9.3 5.4 5.4M14.7 9.3l-5.4 5.4"/>',
  'triangle-alert': '<path d="M12 4 2.8 19.8h18.4L12 4z"/><path d="M12 10v4.2M12 17.3h.01"/>',
  'help-circle': '<circle cx="12" cy="12" r="9.2"/><path d="M9.2 9.2a2.8 2.8 0 1 1 4.3 2.35c-.8.5-1.5 1-1.5 2.05"/><path d="M12 17.2h.01"/>',
  'circle-alert': '<circle cx="12" cy="12" r="8.5"/><path d="M12 8v5M12 16.3h.01"/>',
  'circle-info': '<circle cx="12" cy="12" r="8.5"/><path d="M12 11v5M12 7.8h.01"/>',
  'shield-check': '<path d="M12 3.5 4.5 6.5v5c0 4.4 3.1 8.3 7.5 9.5 4.4-1.2 7.5-5.1 7.5-9.5v-5L12 3.5z"/><path d="m8.8 12 2.2 2.2 4.2-4.4"/>',
  spinner: '<path d="M12 3.5a8.5 8.5 0 1 0 8.5 8.5"/>',
  clock: '<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3.5 2"/>',
}
</script>

<style scoped>
/* 仅保留不与上下文冲突的排布属性；尺寸基线在 index.css「GIcon 衔接」段
   （.g-icon 1.35em 光学补偿 + 各族钉 px）——scoped 会带 [data-v] 抬高特异性，
   尺寸写在这里会跟上下文规则打平时靠打包顺序侥幸赢，必须放全局。 */
.g-icon {
  display: inline-block;
  vertical-align: -0.18em;
  flex-shrink: 0;
}
.g-icon--spin {
  animation: g-icon-spin 1s linear infinite;
}
@keyframes g-icon-spin {
  to {
    transform: rotate(360deg);
  }
}
</style>
