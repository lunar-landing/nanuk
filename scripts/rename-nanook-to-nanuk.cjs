// Nanook → Nanuk 全局改名（区分大小写四段式；由 rename-pharos-to-nanook.cjs 改制复用）
// 排除面：
//   target/node_modules/dist/.git/.tmp-shots —— 构建产物与历史 E2E 探针工件
//   docs/naming-board-bear-v1.html —— 命名决策全史，叙事手工维护（脚本会把「拍板 Nanook」历史改坏）
//   src/config.rs —— 迁移逻辑含 ".nanook" 来源字面量与 .pharos 历史注记，已先行手工精修
//   scripts/rename-*.cjs —— 改名脚本自身（历史脚本文件名保留，同 pharos-* 档案先例）
// 覆盖面新增：.mjs/.ps1/.bak/.lock 后缀 + scripts 目录（release.ps1/make-ppt.js/gen-intro-pptx.js 上轮被 SKIP）
const fs = require('fs')
const path = require('path')
const ROOT = 'D:/Projects/qualia-rs'
const SKIP_DIRS = new Set(['target', 'node_modules', 'dist', '.git', '.tmp-shots', 'serve.log'])
const SKIP_FILES = new Set([
  'docs/naming-board-bear-v1.html',
  'src/config.rs',
])

function walk(dir, out) {
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    if (SKIP_DIRS.has(e.name)) continue
    const p = path.join(dir, e.name)
    if (e.isDirectory()) walk(p, out)
    else {
      if (/^rename-.*\.cjs$/.test(e.name)) continue
      const rel = path.relative(ROOT, p).replace(/\\/g, '/')
      if (SKIP_FILES.has(rel)) continue
      if (/\.(rs|toml|json|ts|vue|md|html|js|mjs|ps1|bak|lock)$/.test(e.name)) out.push(p)
    }
  }
  return out
}

const files = walk(ROOT, [])
// 目录改名不在此轮（desktop/pharos-desktop 目录名保留先例；scripts/rename-pharos-to-nanook.cjs 文件名保留）
const REPLACEMENTS = [
  [/nanook-desktop/g, 'nanuk-desktop'],
  [/nanook_desktop/g, 'nanuk_desktop'],
  [/Nanook Desktop/g, 'Nanuk Desktop'],
  [/nanook::/g, 'nanuk::'],
  [/Nanook/g, 'Nanuk'],
  [/NANOOK/g, 'NANUK'],
  [/nanook/g, 'nanuk'],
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
