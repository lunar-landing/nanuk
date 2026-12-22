// 滚动入场（等价旧站 IntersectionObserver 实现：.reveal 元素进入视口后加 .in）
let observer = null

function getObserver() {
  if (!observer) {
    observer = new IntersectionObserver(
      (entries) => {
        entries.forEach((en) => {
          if (en.isIntersecting) {
            en.target.classList.add('in')
            observer.unobserve(en.target)
          }
        })
      },
      { threshold: 0.1, rootMargin: '0px 0px -4% 0px' },
    )
  }
  return observer
}

export function observeReveals(root) {
  const els = Array.from(root.querySelectorAll('.reveal'))
  if (!els.length) return () => {}
  if (!('IntersectionObserver' in window)) {
    els.forEach((el) => el.classList.add('in'))
    return () => {}
  }
  const io = getObserver()
  els.forEach((el) => io.observe(el))
  return () => els.forEach((el) => io.unobserve(el))
}
