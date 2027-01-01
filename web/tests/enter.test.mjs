import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'

const source = fs.readFileSync(new URL('../app.js', import.meta.url), 'utf8')
const part = source.slice(source.indexOf('export function listen('), source.indexOf('// ---- the daemons'))
const { listen } = new Function(part.replace(/^export /gm, '') + '\nreturn { listen }')()

function scene() {
  const keys = [], clicked = [], veils = []
  globalThis.TextEncoder = TextEncoder
  globalThis.location = { hostname: 'localhost', href: 'http://localhost/' }
  globalThis.localStorage = { getItem: () => null, setItem() {}, removeItem() {} }
  globalThis.addEventListener = (k, f, how) => { if (k === 'keydown' && how === true) keys.push(f) }
  globalThis.document = {
    activeElement: null, hidden: false, addEventListener() {},
    querySelector: () => null,
    querySelectorAll: sel => sel === '.big.drawing' ? veils.slice() : [],
  }
  globalThis.move = { pressed() {} }
  const root = { addEventListener() {}, querySelector: () => null }
  listen(root, { event: () => true })
  const done = { click() { clicked.push(this) } }
  const veil = {
    contains: n => n === veil || veil.kids?.includes(n),
    kids: [],
    querySelector: sel => sel === '.painting [data-paint=done]' ? done : null,
  }
  veils.push(veil)
  return { keys, clicked, veil, done }
}

test('Enter while painting presses Done on the topmost large picture, whatever holds focus', () => {
  const w = scene()
  w.keys[0]({ key: 'Enter', target: w.veil, preventDefault() {}, stopPropagation() {} })
  assert.deepEqual(w.clicked, [w.done])
  // Only a key in that picture, and not one in a word field, closes it.
  w.keys[0]({ key: 'Enter', target: { closest: () => null }, preventDefault() {}, stopPropagation() {} })
  w.keys[0]({ key: 'Enter', target: { closest: () => w.veil }, preventDefault() {}, stopPropagation() {} })
  assert.equal(w.clicked.length, 1)
})
