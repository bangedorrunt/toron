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
  const fire = type => { for (const fn of listeners[type] ?? []) fn({ target: chat }) }
  const global = type => { for (const fn of globals[type] ?? []) fn({}) }
  const frame = (change = () => {}) => { const after = app.before(); change(); app.drawn(); after() }
  const done = () => { for (const k in prev) globalThis[k] = prev[k] }
  return { chat, button, send, fire, global, frame, calls, done }
}

test('a hand on a button at the end follows new words in the same frame, away from the end it does not', () => {
  const s = scene()
  try {
    s.frame()
    s.send('pointermove')
    const end = () => s.chat.scrollHeight - s.chat.clientHeight
    const rect = () => 500 + (end() - 880) - (s.chat.scrollTop - 880)
    assert.equal(rect(), 500)
    // Ten new lines, each drawn in its own frame with the pointer resting on the button.
    for (let i = 1; i <= 10; i++) {
      s.frame(() => { s.chat.scrollHeight += 93 })
      assert.equal(s.chat.scrollTop, end(), 'at the end, scrollTop keeps up in the same frame')
      assert.equal(rect(), 500, 'the button stays under the hand')
      assert.ok(!s.calls.some(c => c.behavior === 'smooth'), 'no smooth slide under the hand')
    }
    // Reading up: the thread is not at its end, so nothing is scrolled while aiming.
    s.chat.scrollTop = 100
    s.global('pointerup')
    s.send('pointermove')
    const calls = s.calls.length
    s.frame(() => { s.chat.scrollHeight += 93 })
    assert.equal(s.chat.scrollTop, 100)
    assert.equal(s.calls.length, calls, 'no scroll away from the end')
  } finally { s.done() }
})

test('a smooth follow already under way ends at its goal when the pointer comes onto a button', () => {
  const s = scene()
  try {
    s.frame()
    globalThis.performance = { now: () => 20_000 }
    // A new line starts a smooth follow while no hand is on a button.
    s.frame(() => { s.chat.scrollHeight += 93 })
    assert.ok(s.calls.some(c => c.behavior === 'smooth' && c.top === 1293))
    assert.equal(s.chat.scrollTop, 880, 'the smooth slide has not arrived yet')
    // The hand comes onto the button: the slide ends at once, in this event.
    s.send('pointermove')
    assert.equal(s.chat.scrollTop, 973)
    // Letting go allows smooth following again.
    s.global('pointerup')
    s.frame(() => { s.chat.scrollHeight += 93 })
    assert.ok(s.calls.some(c => c.behavior === 'smooth' && c.top === 1386))
  } finally { s.done() }
})

test('after a slide has arrived and a hand scrolls up, coming onto a button moves nothing', () => {
  const s = scene()
  try {
    s.frame()
    globalThis.performance = { now: () => 20_000 }
    s.frame(() => { s.chat.scrollHeight += 93 })
    assert.ok(s.calls.some(c => c.behavior === 'smooth'))
    // The slide arrives: scrollend, and the end is reached.
    s.chat.scrollTop = s.chat.scrollHeight - s.chat.clientHeight
    s.fire('scrollend')
    s.chat.scrollTop = 100
    s.send('pointermove')
    assert.equal(s.chat.scrollTop, 100, 'a hand that scrolled up is not jumped to the end')
    const calls = s.calls.length
    s.fire('wheel')
    s.chat.scrollTop = 200
    s.send('pointerup')
    s.send('pointermove')
    s.frame(() => { s.chat.scrollHeight += 93 })
    assert.equal(s.chat.scrollTop, 200, 'wheel and arrived slide do not leave a snap behind')
    assert.equal(s.calls.length, calls)
  } finally { s.done() }
})

test('sixty pixels off the end, coming onto a button moves nothing', () => {
  const s = scene()
  try {
    s.frame()
    s.chat.scrollTop = s.chat.scrollHeight - s.chat.clientHeight - 60
    const calls = s.calls.length
    s.send('pointermove')
    assert.equal(s.chat.scrollTop, 820, 'a hand 60 px off the end stays where it was')
    assert.equal(s.calls.length, calls, 'no scroll was asked for')
  } finally { s.done() }
})
