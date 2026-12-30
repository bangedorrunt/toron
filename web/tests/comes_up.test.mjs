import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'

const source = fs.readFileSync(new URL('../read.js', import.meta.url), 'utf8')
const reads = new Function(source.replace(/^import .*$/gm, '').replace(/^export /gm, '') + '\nreturn reads')()

function page(width) {
  const events = []
  globalThis.innerWidth = width
  globalThis.setInterval = () => 0
  globalThis.addEventListener = () => {}
  globalThis.ICONS = {}
  globalThis.document = {
    addEventListener() {},
    createElement() { return { className: '', isConnected: false, setAttribute() {}, appendChild() { return this }, append() {}, addEventListener() {}, remove() {} } },
  }
  const root = { dataset: {}, addEventListener() {}, querySelector: () => null, querySelectorAll: () => [] }
  const app = { drawn: null, event(name, target, value) { events.push([name, value ?? null]); return true } }
  const drawn = app.drawn
  reads(root, app, { calm: () => true })
  drawn?.()
  root.dataset.hand = '1 side'
  app.drawn()
  return events
}

test('what changed comes up beside a thread on a desk, and not on a phone', () => {
  assert.deepEqual(page(1400), [['side', null]])
  assert.deepEqual(page(400), [])
})
