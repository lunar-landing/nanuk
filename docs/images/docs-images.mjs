// Pharos README 文档截图：无头 Edge CDP 驱动（原生 WS，免 ws 包）
// 用法：node docs-images.mjs <cdpPort> <outDir>
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'

const port = process.argv[2] ?? '9333'
const outDir = process.argv[3] ?? '.'
const sleep = (ms) => new Promise((r) => setTimeout(r, ms))

// 取第一个 about:blank 页面目标（/json/new 在 Edge headless 下导航不可靠，改走 Page.navigate）
const targets = await fetch(`http://127.0.0.1:${port}/json`).then((r) => r.json())
const page = targets.find((t) => t.type === 'page')
if (!page) throw new Error('no page target')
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
await send('Page.navigate', { url: 'http://127.0.0.1:9090/' })
await sleep(3500) // 等导航 + 应用首屏
// 钉中文界面（无头 Edge 默认 en locale）
await evaluate(`localStorage.setItem('codex-locale', 'zh-CN')`)
await send('Page.reload')
await sleep(3000) // 重载 + 会话列表

// 1) 欢迎页：新建会话 → 空聊天 Hero
await evaluate(`document.querySelector('[title="新建会话"]').click()`)
await sleep(800)
await shot('welcome-dark.png')

// 2) 工作区面板：右上悬浮钮展开（默认文件页签 + 目录树）
await evaluate(`document.querySelector('.chat-float-btn').click()`)
await sleep(900)
await shot('workspace-dark.png')

// 3) 聊天位文件预览签：点树里的代码文件
await evaluate(`(() => { const rows = [...document.querySelectorAll('.pf-scroll [class*=node], .pf-scroll [class*=row]')]; const f = rows.find(el => /\\.(rs|ts|json|toml)$/i.test(el.textContent.trim())); if (f) f.click(); return f ? f.textContent.trim().slice(0, 30) : 'no-file'; })()`)
await sleep(1200)
await shot('preview-dark.png')

// 4) 设置整栏页（模型页）
await evaluate(`document.querySelector('.settings-btn').click()`)
await sleep(900)
await shot('settings-dark.png')

ws.close()
process.exit(0)
