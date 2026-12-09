// i18n 键体检：t('a.b') 用到的键 vs zh-CN.ts 定义的键（扁平化近似解析）
import { readFileSync, readdirSync, statSync } from 'node:fs'
import { join } from 'node:path'

const ROOT = 'D:/Projects/qualia-rs/ui/src'

function walk(dir, out = []) {
  for (const name of readdirSync(dir)) {
    const p = join(dir, name)
    const st = statSync(p)
    if (st.isDirectory()) walk(p, out)
    else if (/\.(vue|ts)$/.test(name) && !/i18n[/\\]/.test(p)) out.push(p)
  }
  return out
}

// 从 zh-CN.ts 提取扁平键：按缩进近似层级（2 空格一层；depth-1 = 祖先组数）
function collectDefined(file) {
  const lines = readFileSync(file, 'utf8').split('\n')
  const stack = []
  const flat = new Set()
  for (const line of lines) {
    const kv = line.match(/^(\s+)([\w$]+)\s*:\s*['"`]/)
    if (kv) {
      const depth = Math.floor(kv[1].replace(/\t/g, '  ').length / 2)
      stack.length = depth - 1
      flat.add([...stack, kv[2]].join('.'))
      continue
    }
    const m = line.match(/^(\s+)([\w$]+)\s*:\s*\{\s*$/)
    if (m) {
      const depth = Math.floor(m[1].replace(/\t/g, '  ').length / 2)
      stack.length = depth - 1
      stack.push(m[2])
    }
  }
  return flat
}

const defined = collectDefined(join(ROOT, 'i18n/zh-CN.ts'))
const used = new Map()
for (const f of walk(ROOT)) {
  const src = readFileSync(f, 'utf8')
  const re = /\bt\(\s*['"`]([\w.]+)['"`]/g
  let m
  while ((m = re.exec(src))) {
    if (!used.has(m[1])) used.set(m[1], [])
    used.get(m[1]).push(f.split('ui/src/')[1] ?? f)
  }
  // 动态键：t(tab.label) 等跳过
}

const missing = [...used.keys()].filter((k) => !defined.has(k)).sort()
console.log('== used-but-missing(按 zh-CN.ts 近似解析) ==')
for (const k of missing) console.log(k, '<-', used.get(k).slice(0, 3).join(','))
console.log('defined total:', defined.size, '| used total:', used.size)
