// 构建后处理：GitHub Pages 深度链接兜底（未知路径由 404.html 承接，交回 vue-router）
import { copyFile } from 'node:fs/promises'
import { fileURLToPath } from 'node:url'

const root = fileURLToPath(new URL('..', import.meta.url))
await copyFile(`${root}dist/index.html`, `${root}dist/404.html`)
console.log('dist/404.html written')
