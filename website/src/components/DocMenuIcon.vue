<script setup>
defineProps({ name: { type: String, required: true } })
const paths = {
  'search': 'M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0m-2 5 6 6',
  'index': 'M3 3h6q3 0 3 3 0-3 3-3h6v16h-6q-3 0-3 2 0-2-3-2H3zM12 6v15',
  'chevron': 'M6 9l6 6 6-6',
  'quickstart': 'M5 13Q6 6 18 3L21 3Q21 13 12 17L5 13ZM9 9H4L2 14H6M15 15V20L10 22V17M6 17L3 21M15 8h.1',
  'models': 'M12 2 3 7v10l9 5 9-5V7ZM3 7l9 5 9-5M12 12v10',
  'forms': 'M3 4h18v16H3zM7 9l3 3-3 3m6 0h4',
  'sessions': 'M4 4h16v13H9l-5 4zM8 9h8m-8 4h5',
  'agent-md': 'M5 3h10l4 4v14H5ZM14 3v5h5M9 12h6m-6 4h5',
  'memory-cron': 'M4 10a8 8 0 1 1 1 7M4 5v6h6M12 7v6l3 2',
  'usage-security': 'M4 20V11M10 20V4M16 20V8M22 20H2',
  'compact': 'M3 8V3m0 5h5m-5 0 6-6M21 16v5m0-5h-5m5 0-6 6M3 16h5v5M21 8h-5V3',
  'mcp-skills': 'M14 5a6 6 0 0 0-7 7l-5 5 4 4 6-6a6 6 0 0 0 7-7l-4 4-5-4z',
  'plugin-market': 'M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h7v7h-7z',
  'plugin-dev': 'M7 7l-5 5 5 5m10-10 5 5-5 5M14 4l-4 16',
  'faq': 'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M9 9a3 3 0 1 1 4 3q-1 1-1 2m0 3h.1',
  'cli-reference': 'M4 5l7 7-7 7m10-1h6',
  'config': 'M4 7h5m4 0h7M4 17h9m4 0h3M9 4h4v6H9ZM13 14h4v6h-4Z',
  'changelog': 'M5 4h14v16H5zM8 9h8m-8 4h8m-8 4h4',
}
</script>

<template>
  <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor"
    stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
    <path :d="paths[name] || paths.index" />
  </svg>
</template>
