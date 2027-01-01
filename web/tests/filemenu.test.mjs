import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'

const source = fs.readFileSync(new URL('../said.js', import.meta.url), 'utf8')
const { says } = new Function(source.replace(/^import .*$/gm, '').replace(/^export /gm, '') + '\nreturn { says }')()

function scene() {
  const events = [], pressed = [], listeners = {}, anchors = []
  globalThis.ICONS = {}
  globalThis.move = { pressed: el => pressed.push(el) }
  globalThis.addEventListener = () => {}
  globalThis.matchMedia = () => ({ matches: false, addEventListener() {} })
  globalThis.setTimeout = () => 0
  globalThis.fetch = () => Promise.resolve({ blob: () => Promise.resolve({ type: 'text/plain' }) })
  globalThis.ClipboardItem = class {}
  Object.defineProperty(globalThis, 'navigator', {
    value: { clipboard: { write: () => Promise.reject(new Error('no')) } }, configurable: true,
  })
  globalThis.document = {
    activeElement: null,
    addEventListener() {},
    querySelector: () => null,
    querySelectorAll: () => [],
    createElement(tag) {
      return {
        tag, setAttribute() {}, append() {}, remove() {}, click() { anchors.push(this) },
        href: '', download: '',
      }
    },
    body: { append() {} },
  }
  const root = {
    dataset: {},
    addEventListener(k, f) { (listeners[k] ??= []).push(f) },
    querySelector: () => null,
    querySelectorAll: () => [],
  }
  const app = { drawn: null, event(name, target, value) { events.push([name, value]); return true } }
  const drawn = app.drawn
  says(root, app)
  drawn?.()
  const chip = {
    dataset: { file: 'src/a.rs:7' },
    closest: s => s === '.md .ref[data-file]' ? chip : null,
    matches: () => false,
    getBoundingClientRect: () => ({ left: 10, bottom: 40 }),
  }
  return { root, app, chip, events, pressed, listeners, anchors }
}

test('right click and ContextMenu give the chip to the app menu', () => {
  const w = scene()
  const ev = { target: { closest: () => w.chip }, preventDefault() {}, stopImmediatePropagation() {} }
  w.listeners.contextmenu[0](ev)
  w.listeners.keydown[0]({ key: 'ContextMenu', target: w.chip, preventDefault() {}, stopImmediatePropagation() {} })
  assert.deepEqual(w.pressed, [w.chip, w.chip])
  assert.deepEqual(w.events, [['menu', 'src/a.rs:7'], ['menu', 'src/a.rs:7']])
})

test('a failed Copy file says so politely, and Download asks for the raw file', async () => {
  const w = scene()
  w.root.dataset.hand = '1 copyfile p/1/raw?at=src%2Fa.rs'
  w.app.drawn()
  for (let i = 0; i < 8; i++) await Promise.resolve()
  assert.deepEqual(w.events, [['word', 'That file cannot be copied here.']])
  w.root.dataset.hand = '2 keep p/1/raw?at=src%2Fa.rs&keep'
  w.app.drawn()
  assert.equal(w.anchors.length, 1)
  assert.equal(w.anchors[0].href, 'p/1/raw?at=src%2Fa.rs&keep')
})
