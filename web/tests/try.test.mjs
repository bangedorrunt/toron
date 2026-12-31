import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'

const source = fs.readFileSync(new URL('../try.js', import.meta.url), 'utf8')
const { played } = new Function(source.replace(/^export /gm, '') + '\nreturn { played }')()

test('the played page can hand its fetch out of its object, and hold an answer back', async () => {
  globalThis.setInterval = () => 0
  const real = WebAssembly.instantiate
  WebAssembly.instantiate = async () => ({ instance: { exports: {
    play_open: () => 1, play_ask: () => 0, play_read: () => {}, play_clocks: () => {}, play_tick: () => 0,
    blood_alloc: () => 1, blood_free: () => {}, memory: { buffer: new ArrayBuffer(64) },
  } } })
  let page
  try { page = await played({}) } finally { WebAssembly.instantiate = real }
  const { fetch } = page
  const ok = await fetch('/limits')
  assert.equal(ok.status, 200)
  globalThis.hold = ['/limits']
  globalThis.held = []
  let done = false
  const pending = fetch('/limits').then(r => { done = true; return r.status })
  assert.equal(globalThis.held.length, 1)
  assert.equal(done, false)
  globalThis.held[0]()
  assert.equal(await pending, 200)
})
