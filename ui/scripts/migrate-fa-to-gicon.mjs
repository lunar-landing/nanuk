// fa → GIcon 一次性迁移脚本（v1 头部映射；长尾 FA 留守，动态 :class 绑定跳过人工处理）
// 用法：node ui/scripts/migrate-fa-to-gicon.mjs
import { readFileSync, writeFileSync, readdirSync, statSync } from 'node:fs'
import { join } from 'node:path'

const ROOT = join(process.cwd(), 'src')
const STRUCT = new Set(['fas', 'far', 'fab', 'fat', 'fa-solid', 'fa-regular', 'fa-brands', 'fa-light', 'fa-fw', 'fa-spin', 'fa-pulse', 'fa-fixed'])
// 设计板 docs/global-icon-set-v1.html 映射表（头部高频 36 项，同义变体并一枚）
const MAP = {
  'circle-notch': 'spinner',
  'spinner': 'spinner',
  'file-code': 'file-code',
  'check': 'check',
  'magnifying-glass': 'search',
  'times': 'x',
  'file-lines': 'file',
  'file-alt': 'file',
  'plus': 'plus',
  'globe': 'globe',
  'folder-open': 'folder',
  'folder': 'folder',
  'folder-plus': 'folder-plus',
  'search': 'search',
  'xmark': 'x',
  'exclamation-circle': 'circle-alert',
  'chevron-right': 'chevron-right',
  'chevron-down': 'chevron-down',
  'chevron-up': 'chevron-up',
  'bolt': 'bolt',
  'pen': 'pen',
  'code': 'code',
  'circle-info': 'circle-info',
  'info-circle': 'circle-info',
  'triangle-exclamation': 'triangle-alert',
  'clock': 'clock',
  'book-open': 'book-open',
  'book': 'book',
  'trash-alt': 'trash',
  'trash-can': 'trash',
  'brain': 'database',
  'eye': 'eye',
  'copy': 'copy',
  'wrench': 'wrench',
  'paperclip': 'paperclip',
  'comment': 'chat',
  'gear': 'settings',
  'download': 'download',
  'circle-check': 'circle-check',
  'circle-exclamation': 'circle-alert',
  'circle-xmark': 'circle-x',
}

function walk(dir) {
  const out = []
  for (const e of readdirSync(dir)) {
    const p = join(dir, e)
    if (statSync(p).isDirectory()) out.push(...walk(p))
    else if (e.endsWith('.vue')) out.push(p)
  }
  return out
}

let totalReplaced = 0
const skipped = []
for (const file of walk(ROOT)) {
  const src = readFileSync(file, 'utf8')
  const rel = file.slice(ROOT.length + 1)
  const line = (off) => src.slice(0, off).split('\n').length
  let n = 0
  const next = src.replace(/<i\b([^>]*?)(\/>|>(?:\s*<\/i>)?)/g, (m, attrs, close, off) => {
    const cls = attrs.match(/class="([^"]*)"/)
    if (!cls) return m                       // 动态/无 class：跳过
    if (attrs.includes(':class')) { skipped.push(`${rel}:${line(off)} 动态绑定`); return m }
    const tokens = cls[1].trim().split(/\s+/)
    const faTokens = tokens.filter((t) => t.startsWith('fa-'))
    const icons = faTokens.filter((t) => !STRUCT.has(t))
    if (icons.length !== 1) { skipped.push(`${rel}:${line(off)} 多图标或空 [${icons.join(',')}]`); return m }
    const fa = icons[0].slice(3)
    const to = MAP[fa]
    if (!to) { skipped.push(`${rel}:${line(off)} 长尾 fa-${fa}`); return m }
    const spin = faTokens.includes('fa-spin')
    const extra = tokens.filter((t) => !STRUCT.has(t) && !t.startsWith('fa-'))
    const rest = attrs.replace(/\s*class="[^"]*"/, '').trim()
    n++
    return `<GIcon name="${to}"${spin ? ' spin' : ''}${extra.length ? ` class="${extra.join(' ')}"` : ''}${rest ? ' ' + rest : ''} />`
  })
  if (n > 0) { writeFileSync(file, next); totalReplaced += n; console.log(`${rel}: ${n} replaced`) }
}
// 二次清理：首跑误保留的 fas/far 结构类（'fas' 不以 'fa-' 开头，漏过旧 filter）
let cleaned = 0
for (const file of walk(ROOT)) {
  const src = readFileSync(file, 'utf8')
  const next = src.replace(/<GIcon\b[^>]*>/g, (m) => {
    const cls = m.match(/class="([^"]*)"/)
    if (!cls) return m
    const keep = cls[1].split(/\s+/).filter((t) => t && !STRUCT.has(t) && !t.startsWith('fa-'))
    const out = m.replace(/\s*class="[^"]*"/, keep.length ? ` class="${keep.join(' ')}"` : '')
    if (out !== m) cleaned++
    return out
  })
  if (next !== src) writeFileSync(file, next)
}
console.log(`\nresidue cleaned: ${cleaned}`)
console.log(`\nTOTAL replaced: ${totalReplaced}`)
if (skipped.length) console.log(`\nSKIPPED (${skipped.length}):\n` + skipped.join('\n'))
