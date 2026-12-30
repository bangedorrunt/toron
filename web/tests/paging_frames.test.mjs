import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'

const src = fs.readFileSync(new URL('../web/read.js', import.meta.url), 'utf8')

function scene() {
  let now = 0, frames = [], timers = [], id = 1
  const chat = {
    scrollTop: 5000, clientHeight: 800, scrollHeight: 20000,
    getBoundingClientRect: () => ({ height: 800, top: 0 }),
    querySelectorAll: () => [], addEventListener() {},
  }
  const comp = { getBoundingClientRect: () => ({ height: 92 }) }
  const box = { value: '', scrollHeight: 46, clientHeight: 46, closest: () => comp }
  const root = {
    dataset: {}, style: {},
    querySelector: sel => sel === '.chat' ? chat : sel === '.comp' ? comp : sel === '.comp textarea' ? box : null,
    querySelectorAll: () => [], addEventListener() {},
  }
  const keys = { keydown: [], keyup: [] }
  const prev = {
    now: globalThis.performance.now, raf: globalThis.requestAnimationFrame, caf: globalThis.cancelAnimationFrame,
    st: globalThis.setTimeout, ct: globalThis.clearTimeout, si: globalThis.setInterval, add: globalThis.addEventListener, perf: globalThis.performance,
    doc: globalThis.document, win: globalThis.window, iw: globalThis.innerWidth, ih: globalThis.innerHeight, mm: globalThis.matchMedia,
    icons: globalThis.ICONS,
  }
  globalThis.ICONS = {}
  globalThis.document = {
    body: {}, documentElement: { dataset: {} }, activeElement: box, addEventListener() {},
    createElement: () => ({ style: {}, classList: { toggle() {} }, append() {}, appendChild(x) { return x }, addEventListener() {}, setAttribute() {}, remove() {}, contains() { return false } }),
  }
  globalThis.window = globalThis
  globalThis.innerWidth = 1280; globalThis.innerHeight = 800
  globalThis.matchMedia = () => ({ matches: false })
  globalThis.performance = { now: () => now }
  globalThis.requestAnimationFrame = fn => { const n = id++; frames.push({ n, fn }); return n }
  globalThis.cancelAnimationFrame = n => { frames = frames.filter(f => f.n !== n) }
  globalThis.setTimeout = (fn, ms) => { const n = id++; timers.push({ n, at: now + ms, fn }); return n }
  globalThis.clearTimeout = n => { timers = timers.filter(t => t.n !== n) }
  globalThis.setInterval = () => 0
  globalThis.addEventListener = (type, fn) => { if (keys[type]) keys[type].push(fn) }
  const reads = eval(src.replace(/^import .*$/gm, '').replace(/export /g, '') + '; reads')
  reads(root, { drawn: null }, { calm: () => false })
  const fire = (type, key) => {
    const ev = { key, repeat: false, isComposing: false, defaultPrevented: false, metaKey: false, ctrlKey: false, altKey: false, shiftKey: false, preventDefault() { this.defaultPrevented = true } }
    for (const l of keys[type]) l(ev)
    return ev.defaultPrevented
  }
  // Advance to `until`, running frames every 16 ms and timers when due.
  const advance = until => {
    while (now < until) {
      const next = Math.min(until, now + 16)
      for (const t of [...timers]) if (t.at <= next) { timers = timers.filter(x => x.n !== t.n); now = t.at; t.fn(); now = next }
      now = next
      const due = frames.splice(0)
      for (const f of due) f.fn(now)
    }
  }
  const done = () => {
    globalThis.performance = prev.now; globalThis.requestAnimationFrame = prev.raf; globalThis.cancelAnimationFrame = prev.caf
    globalThis.setTimeout = prev.st; globalThis.clearTimeout = prev.ct; globalThis.setInterval = prev.si; globalThis.addEventListener = prev.add
    globalThis.document = prev.doc; globalThis.window = prev.win; globalThis.innerWidth = prev.iw; globalThis.innerHeight = prev.ih
    globalThis.matchMedia = prev.mm; globalThis.ICONS = prev.icons
  }
  return { chat, fire, advance, done, timers: () => timers.length }
}

test('a held PageDown keeps going past one page and stops at keyup', () => {
  const s = scene()
  try {
    const page = 800 - 36 - 92
    assert.equal(s.fire('keydown', 'PageDown'), true)
    s.advance(150)
    assert.ok(Math.abs(s.chat.scrollTop - (5000 + page)) < 2, `after tap: ${s.chat.scrollTop}`)
    assert.equal(s.timers(), 1, 'the hold timer is armed after the tap')
    s.advance(300)
    s.advance(700)
    const held = s.chat.scrollTop
    assert.ok(held > 5000 + 3 * page, `held should go past one page: ${held}`)
    s.fire('keyup', 'PageDown')
    s.advance(1100)
    assert.equal(s.chat.scrollTop, held, 'nothing moves after keyup')
  } finally { s.done() }
})

test('a PageUp tap while PageDown is held goes up one page and stays there', () => {
  const s = scene()
  try {
    const page = 800 - 36 - 92
    s.fire('keydown', 'PageDown')
    s.advance(500)
    const at = s.chat.scrollTop
    assert.ok(at > 5000 + page)
    s.fire('keydown', 'PageUp')
    s.advance(80)
    s.fire('keyup', 'PageUp')
    s.fire('keyup', 'PageDown')
    s.advance(900)
    assert.ok(Math.abs(at - s.chat.scrollTop - page) < 2, `switch: ${at} -> ${s.chat.scrollTop}, page ${page}`)
  } finally { s.done() }
})
