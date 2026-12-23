// Opt in with NANUK_BIN pointing to a built Nanuk executable. Uses a disposable profile.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { spawn } from 'node:child_process'
import { mkdtemp, readFile, rm } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { createServer } from 'node:net'
import { once } from 'node:events'
import { setTimeout as wait } from 'node:timers/promises'

test('Nanuk market installs, switches and removes pets without breaking plugins', {
  skip: !process.env.NANUK_BIN,
}, async t => {
  const home = await mkdtemp(join(tmpdir(), 'nanuk-market-'))
  const probe = createServer().listen(0, '127.0.0.1')
  await once(probe, 'listening')
  const port = probe.address().port
  await new Promise(done => probe.close(done))
  const child = spawn(resolve(process.env.NANUK_BIN), ['serve', '--port', String(port)], {
    env: { ...process.env, USERPROFILE: home, HOME: home },
    windowsHide: true,
    stdio: ['ignore', 'ignore', 'inherit'],
  })
  t.after(async () => {
    if (child.exitCode === null && child.pid) {
      const closed = once(child, 'close')
      child.kill()
      await closed
    }
    await rm(home, { recursive: true, force: true })
  })
  const base = 'http://127.0.0.1:' + port
  async function api(path, method = 'GET', data) {
    const form = data instanceof FormData
    const res = await fetch(base + '/api/' + path, {
      method, headers: form ? {} : { 'Content-Type': 'application/json' },
      body: form ? data : JSON.stringify(data),
    })
    const body = await res.text()
    assert.ok(res.ok, method + ' ' + path + ': ' + res.status + ' ' + body.slice(0, 300))
    return body && JSON.parse(body)
  }
  for (let i = 0; i < 100; i++) {
    if (await fetch(base + '/ping').then(r => r.ok).catch(() => false)) break
    await wait(100)
  }
  assert.equal((await api('config')).configFile, join(home, '.nanuk', 'config.json'))
  const builtin = await api('pets')
  assert.deepEqual(builtin.map(p => p.id), ['bear', 'niumou'])
  const choose = async character => {
    await api('config', 'PUT', { pet: { character, enabled: true, size: 'medium', opacity: 1, bubble: true } })
    assert.equal((await api('config')).pet.character, character)
  }
  const upload = async (path, file) => {
    const data = new FormData()
    data.append('file', new Blob([await readFile(file)]), 'test.zip')
    return api(path, 'POST', data)
  }
  if (process.env.NANUK_PLUGIN_ZIP) {
    const plugin = await upload('plugins/install/zip', process.env.NANUK_PLUGIN_ZIP)
    assert.equal(plugin.plugin.id, 'hello-view')
    assert.ok((await fetch(base + '/plugin-ui/hello-view')).ok)
    t.diagnostic('hello-view installed and served')
  }
  const local = process.env.NANUK_PET_ZIPS
  const market = local ? [] : await api('pets/market')
  for (const id of ['desk-otter', 'diandian']) {
    if (local) await upload('pets/install', join(local, 'pet-' + id + '-1.0.0.zip'))
    else {
      const item = market.find(p => p.id === id)
      assert.ok(item, id)
      await api('pets/market/install', 'POST', { id, version: item.version })
    }
    const pack = (await api('pets')).find(p => p.id === id)
    await choose(id)
    for (const name of [...Object.values(pack.animations), ...pack.extras]) {
      const res = await fetch(base + pack.base + name)
      assert.equal(res.headers.get('content-type'), 'image/webp')
      assert.equal(Buffer.from(await res.arrayBuffer()).toString('ascii', 8, 12), 'WEBP')
    }
    assert.equal((await fetch(base + '/api/pets/' + id, { method: 'DELETE' })).status, 400)
    await choose('bear')
    await api('pets/' + id, 'DELETE')
    assert.equal((await fetch(base + pack.base + pack.preview)).status, 404)
    t.diagnostic(id + ' installed, selected, served and removed')
  }
  assert.deepEqual(await api('pets'), builtin)
  if (process.env.NANUK_PLUGIN_ZIP) {
    assert.ok((await fetch(base + '/plugin-ui/hello-view')).ok)
    await api('plugins/external/hello-view', 'DELETE')
  }
})
