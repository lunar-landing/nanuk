// 第二轮：切回已绑定工作区的会话 → 工作区面板图 / 聊天位预览签图 / 设置图
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'

const port = process.argv[2] ?? '9333'
const outDir = process.argv[3] ?? '.'
const sleep = (ms) => new Promise((r) => setTimeout(r, ms))

const targets = await fetch(`http://127.0.0.1:${port}/json`).then((r) => r.json())
const page = targets.find((t) => t.type === 'page' && t.url.includes('127.0.0.1:9090'))
if (!page) throw new Error('app page target not found')
const ws = new WebSocket(page.webSocketDebuggerUrl)
await new Promise((res, rej) => { ws.addEventListener('open', res); ws.addEventListener('error', rej) })

let seq = 0
const pending = new Map()
ws.addEventListener('message', (ev) => {
  const m = JSON.parse(ev.data)
  if (m.id && pending.has(m.id)) { pending.get(m.id)(m); pending.delete(m.id) }
})
function send(method, params = {}) {
  const id = ++seq
  return new Promise((res) => { pending.set(id, res); ws.send(JSON.stringify({ id, method, params })) })
}
async function evaluate(expression) {
  const r = await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true })
  if (r.result?.exceptionDetails) throw new Error(JSON.stringify(r.result.exceptionDetails).slice(0, 300))
  return r.result?.result?.value
}
async function shot(name) {
  const r = await send('Page.captureScreenshot', { format: 'png' })
  writeFileSync(join(outDir, name), Buffer.from(r.result.data, 'base64'))
  console.log('saved', name)
}
await send('Runtime.enable')
await send('Page.enable')

// 切回绑定了工作区的会话（列表第一项 = 最近使用，绑定 qualia-rs）
await evaluate(`(() => { const it = document.querySelectorAll('.conversation-list li[data-id]')[0]; if (it) it.click(); return it ? it.textContent.trim().slice(0, 24) : 'none'; })()`)
await sleep(1800)

// 工作区面板（若已开则跳过）：确认树有内容后截图
const treeInfo = await evaluate(`(() => { if (!document.querySelector('.chat-float-btn') && document.querySelector('.steps-panel')) return 'open'; const b = document.querySelector('.chat-float-btn'); if (b) b.click(); return 'clicked'; })()`)
await sleep(1200)
console.log('panel:', treeInfo, 'treeRows:', await evaluate(`document.querySelectorAll('.pf-scroll [class*=node]').length`))
await shot('workspace-dark.png')

// 聊天位文件预览签：点 Cargo.toml
await evaluate(`(() => { const rows = [...document.querySelectorAll('.pf-scroll [class*=node], .pf-scroll [class*=row]')]; const f = rows.find(el => /Cargo\\.toml/.test(el.textContent)); if (f) f.click(); return f ? 'ok' : 'no-file'; })()`)
await sleep(1400)
console.log('ftv:', await evaluate(`!!document.querySelector('.ftv') && getComputedStyle(document.querySelector('.ftv')).display !== 'none'`))
await shot('preview-dark.png')

// 设置整栏页（模型页）
await evaluate(`document.querySelector('.settings-btn').click()`)
await sleep(1000)
await shot('settings-dark.png')

ws.close()
process.exit(0)
