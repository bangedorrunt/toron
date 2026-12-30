import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'

const source = fs.readFileSync(new URL('../read.js', import.meta.url), 'utf8')
const reads = new Function(source.replace(/^import .*$/gm, '').replace(/^export /gm, '') + '\nreturn reads')()

function page(width, typing = false) {
  const events = []
  globalThis.ICONS = {}
  globalThis.innerWidth = width
  globalThis.setInterval = () => 0
  globalThis.addEventListener = () => {}
  globalThis.document = {
    activeElement: typing ? { tagName: 'TEXTAREA' } : { tagName: 'BODY' },
    addEventListener() {},
    createElement() {
      return { className: '', isConnected: false, setAttribute() {}, appendChild() { return this }, append() {}, addEventListener() {}, remove() {} }
    },
  }
  const root = {
    dataset: {},
    addEventListener() {},
    querySelector: () => null,
    querySelectorAll: () => [],
  }
  const app = { drawn: null, event(name, target, value) { events.push([name, value ?? null]); return true } }
  const drawn = app.drawn
  reads(root, app, { calm: () => true })
  drawn?.()
  return { root, app, events }
}

test('the changes come up on a desk, but not while you type or on a phone', () => {
  const desk = page(1400)
  desk.root.dataset.hand = '1 side'
  desk.app.drawn()
  assert.deepEqual(desk.events, [['side', null]])

  const typed = page(1400, true)
  typed.root.dataset.hand = '1 side'
  typed.app.drawn()
  assert.deepEqual(typed.events, [])

  const phone = page(400)
  phone.root.dataset.hand = '1 side'
  phone.app.drawn()
  assert.deepEqual(phone.events, [])
})
