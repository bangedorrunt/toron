import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'

const source = fs.readFileSync(new URL('../app.js', import.meta.url), 'utf8')
globalThis.addEventListener = () => {}
const { listen } = new Function(source.split('// ---- together')[0].replace(/^import .*$/gm, '').replace(/^export /gm, '') + '\nreturn { listen }')()

test('typing a letter after a bare dollar offers skills, while $5 stays words', () => {
  const listeners = {}, events = []
  const root = {
    dataset: {}, classList: { contains: () => false },
    addEventListener(k, f) { (listeners[k] ??= []).push(f) },
    querySelector: () => null,
  }
  const app = { event(name, el, value, caret) { events.push([name, value, caret ?? 0]); return true } }
  listen(root, app)
  const input = listeners.input[0]
  const box = value => ({ tagName: 'TEXTAREA', value, selectionStart: value.length })
  input({ target: box('$') })
  assert.deepEqual(events, [['input', '$', 0]])
  events.length = 0
  input({ target: box('$d'), data: 'd' })
  assert.deepEqual(events, [['input', '$d', 0], ['dollar', 'd', 2]])
  events.length = 0
  input({ target: box('$5a'), data: 'a' })
  assert.deepEqual(events, [['input', '$5a', 0]])
  events.length = 0
  input({ target: box('Pay $5 and $d'), data: 'd' })
  assert.deepEqual(events, [['input', 'Pay $5 and $d', 0], ['dollar', 'd', 13]])
})
