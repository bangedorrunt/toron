import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'

const src = fs.readFileSync(new URL('../touch.js', import.meta.url), 'utf8')

function scene() {
  let listeners = {}, globals = {}, above = 0
  const calls = []
  const chat = {
    _top: 880, clientHeight: 320, scrollHeight: 1200,
    get scrollTop() { return this._top },
    set scrollTop(v) { this._top = Math.min(Math.max(0, v), Math.max(0, this.scrollHeight - this.clientHeight)) },
    scrollTo(o) { calls.push(o); if (o.behavior !== 'smooth') this.scrollTop = o.top },
    dataset: {},
    closest: () => null,
  }
  const button = {
    isConnected: true,
    closest: sel => sel.includes('button') ? button : null,
    getBoundingClientRect: () => ({ top: 500 + above - (chat.scrollTop - 880) }),
  }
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
  const grow = n => { chat.scrollHeight += n; above += n }
  const grow_below = n => { chat.scrollHeight += n }
  const done = () => { for (const k in prev) globalThis[k] = prev[k] }
  return { chat, app, button, send, fire, global, frame, end, grow, grow_below, calls, done }
}

test('what lies under a resting hand does not move, while lines above it are drawn', () => {
  const s = scene()
  try {
    s.frame()
    s.send('pointermove')
    assert.equal(s.button.getBoundingClientRect().top, 500)
    // Ten lines above the button: each adds its height to scrollTop, so the button stays still.
    for (let i = 1; i <= 10; i++) {
      s.frame(() => { s.grow(93) })
      assert.equal(s.button.getBoundingClientRect().top, 500, 'the button stays under the hand')
      assert.equal(s.chat.scrollTop, s.end(), 'scrollTop moved by just the height of the line above it')
      assert.ok(!s.calls.some(c => c.behavior === 'smooth'), 'no smooth follow under the hand')
    }
    // A growth below the button moves no line above it, so nothing is scrolled.
    const before = s.chat.scrollTop
    const top = s.app.aim_before()
    s.grow_below(93)
    s.app.aim_after(top)
    assert.equal(s.chat.scrollTop, before, 'a line below the button gives nothing')
    // When the hand leaves, whoever follows is taken to the end smoothly.
    s.global('pointerup')
    assert.ok(s.calls.some(c => c.behavior === 'smooth' && c.top === s.chat.scrollHeight), 'following resumes smoothly')
  } finally { s.done() }
})

test('a resting hand stops a slide where it is, without jumping to the end', () => {
  const s = scene()
  try {
    s.frame()
    globalThis.performance = { now: () => 20_000 }
    s.frame(() => { s.chat.scrollHeight += 93 })
    assert.ok(s.calls.some(c => c.behavior === 'smooth'))
    assert.equal(s.chat.scrollTop, 880, 'the smooth slide has not arrived yet')
    const calls = s.calls.length
    s.send('pointermove')
    assert.equal(s.chat.scrollTop, 880, 'the slide stopped where it was, not at the end')
    assert.ok(s.calls.slice(calls).some(c => c.behavior === 'instant'), 'the smooth slide was cancelled at once')
    s.frame(() => { s.grow(93) })
    assert.equal(s.button.getBoundingClientRect().top, 500, 'the button still stays still')
  } finally { s.done() }
})

test('a hand scrolling up during a slide stops following until it reaches the end again', () => {
  const s = scene()
  try {
    s.frame()
    globalThis.performance = { now: () => 20_000 }
    s.frame(() => { s.chat.scrollHeight += 93 })
    s.chat.dataset.top = String(s.end())
    s.chat.scrollTop = s.end() - 20
    s.fire('scroll')
    const calls = s.calls.length, held = s.chat.scrollTop
    s.frame(() => { s.chat.scrollHeight += 93 })
    assert.equal(s.calls.length, calls, 'later lines do not pull')
    assert.equal(s.chat.scrollTop, held)
    s.chat.scrollTop = s.end()
    s.fire('scroll')
    s.frame(() => { s.chat.scrollHeight += 93 })
    assert.ok(s.calls.length > calls, 'the next line is followed again')
  } finally { s.done() }
})

test('typing or wheeling outside the thread during a slide does not stop following', () => {
  for (const kind of ['key', 'wheel']) {
    const s = scene()
    try {
      s.frame()
      globalThis.performance = { now: () => 20_000 }
      s.frame(() => { s.chat.scrollHeight += 93 })
      assert.ok(s.calls.some(c => c.behavior === 'smooth'))
      if (kind === 'key') s.global('keydown')
      else s.fire('wheel', { closest: () => null })
      const calls = s.calls.length
      s.frame(() => { s.chat.scrollHeight += 93 })
      assert.ok(s.calls.length > calls, 'the next line is still followed after $kind')
    } finally { s.done() }
  }
})
