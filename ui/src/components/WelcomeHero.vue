<script setup lang="ts">
import TokenHeatmap from '@/components/TokenHeatmap.vue'
</script>

<template>
  <!-- 空会话欢迎 Hero（对齐旧 showWelcome）：输入框经 ChatArea 的 Teleport 移入下方锚点 -->
  <div class="welcome-hero">
    <div class="hero-head">
      <div class="hero-logo">
        <!-- 品牌 logo：北极熊（四角圆角 20%，与桌面图标/ICO 同源 icons/bear-source.png） -->
        <img src="/brand-512.png" alt="Pharos" draggable="false" />
      </div>
      <div class="hero-title">Pharos</div>
    </div>
    <div class="hero-sub">{{ $t('welcome.sub') }}</div>
    <!-- 输入框挂载锚点（ChatArea 以 querySelector 定位后 Teleport） -->
    <div class="hero-input-anchor"></div>
    <!-- 近 30 日 Token 用量迷你统计条（自侧边栏迁入：无数据整块隐藏，点击开详情弹窗） -->
    <TokenHeatmap />
  </div>
</template>
