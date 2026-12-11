// Pharos → Nanook 全局改名（区分大小写四段式，文件集排除 target/dist/脚本自身）
const fs = require('fs')
const path = require('path')
const ROOT = 'D:/Projects/qualia-rs'
const SKIP_DIRS = new Set(['target', 'node_modules', 'dist', '.git', 'scripts', 'serve.log'])

function walk(dir, out) {
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    if (SKIP_DIRS.has(e.name)) continue
    const p = path.join(dir, e.name)
    if (e.isDirectory()) walk(p, out)
    else if (/\.(rs|toml|json|ts|vue|md|html|js)$/.test(e.name)) out.push(p)
  }
  return out
}

const files = walk(ROOT, [])
// 目录改名不在此轮（desktop/pharos-desktop 目录名保留，包名先改——目录名后续用户可自行改）
const REPLACEMENTS = [
  [/pharos-desktop/g, 'nanook-desktop'],
  [/pharos_desktop/g, 'nanook_desktop'],
  [/Pharos Desktop/g, 'Nanook Desktop'],
  [/pharos::/g, 'nanook::'],
  [/Pharos/g, 'Nanook'],
  [/PHAROS/g, 'NANOOK'],
  [/pharos/g, 'nanook'],
]
let touched = 0
for (const f of files) {
  const src = fs.readFileSync(f, 'utf8')
  let out = src
  for (const [re, to] of REPLACEMENTS) out = out.replace(re, to)
  if (out !== src) {
    fs.writeFileSync(f, out)
    touched++
    console.log('M', path.relative(ROOT, f))
  }
}
console.log('total touched:', touched)
