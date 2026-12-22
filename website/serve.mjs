// 构建产物静态伺服（零依赖，行为对齐 GitHub Pages：未知路径回落 404.html）
// 用法：npm run build && node serve.mjs → http://localhost:18090/nanuk/
import { createServer } from 'node:http'
import { readFile } from 'node:fs/promises'
import { extname, join, normalize, sep } from 'node:path'
import { fileURLToPath } from 'node:url'

const ROOT = normalize(fileURLToPath(new URL('./dist', import.meta.url)) + sep)
const BASE = '/nanuk/'
const PORT = 18091
const MIME = {
  '.html': 'text/html; charset=utf-8',
  '.png': 'image/png',
  '.webp': 'image/webp',
  '.js': 'text/javascript; charset=utf-8',
  '.mjs': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.svg': 'image/svg+xml',
  '.ico': 'image/x-icon',
  '.json': 'application/json; charset=utf-8',
  '.woff2': 'font/woff2',
}

const server = createServer(async (req, res) => {
  try {
    let path = decodeURIComponent(new URL(req.url, 'http://x').pathname)
    if (path.startsWith(BASE)) path = path.slice(BASE.length)
    if (path === '' || path.endsWith('/')) path += 'index.html'
    let file = normalize(join(ROOT, path))
    if (!file.startsWith(ROOT)) { res.writeHead(403); res.end(); return }
    try {
      const data = await readFile(file)
      res.writeHead(200, {
        'Content-Type': MIME[extname(file).toLowerCase()] || 'application/octet-stream',
        'Cache-Control': 'no-store',
      })
      res.end(data)
    } catch {
      // GitHub Pages：未知路径由 404.html 承接（SPA 路由接手）
      const notFound = await readFile(join(ROOT, '404.html'))
      res.writeHead(404, { 'Content-Type': MIME['.html'] })
      res.end(notFound)
    }
  } catch {
    res.writeHead(500, { 'Content-Type': 'text/plain; charset=utf-8' })
    res.end('Server Error')
  }
})
server.listen(PORT, () => console.log(`Nanuk website (dist, GH-Pages-like) → http://localhost:${PORT}${BASE}`))
