import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'

const source = fs.readFileSync(new URL('../app.js', import.meta.url), 'utf8').split('// ---- together')[0]
const names = ['ICONS', 'move', 'moves', 'reads', 'edge', 'edits', 'writes', 'laid', 'says', 'likes', 'had', 'keeps']
const { screen_id, ask } = new Function(...names,
  source.replace(/^import .*$/gm, '').replace(/^export /gm, '') + '\nreturn { screen_id, ask }',
)(...names.map(() => ({})))

const window_store = () => {
  const data = {}
  return use => use({ getItem: k => data[k] ?? null, setItem: (k, v) => { data[k] = String(v) } })
}

test('two windows of the same browser are two screens, and each keeps its own id', () => {
  const one = window_store(), two = window_store()
  const a = screen_id(one), b = screen_id(two)
  assert.notEqual(a, b)
  assert.equal(screen_id(one), a)
  assert.equal(screen_id(two), b)
})

test('a short draft goes with keepalive, and a long one reaches the hub to be refused with its word', async () => {
  const calls = []
  globalThis.fetch = async (url, options) => {
    calls.push(options)
    const long = options.body.length >= 60_000
    return { ok: !long, status: long ? 413 : 200, text: async () => long ? 'That draft is too long to keep here: 60,000 bytes is the most. What you wrote is still on your screen.' : 'kept' }
  }
  const replies = []
  const app = { clock() {}, reply(...a) { replies.push(a) } }
  await ask(app, { id: 1, path: 'draft', body: 'ship it' })
  assert.equal(calls[0].keepalive, true)
  assert.equal(replies[0][1], true)
  await ask(app, { id: 2, path: 'draft', body: 'x'.repeat(1_000_000) })
  assert.equal(calls[1].keepalive, false)
  assert.equal(replies[1][1], false)
  assert.equal(replies[1][2], 413)
  assert.equal(replies[1][3], 'That draft is too long to keep here: 60,000 bytes is the most. What you wrote is still on your screen.')
})
