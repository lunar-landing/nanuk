// 构建后处理：GitHub Pages 深度链接兜底（未知路径由 404.html 承接，交回 vue-router）
import { copyFile, mkdir, readFile, writeFile } from 'node:fs/promises'
import { fileURLToPath } from 'node:url'

const root = fileURLToPath(new URL('..', import.meta.url))
// 资源市场有独立的分享链接，直接访问也应返回 HTTP 200。
await mkdir(`${root}dist/plugins`, { recursive: true })
await copyFile(`${root}dist/index.html`, `${root}dist/plugins/index.html`)
await copyFile(`${root}dist/index.html`, `${root}dist/404.html`)
console.log('dist/404.html written')

// Publish a same-origin snapshot for fast previews. New listings still load from the live index.
const source = process.env.NANUK_MARKET_SOURCE
if (source) {
  const index = JSON.parse(await readFile(source + '/index.json', 'utf8'))
  for (const kind of ['plugin', 'pet']) {
    for (const item of index[kind + 's']) {
      if (!/^[a-z0-9-]+$/.test(item.id)) throw Error('Invalid resource ID')
      const page = root + 'dist/plugins/' + kind + '/' + item.id
      await mkdir(page, { recursive: true })
      await copyFile(root + 'dist/index.html', page + '/index.html')
      if (kind !== 'pet') continue
      const from = source + '/pets/' + item.id
      const pack = JSON.parse(await readFile(from + '/pet.json', 'utf8'))
      if (pack.version !== item.version) continue
      const dest = root + 'dist/market/' + item.sha256
      if (!/^[a-f0-9]{64}$/.test(item.sha256)) throw Error('Invalid package hash')
      await mkdir(dest, { recursive: true })
      const files = [...Object.values(pack.animations), ...(pack.extras || []), pack.preview || pack.animations.idle]
      for (const name of new Set(files)) {
        if (!/^[a-z0-9-]+\.webp$/.test(name)) throw Error('Invalid preview file')
        await copyFile(from + '/' + name, dest + '/' + name)
      }
      await copyFile(from + '/pet.json', dest + '/pet.json')
      item.localPreview = pack.preview || pack.animations.idle
    }
  }
  await writeFile(root + 'dist/market.json', JSON.stringify(index))
}
