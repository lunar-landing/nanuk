<script setup lang="ts">
import { useUiStore } from '@/stores/ui'

/** 全局 toast 宿主：顶部居中堆叠，error 驻留更久（stores/ui.ts 队列驱动） */
const ui = useUiStore()
</script>

<template>
  <div class="app-toast-host">
    <!-- duration 显式兜底：隐藏页 transitionend 不触发会挂住离场元素，按超时强制摘除 -->
    <TransitionGroup name="app-toast" :duration="260">
      <div v-for="t in ui.toasts" :key="t.id" class="app-toast" :class="t.kind" role="status">
        <GIcon :name="t.kind === 'success' ? 'circle-check' : t.kind === 'error' ? 'circle-x' : 'circle-info'" />
        <div class="at-body">
          <span class="at-text">{{ t.text }}</span>
          <span v-if="t.sub" class="at-sub">{{ t.sub }}</span>
        </div>
      </div>
    </TransitionGroup>
  </div>
</template>

<style scoped>
.app-toast-host {
    position: fixed;
    top: 14px;
    left: 50%;
    transform: translateX(-50%);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    z-index: 700;
    pointer-events: none;
}

.app-toast {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    max-width: min(520px, calc(100vw - 48px));
    padding: 9px 16px;
    background: var(--bg-pop);
    border: 1px solid var(--border-color);
    border-radius: 10px;
    box-shadow: var(--shadow-pop);
    color: var(--text-primary);
    font-size: 12.5px;
    line-height: 1.5;
    pointer-events: auto;
}

body:not(.light-theme) .app-toast {
    /* 夜间实心：--bg-pop 去 alpha = 侧栏同族 #12151c（cmdk 配方） */
    background: #12151c;
}

.app-toast svg {
    flex-shrink: 0;
    font-size: 14px;
}

.app-toast.success svg {
    color: var(--terminal-success, #4aad80);
}

.app-toast.error svg {
    color: #e5695e;
}

.app-toast.info svg {
    color: var(--text-secondary);
}

.at-text {
    overflow: hidden;
    text-overflow: ellipsis;
    display: -webkit-box;
    -webkit-line-clamp: 3;
    -webkit-box-orient: vertical;
}

.at-body {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
}

.at-sub {
    font-size: 11px;
    color: var(--text-secondary);
    overflow: hidden;
    text-overflow: ellipsis;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    -webkit-box-orient: vertical;
}

/* 进出场：顶部滑入 + 淡出 */
.app-toast-enter-active,
.app-toast-leave-active {
    transition: opacity 0.22s ease, transform 0.22s ease;
}

.app-toast-enter-from {
    opacity: 0;
    transform: translateY(-10px);
}

.app-toast-leave-to {
    opacity: 0;
    transform: translateY(-6px);
}
</style>
