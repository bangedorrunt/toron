import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'

// A drag of a part of a thread row ends every listener when cancelled: Escape or pointercancel
// followed by letting go must not drop the part.
const source = fs.readFileSync(new URL('../touch.js', import.meta.url), 'utf8')
const moves = new Function(source.replace(/^export /gm, '') + '\nreturn moves')()

function world() {
  const listeners = new Map()
  const add = (k, f, opts) => {
    if (opts?.signal?.aborted) return
    if (!listeners.has(k)) listeners.set(k, [])
    listeners.get(k).push({ f, opts })
    opts?.signal?.addEventListener('abort', () => {
      const all = listeners.get(k)
      const at = all.findIndex(x => x.f === f)
      if (at >= 0) all.splice(at, 1)
    })
  }
  const node = name => {
    const n = {
    name, dataset: {}, className: '', children: [], parentNode: null,
    classes: new Set(),
    classList: { add(c) { this.owner.classes.add(c) }, remove(c) { this.owner.classes.delete(c) } },
    matches(s) { return s.split(',').some(p => p.trim() === name) },
    closest(s) {
      const any = s.split(',').some(p => p.trim() === name)
      return any ? this : null
    },
    querySelector(s) { return s === '.row-lane-chips' ? box : null },
    querySelectorAll(s) { return s === '[data-row-chip]' ? [other] : [] },
    insertBefore(x) { this.children.push(x); x.parentNode = this },
    remove() { if (this.parentNode) this.parentNode.children = this.parentNode.children.filter(x => x !== this) },
    getBoundingClientRect: () => ({ left: 0, right: 100, top: 0, bottom: 30 }),
  }
    n.classList.owner = n
    return n
  }
  const chip = node('[data-row-chip]'), holder = node('.chip'), other = node('other-chip'), lane = node('[data-row-lane]')
  const chip_closest = chip.closest
  chip.closest = s => s === '.chip' ? holder : chip_closest.call(chip, s)
  const box = node('.row-lane-chips')
  lane.dataset.rowLane = 'middle'
  const root = {
    dataset: {}, classList: { contains: () => false, add() {}, remove() {} }, children: [],
    addEventListener: (k, f, opts) => { if (k === 'pointerdown') add(k, f, opts) },
    querySelector: () => null, querySelectorAll: () => [],
  }
  const events = []
  const app = { event(name, target, value) { events.push([name, value]); return true } }
  globalThis.innerWidth = 1440
  globalThis.requestAnimationFrame = () => 0
  globalThis.addEventListener = add
  const body = node('body')
  body.classList = { add() {}, remove() {} }
  globalThis.document = {
    activeElement: null, body, documentElement: { style: { setProperty() {} } },
    querySelector: () => null, querySelectorAll: () => [], addEventListener() {},
    createElement: () => node('mark'),
    elementFromPoint: (x, y) => y === 200 ? lane : null,
  }
  globalThis.getComputedStyle = () => ({})
  globalThis.removeEventListener = () => {}
  globalThis.performance = { now: () => 0 }
  moves(root, app)
  const send = (k, ev = {}) => { for (const { f } of [...(listeners.get(k) ?? [])]) f({ preventDefault() {}, stopPropagation() {}, ...ev }) }
  let added = 0
  const start = () => { added = (listeners.get('pointermove') ?? []).length; send('pointerdown', { button: 0, target: chip }) }
  const over = () => send('pointermove', { clientX: 100, clientY: 200 })
  const left = () => (listeners.get('pointermove') ?? []).length === added
  return { events, listeners, start, over, send, left, holder }
}

test('a drop puts the part in the lane under the pointer', () => {
  const w = world()
  w.start()
  w.over()
  w.send('pointerup')
  assert.deepEqual(w.events, [['rowdrop', 'middle:1']])
  assert.equal(w.left(), true)
})

test('Escape during a drag takes it back, and letting go afterwards does nothing', () => {
  const w = world()
  w.start()
  w.over()
  w.send('keydown', { key: 'Escape' })
  w.send('pointerup')
  assert.deepEqual(w.events, [])
  assert.equal(w.left(), true)
})

test('a cancelled touch leaves no listener for the next tap', () => {
  const w = world()
  w.start()
  w.over()
  w.send('pointercancel')
  w.send('pointerup')
  assert.deepEqual(w.events, [])
  assert.equal(w.left(), true)
})

test('letting go first, then Escape or cancel, drops once and leaves nothing on', () => {
  for (const after of ['keydown', 'pointercancel']) {
    const w = world()
    w.start()
    w.over()
    w.send('pointerup')
    w.send(after, { key: 'Escape' })
    assert.deepEqual(w.events, [['rowdrop', 'middle:1']])
    assert.equal(w.left(), true)
  }
})

test('dragging marks the chip wrapper, so it stops taking the pointer, and clears on drop or Escape', () => {
  for (const cancel of [false, true]) {
    const w = world()
    w.start()
    assert.equal(w.holder.classes.has('dragging'), true)
    w.over()
    w.send(cancel ? 'keydown' : 'pointerup', { key: 'Escape' })
    assert.equal(w.holder.classes.has('dragging'), false)
  }
})

test('every icon a row chip names is in icons.js', () => {
  const blood = fs.readFileSync(new URL('../../app/rows.blood', import.meta.url), 'utf8')
  const icons = fs.readFileSync(new URL('../icons.js', import.meta.url), 'utf8')
  const names = [...blood.matchAll(/\("([a-z]+)", "[^"]+", "([a-z-]+)"\)/g)].map(m => m[2])
  assert.ok(names.length >= 8)
  for (const name of names) assert.match(icons, new RegExp(`^\\s*['"]?${name}['"]?:\\s*'`, 'm'), name)
})

// A name spelled where the app asks for an icon: alone, or as the arms of an `if`.
test('every icon the app asks for is in icons.js', () => {
  const dir = new URL('../../app/', import.meta.url)
  const icons = fs.readFileSync(new URL('../icons.js', import.meta.url), 'utf8')
  const asked = new Set()
  for (const file of fs.readdirSync(dir).filter(f => f.endsWith('.blood') && !f.endsWith('_tests.blood'))) {
    for (const [, arg] of fs.readFileSync(new URL(file, dir), 'utf8').matchAll(/\b(?:icon|tool)\(("[^"]+"|if [^{]*(?:\{ "[^"]+" \}(?: else (?:if [^{]*)?)?)+)/g)) {
      for (const [, name] of arg.startsWith('"') ? arg.matchAll(/"([^"]+)"/g) : arg.matchAll(/\{ "([^"]+)" \}/g)) asked.add(name)
    }
  }
  for (const [, name] of fs.readFileSync(new URL('rows.blood', dir), 'utf8').matchAll(/fn row_icon\(.*; "([a-z-]+)" \}/g)) asked.add(name)
  assert.ok(asked.has('grip-vertical') && asked.size >= 40)
  assert.deepEqual([...asked].filter(name => !new RegExp(`^\\s*'?${name}'?:\\s*'<`, 'm').test(icons)), [])
})
