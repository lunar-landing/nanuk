<script setup>
import BearArt from '../../components/BearArt.vue'
import DocLayout from '../../components/DocLayout.vue'
import { DOC_GROUPS } from '../../content/docsPages.js'
</script>

<template>
  <DocLayout active="index">
    <div class="warm-banner">
      <small>NANUK　/　DOCS</small>
      <h1>文档中心</h1>
      <router-link to="/docs/quickstart">第一次使用？从快速开始读起 →</router-link>
      <BearArt />
    </div>
    <section v-for="group in DOC_GROUPS.slice(1)" :key="group.label" class="grp-block">
      <h2>{{ group.label }}</h2>
      <div class="grp-cards">
        <router-link v-for="item in group.items" :key="item.slug" class="doc-card" :to="'/docs/' + item.slug">
          <b>{{ item.label }} →</b>
          <p>{{ item.description }}</p>
        </router-link>
      </div>
    </section>
  </DocLayout>
</template>
