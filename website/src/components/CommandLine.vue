<script setup>
import { ref } from 'vue'
const props = defineProps({ command: { type: String, required: true } })
const label = ref('复制')
async function copy() {
  try {
    await navigator.clipboard.writeText(props.command)
    label.value = '已复制'
  } catch {
    label.value = '请手动复制'
  }
  setTimeout(() => { label.value = '复制' }, 1800)
}
</script>
<template>
  <pre class="command"><code>{{ command }}</code><button @click="copy">{{ label }}</button></pre>
</template>
