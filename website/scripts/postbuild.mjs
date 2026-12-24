// 构建后处理：GitHub Pages 深度链接兜底（未知路径由 404.html 承接，交回 vue-router）
import { DOC_GROUPS } from '../src/content/docsPages.js'
import { copyFile, mkdir, readFile } from 'node:fs/promises'
import { fileURLToPath } from 'node:url'

const root = fileURLToPath(new URL('..', import.meta.url))
// README 和外部链接可直接访问文档，避免依赖 Pages 的 404 回退。
for (const { slug } of DOC_GROUPS.flatMap(group => group.items)) {
  const dir = root + 'dist/docs/' + (slug === 'index' ? '' : slug + '/')
  await mkdir(dir, { recursive: true })
  await copyFile(root + 'dist/index.html', dir + 'index.html')
}

// 资源市场有独立的分享链接，直接访问也应返回 HTTP 200。
await mkdir(`${root}dist/plugins`, { recursive: true })
await copyFile(`${root}dist/index.html`, `${root}dist/plugins/index.html`)
await copyFile(`${root}dist/index.html`, `${root}dist/404.html`)
console.log('dist/404.html written')

// Keep previously shared path-style links working. New links use /plugins/?kind=…&id=…
const source = process.env.NANUK_MARKET_SOURCE
if (source) {
  const index = JSON.parse(await readFile(source + '/index.json', 'utf8'))
  for (const kind of ['plugin', 'pet', 'theme']) {
    for (const item of (index[kind + 's'] || [])) {
      if (!/^[a-z0-9-]+$/.test(item.id)) throw Error('Invalid resource ID')
      const page = root + 'dist/plugins/' + kind + '/' + item.id
      await mkdir(page, { recursive: true })
      await copyFile(root + 'dist/index.html', page + '/index.html')
    }
  }
}
