// Run with a local Nanuk instance: node --test tests/mcp_connection_test.mjs
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { isDeepStrictEqual } from 'node:util'
import { createServer } from 'node:http'

test('MCP draft checks initialize and list tools without calling them or saving', async t => {
  const api = 'http://127.0.0.1:7520/api/config/mcp'
  const before = await (await fetch(api)).json()
  const calls = []
  const server = createServer(async (req, res) => {
    let body = ''
    for await (const part of req) body += part
    const { id, method } = JSON.parse(body)
    calls.push(method)
    if (req.url === '/timeout') return
    if (req.url === '/deny') return res.writeHead(401).end('private failure detail')
    if (req.url === '/html') return res.end('<html>not MCP</html>')
    if (method === 'initialize') {
      res.setHeader('Mcp-Session-Id', 'demo')
    } else if (req.headers['mcp-session-id'] !== 'demo') {
      return res.writeHead(403).end()
    }
    if (method === 'notifications/initialized') return res.writeHead(202).end()
    const result = method === 'initialize' ? { protocolVersion: '2024-11-05' }
      : req.url === '/invalid' ? {} : { tools: req.url === '/empty' ? [] : [{ name: 'echo' }] }
    const json = JSON.stringify({ jsonrpc: '2.0', id, result })
    if (req.url === '/events') {
      res.setHeader('Content-Type', 'text/event-stream')
      res.write('data: ' + json + '\n\n')
    } else {
      res.setHeader('Content-Type', 'application/json')
      res.end(json)
    }
  })
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve))
  t.after(() => { server.close(); server.closeAllConnections() })
  async function probe(path, transport = 'streamable-http') {
    const url = 'http://127.0.0.1:' + server.address().port + path
    const response = await fetch(api + '/test', {
      method: 'POST', headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ name: 'fixture', transport, url }),
    })
    assert.equal(response.status, 200)
    return response.json()
  }
  assert.deepEqual((await probe('/ok')).tools, ['echo'])
  assert.deepEqual(calls, ['initialize', 'notifications/initialized', 'tools/list'])
  assert.equal((await probe('/empty')).count, 0)
  assert.equal((await probe('/events')).ok, true)
  assert.deepEqual(await probe('/deny'), { ok: false, code: 'http', status: 401 })
  assert.equal((await probe('/html')).code, 'protocol')
  assert.equal((await probe('/invalid')).code, 'protocol')
  assert.equal((await probe('/', 'stdio')).code, 'unsupported')
  assert.equal((await probe('/timeout')).code, 'timeout')
  assert.ok(!calls.includes('tools/call'))
  assert.ok(isDeepStrictEqual(before, await (await fetch(api)).json()))
})
