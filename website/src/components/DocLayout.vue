<script setup>
import { DOC_GROUPS } from '../content/docsPages.js'

defineProps({ active: { type: String, default: '' }, wrapperClass: { type: String, default: '' } })

const docPath = (slug) => (slug === 'index' ? '/docs' : `/docs/${slug}`)
</script>

<template>
  <div class="wrap-wide doc-layout" :class="wrapperClass">
    <aside class="dside">
      <template v-for="grp in DOC_GROUPS" :key="grp.label">
        <div class="grp">{{ grp.label }}</div>
        <router-link
          v-for="it in grp.items"
          :key="it.slug"
          :to="docPath(it.slug)"
          :class="{ active: it.slug === active }"
        >{{ it.label }}</router-link>
      </template>
    </aside>
    <main class="dmain"><slot /></main>
  </div>
  <footer v-if="$slots.foot" class="doc-foot wrap-wide"><slot name="foot" /></footer>
</template>
