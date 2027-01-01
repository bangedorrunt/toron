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
  const listeners = {}
  const root = {
    dataset: {}, classList: { contains: () => false },
    addEventListener(k, f) { (listeners[k] ??= []).push(f) },
    querySelector(s) {
      if (s === '.veil, .dlg, .menu, .float') return popup ? { name: popup } : null
      return nodes.get(s) ?? null
    },
  }
  const app = { drawn: null, event(name, target, value) { events.push([name, value]); if (value === 'Escape') popup = null; return true } }
  const events = []
  let drop = null
  app.drawn = () => { drop?.() }
  globalThis.document = { activeElement: null, body: { name: 'body', contains() { return false } }, documentElement: {} }
  globalThis.addEventListener = (k, f) => { (listeners[k] ??= []).push(f) }
  likes(root, app, () => {})
  return { root, app, nodes, events, parts, listeners, node, drop: f => { drop = f }, popup: v => { popup = v } }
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

test('F6 shuts a popup first', () => {
  const w = world()
  w.popup('.dlg')
  w.root.dataset.hand = '1 part 1'
  w.app.drawn()
  assert.deepEqual(w.events, [['key', 'Escape']])
  assert.equal(document.activeElement, w.nodes.get(w.parts[0]))
})

test('a click on an empty place after F6 does not pull the focus back at the next redraw', () => {
  const w = world()
  w.nodes.get(w.parts[2]).focus()
  w.root.dataset.hand = '1 part 1'
  w.app.drawn()
  const on = document.activeElement
  for (const f of w.listeners.pointerdown ?? []) f()
  document.activeElement = document.body
  w.app.drawn()
  assert.equal(document.activeElement, document.body)
  assert.notEqual(document.activeElement, on)
})

test('focus that a redraw itself drops returns to the part it belongs to', () => {
  const w = world()
  w.root.dataset.hand = '1 part 1'
  w.app.drawn()
  w.root.dataset.hand = '2 part 1'
  w.app.drawn()
  const on = document.activeElement
  const again = w.node(w.parts[1])
  w.drop(() => { on.isConnected = false; w.nodes.set(w.parts[1], again); document.activeElement = document.body })
  w.app.drawn()
  assert.equal(document.activeElement, again)
  assert.equal(on.isConnected, false)
})

test('from the field of the search in all files, arrows go into what was found and Enter opens the first', () => {
  const w = world()
  const did = []
  const line = n => ({ offsetParent: {}, focus: () => did.push(`focus ${n}`), click: () => did.push(`click ${n}`) })
  let lines = [line(1), line(2)], looking = false
  w.root.querySelectorAll = s => s === '.found .hit-line' ? lines : []
  w.root.querySelector = s => s === 'h4 .spin' && looking ? {} : null
  const press = key => w.listeners.keydown.forEach(f => f({ key, target: w.node('.hunt input'), preventDefault() {}, stopPropagation() {} }))
  press('ArrowDown'); press('ArrowUp'); press('Enter')
  assert.deepEqual(did, ['focus 1', 'focus 2', 'click 1'])
  looking = true
  press('Enter')
  lines = []
  press('ArrowDown')
  assert.equal(did.length, 3)
})
