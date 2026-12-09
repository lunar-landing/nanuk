<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { usePreviewStore } from '@/stores/preview'
import BrowserPane from './BrowserPane.vue'

/**
 * 聊天位文件预览视图：工作区文件签（preview store）存在且未收起时占住聊天区位置
 * （ChatArea/ChatTerminal 让位，工作区面板保持原位不受影响），支持多签。
 * 「回到会话」收起预览但保留签；再点任何文件（打开动作）重新展开；签全关同样回聊天。
 * 内联页/外部网页不走这里（面板浏览器签，browser store）。
 * 内容渲染复用 BrowserPane(pane=chat)（多签条 + 地址栏动作 + iframe / FilePreview）。
 */
const { t } = useI18n()
const preview = usePreviewStore()
</script>

<template>
  <div v-show="!preview.chatVisible" class="ftv">
    <!-- 回到会话：收起预览区保留签；钉在签条行右端（签多横向滚动时不被卷走） -->
    <button class="ftv-back" :title="t('wsPanel.backToChat')" @click="preview.hidden = true">
      <GIcon name="chevron-right" class="ftv-back-ico" />
      <span>{{ t('wsPanel.backToChat') }}</span>
    </button>
    <BrowserPane />
  </div>
</template>

<style>
/* 聊天位预览视图：接管 .main-content 中聊天区的 flex 位（面板是兄弟节点不受影响） */
.ftv {
  position: relative;
  flex: 1;
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
}
/* 回到会话钮：实心底 + 左缘发丝线，盖住滚动到右端的签 */
.ftv-back {
  position: absolute;
  top: 0;
  right: 0;
  z-index: 2;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 33px;
  padding: 0 12px 0 11px;
  background: var(--bg-app);
  border: none;
  border-left: 1px solid var(--border-color);
  color: var(--text-secondary);
  font-size: 11px;
  cursor: pointer;
  transition: background 0.15s ease, color 0.15s ease;
}
.ftv-back:hover {
  background: var(--bg-hover);
  color: var(--text-primary);
}
.ftv-back .g-icon {
  width: 11px;
  height: 11px;
  transform: rotate(180deg);
}
</style>
