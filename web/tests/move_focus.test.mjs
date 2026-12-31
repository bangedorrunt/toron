import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'

// Load the functions from their source, as the browser and the other web tests read them.
const load = async (file, names) => {
  const source = fs.readFileSync(new URL('../' + file, import.meta.url), 'utf8')
  return new Function(`return (async () => {\n${source.replace(/^import .*$/gm, '').replace(/^export /gm, '')}\nreturn { ${names.join(', ')} }\n})()`)()
}
const { ask, tell_url } = await load('app.js', ['ask', 'tell_url'])
const { should_forget, still_pending } = await load('like.js', ['should_forget', 'still_pending'])

test('a press with words keeps its once, and a file named tell-me is not a press', () => {
  assert.equal(tell_url('p/1/tell?words=abc', '7'), 'p/1/tell?once=7&words=abc')
  assert.equal(tell_url('docs/tell-me.md', '7'), 'docs/tell-me.md')
})

test('the ok of a move comes before the news that turns the rows, so it does not forget the focus', () => {
  const pending = { label: 'Move up', to: 2 }
  // First the ok, then the redraw that turns the rows.
  assert.equal(should_forget(pending, true), false)
  assert.equal(still_pending(pending, pending), true)
  // A refusal forgets it; a timeout of this very pending move forgets it.
  assert.equal(should_forget(pending, false), true)
  assert.equal(still_pending(null, pending), false)
})

test('ask sends a press with and without once and gives the whole answer back', async () => {
  const prev = globalThis.fetch
  const calls = []
  globalThis.fetch = async (url, opts) => {
    calls.push([url, opts])
    return { ok: true, status: 200, text: async () => 'kept' }
  }
  try {
    const replies = []
    const app = { clock() {}, reply: (...a) => replies.push(a), up: true }
    await ask(app, { id: 1, path: 'p/1/tell?words=abc', body: '{}', once: '7' })
    await ask(app, { id: 2, path: 'docs/tell-me.md', body: null })
    assert.equal(calls[0][0], 'p/1/tell?once=7&words=abc')
    assert.equal(calls[1][0], 'docs/tell-me.md')
    assert.deepEqual(replies[0], [1, true, 200, 'kept'])
    assert.deepEqual(replies[1], [2, true, 200, 'kept'])
  } finally {
    globalThis.fetch = prev
  }
})
