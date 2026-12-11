<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { usePreviewStore } from '@/stores/preview'
import BrowserPane from './BrowserPane.vue'

/**
 * 聊天位文件预览视图：工作区文件签（preview store）存在且未收起时占住聊天区位置
 * （ChatArea/ChatTerminal 让位，工作区面板保持原位不受影响），支持多签。
 * 「回到会话」收起预览但保留签；再点任何文件（打开动作）重新展开；签全关同样回聊天。
 * 钮以 leading 槽塞进 BrowserPane 签条行首（sticky），是真实布局位故不与首签重叠。
 * 内联页/外部网页不走这里（面板浏览器签，browser store）。
 * 内容渲染复用 BrowserPane(pane=chat)（多签条 + 地址栏动作 + iframe / FilePreview）。
 */
const { t } = useI18n()
const preview = usePreviewStore()
</script>

<template>
  <div v-show="!preview.chatVisible" class="ftv">
    <BrowserPane>
      <template #leading>
        <!-- 回到会话：收起预览区保留签；签条行首 sticky 元素，与首签互不重叠且横向滚动时不被卷走 -->
        <button class="ftv-back" :title="t('wsPanel.backToChat')" @click="preview.hidden = true">
          <GIcon name="chevron-right" class="ftv-back-ico" />
          <span>{{ t('wsPanel.backToChat') }}</span>
        </button>
      </template>
    </BrowserPane>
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
/* 回到会话钮：签条行首 sticky 元素（实心底 + 右缘发丝线），占真实布局位故与首签互不重叠，
   签多横向滚动时仍钉在左端不被卷走 */
.ftv-back {
  position: sticky;
  left: 0;
  z-index: 2;
  flex-shrink: 0;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 28px;
  margin-bottom: 4px;
  padding: 0 11px 0 12px;
  background: var(--bg-app);
  border: none;
  border-right: 1px solid var(--border-color);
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
