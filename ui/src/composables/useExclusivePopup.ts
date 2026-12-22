import { onBeforeUnmount, onMounted } from 'vue'

/**
 * 输入区浮层互斥：任一浮层（model/mode/perm 三 chip）打开时广播关闭其他。
 * 用法：const { broadcast } = useExclusivePopup('id', () => (open.value = false))；打开时调 broadcast()
 */
export function useExclusivePopup(id: string, close: () => void) {
  function broadcast() {
    window.dispatchEvent(new CustomEvent('popup-open', { detail: id }))
  }
  function onOtherOpen(e: Event) {
    if ((e as CustomEvent).detail !== id) close()
  }
  onMounted(() => window.addEventListener('popup-open', onOtherOpen))
  onBeforeUnmount(() => window.removeEventListener('popup-open', onOtherOpen))
  return { broadcast }
}
