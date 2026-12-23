// node --test tests/chat_queue_test.mjs (uses the UI's installed TypeScript)
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import { setImmediate } from 'node:timers/promises'
import test from 'node:test'

const ts = createRequire(new URL('../ui/package.json', import.meta.url))('typescript')
const source = readFileSync(new URL('../ui/src/composables/useChatStream.ts', import.meta.url), 'utf8')
const { outputText } = ts.transpileModule(source, {
  compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 },
})

for (const busyB of [true, false]) {
  test('queued A stays in A when B is ' + (busyB ? 'busy' : 'idle'), async () => {
    const queue = [{ id: 'first', text: 'for A', attachments: [{ id: 'file' }] }]
    const sent = []
    const chat = {
      queueEditing: {},
      isProcessing: sid => sid === 'B' && busyB,
      queueOf: sid => sid === 'A' ? queue : [],
      ensureHistory: async () => {},
      beginStream: sid => assert.equal(sid, 'A'),
      removeQueued(sid, id) {
        assert.equal(sid, 'A')
        assert.equal(queue.shift().id, id)
      },
    }
    const deps = {
      i18n: { global: {} },
      useSessionStore: () => ({ currentSessionId: 'B', sessions: [] }),
      useChatStore: () => chat,
      useConfigStore: () => ({}),
      useWorkspaceStore: () => ({ clearTransientBadges() {} }),
      parseSkillSlash: () => null,
      openStream: req => sent.push(req),
    }
    const api = {}
    new Function('exports', 'require', outputText)(api, () => deps)
    api.tryConsumeQueue('A')
    api.tryConsumeQueue('A')
    await setImmediate()
    assert.equal(sent.length, 1)
    assert.equal(sent[0].sessionId, 'A')
    assert.equal(sent[0].message, 'for A')
    assert.deepEqual(sent[0].attachmentIds, ['file'])
    assert.equal(queue.length, 0)
  })
}
