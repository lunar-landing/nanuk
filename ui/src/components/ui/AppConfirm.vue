<script setup lang="ts">
import { nextTick, onUnmounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useUiStore } from '@/stores/ui'

/**
 * 全局站内确认对话框（替代 window.confirm）：danger=true 时确认钮红色（删除类）。
 * Esc=取消 / Enter=确认；遮罩点击=取消。Promise 由 stores/ui.confirm() 返回。
 */
const ui = useUiStore()
const { t } = useI18n()
const confirmBtn = ref<HTMLButtonElement | null>(null)

function onDocKey(e: KeyboardEvent) {
  if (!ui.confirmOpen) return
  if (e.key === 'Escape') {
    e.preventDefault()
    ui.settle(false)
  } else if (e.key === 'Enter') {
    e.preventDefault()
    ui.settle(true)
  }
}

watch(
  () => ui.confirmOpen,
  async (open) => {
    if (open) {
      document.addEventListener('keydown', onDocKey)
      await nextTick()
      confirmBtn.value?.focus()
    } else {
      document.removeEventListener('keydown', onDocKey)
    }
  },
)

onUnmounted(() => document.removeEventListener('keydown', onDocKey))
</script>

<template>
  <!-- duration 显式兜底：隐藏页 transitionend 不触发会挂住离场遮罩（元素残留仍可点），按超时强制摘除 -->
  <Transition name="ac-fade" :duration="200">
    <div v-if="ui.confirmOpen" class="app-confirm-mask" @click.self="ui.settle(false)">
      <div class="app-confirm" role="alertdialog" aria-modal="true" :aria-label="ui.confirmTitle">
        <div class="ac-title">{{ ui.confirmTitle }}</div>
        <div v-if="ui.confirmMessage" class="ac-message">{{ ui.confirmMessage }}</div>
        <div class="ac-actions">
          <button class="ac-btn ghost" type="button" @click="ui.settle(false)">
            {{ ui.confirmOpts.cancelText || t('common.cancel') }}
          </button>
          <button
            ref="confirmBtn"
            class="ac-btn solid"
            :class="{ danger: ui.confirmDanger }"
            type="button"
            @click="ui.settle(true)"
          >
            {{ ui.confirmOpts.confirmText || t('ui.confirm') }}
          </button>
        </div>
      </div>
    </div>
  </Transition>
</template>

<style scoped>
.app-confirm-mask {
    position: fixed;
    inset: 0;
    background: var(--bg-mask);
    backdrop-filter: blur(3px);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 800;
}

.app-confirm {
    width: min(380px, calc(100vw - 64px));
    padding: 20px 22px 18px;
    background: var(--bg-pop);
    border: 1px solid var(--border-color);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-pop);
}

body:not(.light-theme) .app-confirm {
    /* 夜间实心：--bg-pop 去 alpha = 侧栏同族 #12151c（cmdk 配方） */
    background: #12151c;
}

.ac-title {
    font-size: 14px;
    font-weight: 600;
    color: var(--text-primary);
    line-height: 1.5;
}

.ac-message {
    margin-top: 8px;
    font-size: 12.5px;
    color: var(--text-secondary);
    line-height: 1.6;
    overflow-wrap: anywhere;
    display: -webkit-box;
    -webkit-line-clamp: 4;
    -webkit-box-orient: vertical;
    overflow: hidden;
}

.ac-actions {
    margin-top: 18px;
    display: flex;
    justify-content: flex-end;
    gap: 10px;
}

.ac-btn {
    padding: 7px 18px;
    border-radius: 9px;
    font-size: 12.5px;
    line-height: 1.4;
    cursor: pointer;
    transition: background 0.15s, color 0.15s, border-color 0.15s;
}

.ac-btn.ghost {
    background: transparent;
    border: 1px solid var(--border-color);
    color: var(--text-secondary);
}

.ac-btn.ghost:hover {
    background: var(--bg-hover);
    color: var(--text-primary);
}

.ac-btn.solid {
    border: none;
    background: var(--accent);
    color: var(--bg-app);
    font-weight: 600;
}

.ac-btn.solid:hover {
    filter: brightness(1.08);
}

.ac-btn.solid.danger {
    background: #d4574c;
    color: #fff;
}

.ac-btn.solid.danger:hover {
    background: #c14b40;
}

.ac-btn:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
}

/* 进出场 */
.ac-fade-enter-active,
.ac-fade-leave-active {
    transition: opacity 0.18s ease;
}

.ac-fade-enter-active .app-confirm,
.ac-fade-leave-active .app-confirm {
    transition: transform 0.18s ease;
}

.ac-fade-enter-from,
.ac-fade-leave-to {
    opacity: 0;
}

.ac-fade-enter-from .app-confirm {
    transform: scale(0.96);
}
</style>
