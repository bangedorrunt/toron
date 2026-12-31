import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'

const src = fs.readFileSync(new URL('../touch.js', import.meta.url), 'utf8')

function scene() {
  let listeners = {}, globals = {}
  const calls = []
  const chat = {
    _top: 880, clientHeight: 320, scrollHeight: 1200,
    get scrollTop() { return this._top },
    set scrollTop(v) { this._top = Math.min(Math.max(0, v), Math.max(0, this.scrollHeight - this.clientHeight)) },
    scrollTo(o) { calls.push(o); if (o.behavior !== 'smooth') this.scrollTop = o.top },
    dataset: {},
    closest: () => null,
  }
  const button = { closest: sel => sel.includes('button') ? button : null }
  const root = {
    dataset: {}, style: {}, children: [],
    querySelector: sel => sel === '.chat' ? chat : null,
    querySelectorAll: () => [],
    addEventListener(type, fn) { (listeners[type] ??= []).push(fn) },
  }
  const prev = {}
  for (const k of ['addEventListener', 'document', 'matchMedia', 'innerWidth', 'innerHeight', 'setTimeout', 'clearTimeout', 'getComputedStyle', 'ResizeObserver', 'performance']) prev[k] = globalThis[k]
  globalThis.addEventListener = (type, fn) => { (globals[type] ??= []).push(fn) }
  globalThis.document = { documentElement: { dataset: {}, style: { setProperty() {} } }, body: { style: { setProperty() {} }, classList: { add() {}, remove() {} }, append() {} }, activeElement: null, addEventListener() {} }
  globalThis.matchMedia = () => ({ matches: false })
  globalThis.innerWidth = 1280; globalThis.innerHeight = 800
  globalThis.setTimeout = () => 0
  globalThis.clearTimeout = () => {}
  globalThis.getComputedStyle = () => ({ getPropertyValue: () => '' })
  globalThis.ResizeObserver = undefined
  globalThis.performance = { now: () => 10_000 }
  const app = {}
  eval(src.replace(/export /g, '') + '; moves')(root, app)
  const send = type => { for (const fn of listeners[type] ?? []) fn({ target: button, pointerType: 'mouse' }) }
  const fire = (type, target = chat) => { for (const fn of listeners[type] ?? []) fn({ target }) }
  const global = type => { for (const fn of globals[type] ?? []) fn({}) }
  const frame = (change = () => {}) => { const after = app.before(); change(); app.drawn(); after() }
  const end = () => chat.scrollHeight - chat.clientHeight
  const done = () => { for (const k in prev) globalThis[k] = prev[k] }
  return { chat, app, button, send, fire, global, frame, end, calls, done }
}

test('two lines within one slide are both followed, and a resting hand keeps the button still', () => {
  const s = scene()
  try {
    s.frame()
    globalThis.performance = { now: () => 20_000 }
    // The first line starts a smooth slide; the second arrives before it has arrived.
    s.frame(() => { s.chat.scrollHeight += 93 })
    s.frame(() => { s.chat.scrollHeight += 93 })
    assert.ok(s.calls.some(c => c.behavior === 'smooth' && c.top === 1293))
    assert.ok(s.calls.some(c => c.behavior === 'smooth' && c.top === 1386), 'the second line is followed too')
    // A resting hand on a button is followed in the same frame, even if the smooth slide lagged.
    s.send('pointermove')
    const rect = () => 500 + (s.end() - 880) - (s.chat.scrollTop - 880)
    assert.equal(s.chat.scrollTop, s.end())
    for (let i = 1; i <= 10; i++) {
      s.frame(() => { s.chat.scrollHeight += 93 })
      assert.equal(s.chat.scrollTop, s.end(), 'at the end, scrollTop keeps up in the same frame')
      assert.equal(rect(), 500, 'the button stays under the hand')
      assert.ok(!s.calls.length || s.calls.slice(-1)[0].top <= s.chat.scrollHeight, 'scrollTop was set directly under the hand')
    }
  } finally { s.done() }
})

test('a hand scrolling up during a slide stops following until it reaches the end again', () => {
  const s = scene()
  try {
    s.frame()
    globalThis.performance = { now: () => 20_000 }
    s.frame(() => { s.chat.scrollHeight += 93 })
    assert.ok(s.calls.some(c => c.behavior === 'smooth'))
    // Twenty pixels up during the slide: the slide is released and later lines do not pull.
    s.chat.dataset.top = String(s.end())
    s.chat.scrollTop = s.end() - 20
    s.fire('scroll')
    const calls = s.calls.length, held = s.chat.scrollTop
    s.frame(() => { s.chat.scrollHeight += 93 })
    assert.equal(s.calls.length, calls, 'later lines do not pull')
    assert.equal(s.chat.scrollTop, held)
    // Coming onto a button while not following moves nothing.
    s.send('pointermove')
    assert.equal(s.chat.scrollTop, held)
    // Reaching the end by hand arms following again.
    s.global('pointerup')
    s.chat.scrollTop = s.end()
    s.fire('scroll')
    s.frame(() => { s.chat.scrollHeight += 93 })
    assert.ok(s.calls.length > calls, 'the next line is followed again')
  } finally { s.done() }
})

test('a hand that scrolls away with wheel, touch or key lets go, and asking for the end follows again', () => {
  for (const kind of ['wheel', 'touchmove', 'key']) {
    const s = scene()
    try {
      s.frame()
      globalThis.performance = { now: () => 20_000 }
      s.frame(() => { s.chat.scrollHeight += 93 })
      s.chat.scrollTop = s.end() - 20
      if (kind === 'key') s.global('keydown')
      else s.fire(kind)
      const calls = s.calls.length
      s.frame(() => { s.chat.scrollHeight += 93 })
      assert.equal(s.calls.length, calls, '$kind lets go of the end')
      // The down arrow asks for the end.
      s.app.follow()
      s.frame(() => { s.chat.scrollHeight += 93 })
      assert.ok(s.calls.length > calls, 'asking for the end follows again')
    } finally { s.done() }
  }
})
