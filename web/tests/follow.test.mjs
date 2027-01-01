import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'

const src = fs.readFileSync(new URL('../touch.js', import.meta.url), 'utf8')

function scene() {
  let listeners = {}
  const pre = {
    _top: 880, clientHeight: 320, scrollHeight: 1200,
    get scrollTop() { return this._top },
    set scrollTop(v) { this._top = Math.min(Math.max(0, v), Math.max(0, this.scrollHeight - this.clientHeight)) },
    dataset: { top: '880', end: '880', follow: '' },
    classList: { toggle() {} },
    setAttribute() {},
    addEventListener() {},
    closest(sel) { return sel.includes('gave') ? this : null },
    matches(sel) { return sel.includes('gave') },
  }
  const root = {
    dataset: {}, style: {}, classList: { add() {}, remove() {}, contains: () => false },
    querySelector: () => null,
    querySelectorAll: sel => sel.includes('.gave') ? [pre] : [],
    addEventListener(type, fn, cap) { (listeners[type] ??= []).push({ fn, cap }) },
  }
  const app = {}
  const prev = {
    add: globalThis.addEventListener, doc: globalThis.document, mm: globalThis.matchMedia,
    iw: globalThis.innerWidth, ih: globalThis.innerHeight, st: globalThis.setTimeout,
  }
  globalThis.addEventListener = () => {}
  globalThis.document = { documentElement: { dataset: {} }, body: { style: { setProperty() {} }, classList: { add() {}, remove() {} } }, activeElement: null, addEventListener() {} }
  globalThis.matchMedia = () => ({ matches: false })
  globalThis.innerWidth = 1280; globalThis.innerHeight = 800
  globalThis.setTimeout = () => 0
  const evalTouch = eval(src.replace(/export /g, '') + '; moves')
  evalTouch(root, app)
  const drawn = () => app.drawn()
  const scroll = () => { for (const l of listeners.scroll ?? []) if (l.cap) l.fn({ target: pre }) }
  const done = () => {
    globalThis.addEventListener = prev.add; globalThis.document = prev.doc; globalThis.matchMedia = prev.mm
    globalThis.innerWidth = prev.iw; globalThis.innerHeight = prev.ih; globalThis.setTimeout = prev.st
  }
  return { pre, drawn, scroll, done }
}

test('output follows at the end, stays put while read up, and follows again there', () => {
  const s = scene()
  try {
  s.drawn()
  assert.equal(s.pre.scrollTop, 880)
  assert.equal(s.pre.dataset.follow, '')
  // A hand goes up: let go, and stay there while more output comes.
  s.pre.scrollTop = 0; s.scroll()
  assert.equal(s.pre.dataset.follow, 'no')
  s.pre.scrollHeight += 400
  s.drawn()
  assert.equal(s.pre.scrollTop, 0)
  // A few pixels down while reading from the top must not throw the reader to the end.
  s.pre.scrollTop = 12; s.scroll()
  s.drawn()
  assert.equal(s.pre.dataset.follow, 'no')
  assert.equal(s.pre.scrollTop, 12)
  // Reaching the end as it was at the last draw, while more comes, arms following again.
  s.pre.scrollTop = 1280; s.scroll()
  assert.equal(s.pre.dataset.follow, '')
  s.pre.scrollHeight += 400
  s.drawn()
  assert.equal(s.pre.scrollTop, 1680)
  } finally { s.done() }
})

test('a PageUp at the end is not taken back by output drawn before its scroll is heard', () => {
  const read = fs.readFileSync(new URL('../read.js', import.meta.url), 'utf8')
  let keydown = []
  const went = []
  const chat = { scrollTop: 2000, clientHeight: 800, scrollHeight: 2800, dataset: {}, getBoundingClientRect: () => ({ height: 800, top: 0 }), querySelectorAll: () => [], addEventListener() {}, scrollTo(o) { went.push(o.top) } }
  const cl = { add() {}, remove() {}, toggle() {}, contains: () => false }
  const root = { classList: cl, dataset: {}, style: {}, children: [], querySelector: sel => sel === '.chat' ? chat : null, querySelectorAll: () => [], addEventListener() {} }
  const prev = {}
  const set = { window: globalThis, addEventListener: (type, fn) => { if (type === 'keydown') keydown.push(fn) }, document: { body: { classList: cl, style: { setProperty() {} } }, documentElement: { dataset: {} }, activeElement: null, addEventListener() {}, querySelector: () => null, createElement: () => ({ style: {}, classList: cl, append() {}, appendChild: x => x, addEventListener() {}, setAttribute() {}, remove() {}, contains: () => false }) }, matchMedia: () => ({ matches: false }), innerWidth: 1280, requestAnimationFrame: () => 1, cancelAnimationFrame() {}, setTimeout: () => 0, setInterval: () => 0, clearTimeout() {}, ICONS: {} }
  for (const k in set) { prev[k] = globalThis[k]; globalThis[k] = set[k] }
  try {
    const app = { drawn: null }
    eval(src.replace(/export /g, '') + '; moves')(root, app)
    eval(read.replace(/^import .*$/gm, '').replace(/export /g, '') + '; reads')(root, app, { calm: () => false })
    app.before()() // The thread as it stands, following its end.
    went.length = 0
    for (const l of keydown) l({ key: 'PageUp', repeat: false, preventDefault() {} })
    const after = app.before()
    chat.scrollHeight = 3100
    after()
    assert.deepEqual(went, [])
  } finally { for (const k in set) globalThis[k] = prev[k] }
})
