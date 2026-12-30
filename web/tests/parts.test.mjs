import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'

const source = fs.readFileSync(new URL('../like.js', import.meta.url), 'utf8')
const likes = new Function(source.replace(/^export /gm, '') + '\nreturn likes')()

function world() {
  const parts = ['.side .find button', '.page .chat, .page .scroll', '.page .comp textarea', '.beside .tab.on']
  const nodes = new Map()
  let popup = null
  const node = (name) => ({
    name, dataset: {}, offsetWidth: 100, isConnected: true,
    getClientRects: () => [{}],
    matches(s) { return s.split(',').some(p => p.trim() === name) },
    focus() { document.activeElement = this },
    closest() { return null },
    contains(other) { return other === this },
  })
  for (const s of parts) nodes.set(s, node(s))
  const root = {
    dataset: {}, classList: { contains: () => false },
    addEventListener() {},
    querySelector(s) {
      if (s === '.veil, .dlg, .menu, .float') return popup ? { name: popup } : null
      return nodes.get(s) ?? null
    },
  }
  const app = { drawn: null, event(name, target, value) { events.push([name, value]); if (value === 'Escape') popup = null; return true } }
  const events = []
  globalThis.document = { activeElement: null, body: { name: 'body', contains() { return false } }, documentElement: {} }
  likes(root, app, () => {})
  return { root, app, nodes, events, parts, popup: v => { popup = v } }
}

test('F6 steps through the parts of the page and round', () => {
  const w = world()
  assert.equal(w.app.drawn instanceof Function, true)
  w.root.dataset.hand = '1 part 1'
  w.app.drawn()
  assert.equal(document.activeElement, w.nodes.get(w.parts[0]))
  w.root.dataset.hand = '2 part 1'
  w.app.drawn()
  assert.equal(document.activeElement, w.nodes.get(w.parts[1]))
  w.root.dataset.hand = '3 part 1'
  w.app.drawn()
  assert.equal(document.activeElement, w.nodes.get(w.parts[2]))
  w.root.dataset.hand = '4 part 1'
  w.app.drawn()
  assert.equal(document.activeElement, w.nodes.get(w.parts[3]))
  w.root.dataset.hand = '5 part 1'
  w.app.drawn()
  assert.equal(document.activeElement, w.nodes.get(w.parts[0]))
  w.root.dataset.hand = '6 part -1'
  w.app.drawn()
  assert.equal(document.activeElement, w.nodes.get(w.parts[3]))
})

test('F6 shuts a popup first, and restores focus that fell to the body', () => {
  const w = world()
  const before = w.nodes.get(w.parts[2])
  before.focus()
  w.popup('.dlg')
  w.root.dataset.hand = '1 part 1'
  w.app.drawn()
  assert.deepEqual(w.events, [['key', 'Escape']])
  assert.equal(document.activeElement, w.nodes.get(w.parts[3]))
  // The redraw hid what had the focus: it comes back when it is still there.
  before.focus()
  document.activeElement = document.body
  w.popup(null)
  w.app.drawn()
  assert.equal(document.activeElement, before)
})

test('a focus whose element is gone is not brought back', () => {
  const w = world()
  const gone = w.nodes.get(w.parts[1])
  gone.focus()
  gone.isConnected = false
  document.activeElement = document.body
  w.app.drawn()
  assert.equal(document.activeElement, document.body)
})
