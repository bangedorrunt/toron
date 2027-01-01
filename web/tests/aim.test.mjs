import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'

const src = fs.readFileSync(new URL('../touch.js', import.meta.url), 'utf8')

function scene() {
  let listeners = {}, globals = {}, above = 0, timers = new Map(), tid = 1, clock = 0, slide = null
  const calls = []
  const chat = {
    _top: 880, clientHeight: 320, scrollHeight: 1200,
    get scrollTop() { return this._top },
    set scrollTop(v) { slide = null; this._top = Math.min(Math.max(0, v), Math.max(0, this.scrollHeight - this.clientHeight)) },
    scrollTo(o) { calls.push(o); if (o.behavior === 'smooth') slide = { from: this._top, to: o.top }; else this.scrollTop = o.top },
    dataset: {},
    closest: sel => sel.includes('.chat') || sel.includes('.gave') ? chat : null,
  }
  const in_chat = {
    isConnected: true, classList: { add() {}, remove() {} },
    closest: sel => sel.includes('button') ? in_chat : sel.includes('.chat') ? chat : null,
    getBoundingClientRect: () => ({ top: 500 + above - (chat.scrollTop - 880) }),
  }
  const send = {
    isConnected: true, classList: { add() {}, remove() {} },
    closest: sel => sel.includes('button') ? send : null,
    getBoundingClientRect: () => ({ top: 20 }),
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
  globalThis.setTimeout = (fn, ms) => { const id = tid++; timers.set(id, { at: clock + ms, fn }); return id }
  globalThis.clearTimeout = id => timers.delete(id)
  globalThis.getComputedStyle = () => ({ getPropertyValue: () => '' })
  globalThis.ResizeObserver = undefined
  globalThis.performance = { now: () => 10_000 }
  const app = {}
  eval(src.replace(/export /g, '') + '; moves')(root, app)
  const move = (target, pointerType = 'mouse') => { for (const fn of listeners.pointermove ?? []) fn({ target, pointerType }) }
  const down = (target, pointerType = 'touch') => { for (const fn of listeners.pointerdown ?? []) fn({ target, pointerType }) }
  const send_ = (type, target = chat) => { for (const fn of listeners[type] ?? []) fn({ target }) }
  const global = type => { for (const fn of globals[type] ?? []) fn({}) }
  const frame = (change = () => {}) => {
    const after = app.before(); change(); app.drawn(); after()
    // A browser sends a scroll event for each frame of a smooth slide, with the places in between.
    if (slide) {
      const next = Math.min(chat._top + 20, slide.to, Math.max(0, chat.scrollHeight - chat.clientHeight))
      chat._top = next
      for (const fn of listeners.scroll ?? []) fn({ target: chat })
      if (chat._top >= slide.to - 1 || chat._top >= chat.scrollHeight - chat.clientHeight - 1) slide = null
    }
  }
  const end = () => chat.scrollHeight - chat.clientHeight
  const grow = n => { chat.scrollHeight += n; above += n }
  const grow_below = n => { chat.scrollHeight += n }
  const advance = ms => { clock += ms; for (const [id, t] of [...timers]) if (t.at <= clock) { timers.delete(id); t.fn() } }
  const done = () => { for (const k in prev) globalThis[k] = prev[k] }
  return { chat, app, in_chat, send, move, down, fire: send_, global, frame, end, grow, grow_below, set_above: n => { above = n }, advance, calls, done }
}

test('a mouse on Send outside the thread does not stop following', () => {
  const s = scene()
  try {
    s.frame()
    globalThis.performance = { now: () => 20_000 }
    s.move(s.send)
    assert.equal(s.app.aim_before?.(), null, 'Send is not held')
    s.frame(() => { s.grow(500) })
    assert.ok(s.calls.some(c => c.behavior === 'smooth'), 'the line is followed')
    s.frame(() => { s.grow(500) })
    assert.ok(s.calls.some(c => c.behavior === 'smooth' && c.top === s.chat.scrollHeight), 'the next line is followed too')
  } finally { s.done() }
})

test('a resting hand on a button at the end keeps it still over ten lines and several seconds', () => {
  const s = scene()
  try {
    s.frame()
    s.move(s.in_chat)
    assert.equal(s.in_chat.getBoundingClientRect().top, 500)
    for (let i = 1; i <= 10; i++) {
      s.advance(500)
      s.frame(() => { s.grow(93) })
      assert.equal(s.in_chat.getBoundingClientRect().top, 500, 'the button stays under the hand')
      assert.equal(s.chat.scrollTop, s.end(), 'scrollTop moved by just the line above it')
      assert.ok(!s.calls.some(c => c.behavior === 'smooth'), 'no smooth follow under the hand')
    }
    const before = s.chat.scrollTop, top = s.app.aim_before()
    s.grow_below(93); s.app.aim_after(top)
    assert.equal(s.chat.scrollTop, before, 'a line below gives nothing')
    s.global('pointerup')
    assert.ok(s.calls.some(c => c.behavior === 'smooth' && c.top === s.chat.scrollHeight), 'following resumes smoothly')
  } finally { s.done() }
})

test('a forgotten mouse on a step button in the middle is held one second, then followed', () => {
  const s = scene()
  try {
    s.frame()
    globalThis.performance = { now: () => 20_000 }
    s.set_above(-680) // the button stands in the middle of the thread, which is at its end
    s.move(s.in_chat)
    const held_top = s.in_chat.getBoundingClientRect().top
    assert.equal(s.app.aim_before?.(), held_top, 'the button in the middle is held')
    // A line below the button leaves the end behind while following: the hold stays for one second.
    s.frame(() => { s.grow_below(93) })
    assert.equal(s.in_chat.getBoundingClientRect().top, held_top, 'the held button does not move in the first second')
    s.advance(1000)
    assert.ok(s.calls.some(c => c.behavior === 'smooth' && c.top === s.chat.scrollHeight), 'the thread goes to the end at the second, without waiting for a line')
    assert.equal(s.app.aim_before?.(), null, 'the hold is let go')
    s.frame(() => { s.grow(93) })
    assert.ok(s.calls.some(c => c.behavior === 'smooth' && c.top === s.chat.scrollHeight), 'later lines are followed')
  } finally { s.done() }
})

test('a finger holds only while it is down', () => {
  const s = scene()
  try {
    s.frame()
    s.down(s.in_chat, 'touch')
    assert.equal(s.app.aim_before?.(), 500)
    s.frame(() => { s.grow(93) })
    assert.equal(s.in_chat.getBoundingClientRect().top, 500, 'held while down')
    s.advance(2000)
    assert.equal(s.in_chat.getBoundingClientRect().top, 500, 'a finger is not let go by a timer')
    s.global('pointerup')
    assert.ok(s.calls.some(c => c.behavior === 'smooth' && c.top === s.chat.scrollHeight), 'finger up follows to the end')
    assert.equal(s.app.aim_before?.(), null)
  } finally { s.done() }
})

test('a hand scrolling up during a slide stops following until it reaches the end again', () => {
  const s = scene()
  try {
    s.frame()
    globalThis.performance = { now: () => 20_000 }
    s.frame(() => { s.grow(93) })
    s.chat.dataset.top = String(s.chat.scrollTop)
    s.chat.scrollTop -= 20
    s.fire('scroll')
    const calls = s.calls.length, held = s.chat.scrollTop
    s.frame(() => { s.grow(93) })
    assert.equal(s.calls.length, calls, 'later lines do not pull')
    assert.equal(s.chat.scrollTop, held)
    s.chat.scrollTop = s.end()
    s.fire('scroll')
    s.frame(() => { s.grow(93) })
    assert.ok(s.calls.length > calls, 'the next line is followed again')
  } finally { s.done() }
})

test('typing or wheeling outside the thread during a slide does not stop following', () => {
  for (const kind of ['key', 'wheel']) {
    const s = scene()
    try {
      s.frame()
      globalThis.performance = { now: () => 20_000 }
      s.frame(() => { s.grow(93) })
      assert.ok(s.calls.some(c => c.behavior === 'smooth'))
      if (kind === 'key') s.global('keydown')
      else s.fire('wheel', { closest: () => null })
      const calls = s.calls.length
      s.frame(() => { s.grow(93) })
      assert.ok(s.calls.length > calls, 'the next line is still followed after $kind')
    } finally { s.done() }
  }
})

test('sliding off a held middle button before the second still follows to the end', () => {
  const s = scene()
  try {
    s.frame()
    s.set_above(-680)
    const held_top = s.in_chat.getBoundingClientRect().top
    s.move(s.in_chat)
    assert.equal(s.app.aim_before?.(), held_top)
    s.frame(() => { s.grow_below(93) })
    assert.equal(s.chat.scrollTop, 880, 'still behind the end while holding')
    s.move({ closest: () => null })
    assert.equal(s.app.aim_before?.(), null, 'the hold is let go')
    assert.ok(s.calls.some(c => c.behavior === 'smooth' && c.top === s.chat.scrollHeight), 'the thread goes to the end smoothly')
    s.global('pointerup')
  } finally { s.done() }
})

test('the very first scroll up after opening or a draw is seen, without any dataset on .chat', () => {
  for (const after_draw of [false, true]) {
    const s = scene()
    try {
      s.chat.scrollHeight = 5000
      s.chat.scrollTop = 4680
      s.app.paged()
      s.frame()
      if (after_draw) s.frame()
      assert.equal(s.chat.dataset.top, undefined, '.chat keeps no dataset.top')
      // First scroll event: a hand goes from the end up to 4680 -> 4000.
      s.chat.scrollTop = 4000
      s.fire('scroll')
      const calls = s.calls.length, held = s.chat.scrollTop
      s.frame(() => { s.grow(93) })
      assert.equal(JSON.stringify(s.calls.slice(calls)), '[]', 'the next line does not pull after draw=' + after_draw + ' top=' + s.chat.scrollTop + ' calls=' + JSON.stringify(s.calls))
      assert.equal(s.chat.scrollTop, held)
      // Reaching the end by hand follows again.
      s.chat.scrollTop = s.end()
      s.fire('scroll')
      s.frame(() => { s.grow(93) })
      assert.ok(s.calls.length > calls, 'follows again at the end')
    } finally { s.done() }
  }
})

test('a running output box keeps its last place across a draw without dataset.top', () => {
  const src2 = src
  let listeners = {}, timers = new Map(), tid = 1, clock = 0
  const gave = {
    _top: 400, clientHeight: 200, scrollHeight: 600,
    get scrollTop() { return this._top },
    set scrollTop(v) { this._top = Math.min(Math.max(0, v), Math.max(0, this.scrollHeight - this.clientHeight)) },
    dataset: {},
    closest: sel => sel.includes('.gave') ? gave : null,
  }
  const root = {
    dataset: {}, style: {}, children: [],
    querySelector: () => null,
    querySelectorAll: sel => sel.includes('.gave-edge') ? [] : sel.includes('.gave') ? [gave] : [],
    addEventListener(type, fn) { (listeners[type] ??= []).push(fn) },
  }
  const prev = {}
  for (const k of ['addEventListener', 'document', 'matchMedia', 'innerWidth', 'innerHeight', 'setTimeout', 'clearTimeout', 'getComputedStyle', 'ResizeObserver', 'performance']) prev[k] = globalThis[k]
  globalThis.addEventListener = () => {}
  globalThis.document = { documentElement: { dataset: {}, style: { setProperty() {} } }, body: { style: { setProperty() {} }, classList: { add() {}, remove() {} }, append() {} }, activeElement: null, addEventListener() {} }
  globalThis.matchMedia = () => ({ matches: false })
  globalThis.innerWidth = 1280; globalThis.innerHeight = 800
  globalThis.setTimeout = (fn, ms) => { const id = tid++; timers.set(id, { at: clock + ms, fn }); return id }
  globalThis.clearTimeout = id => timers.delete(id)
  globalThis.getComputedStyle = () => ({ getPropertyValue: () => '' })
  globalThis.ResizeObserver = undefined
  globalThis.performance = { now: () => 10_000 }
  const app = {}
  eval(src2.replace(/export /g, '') + '; moves')(root, app)
  try {
    app.before()(); app.drawn()
    gave.dataset.top = undefined // a draw renews its attributes
    gave.scrollTop = 100
    for (const fn of listeners.scroll ?? []) fn({ target: gave })
    assert.equal(gave.dataset.follow, 'no', 'the first hand scroll up after a draw is seen')
    gave.scrollHeight += 93
    app.drawn()
    assert.equal(gave.scrollTop, 100, 'new output does not pull the reader back')
  } finally { for (const k in prev) globalThis[k] = prev[k] }
})

test('keys on the separator under output count from how tall the output is now', () => {
  const listeners = [], sent = []
  const root = { dataset: {}, style: {}, children: [], querySelector: () => null, querySelectorAll: () => [], addEventListener(type, fn) { if (type === 'keydown') listeners.push(fn) } }
  const prev = {}
  for (const k of ['addEventListener', 'document', 'matchMedia', 'innerHeight', 'ResizeObserver', 'setTimeout', 'requestAnimationFrame']) prev[k] = globalThis[k]
  globalThis.addEventListener = () => {}
  globalThis.document = { documentElement: { dataset: {}, style: { setProperty() {} } }, body: { style: { setProperty() {} }, classList: { add() {}, remove() {} }, append() {} }, activeElement: null, addEventListener() {} }
  globalThis.matchMedia = () => ({ matches: false })
  globalThis.innerHeight = 500
  globalThis.ResizeObserver = undefined
  globalThis.setTimeout = globalThis.requestAnimationFrame = () => 0
  try {
    eval(src.replace(/export /g, '') + '; moves')(root, { event: (name, el, value) => sent.push(value) })
    const edge = { previousElementSibling: { offsetHeight: 60 }, closest: sel => sel === '.gave-edge' ? edge : null }
    for (const key of ['ArrowUp', 'ArrowDown', 'Home', 'End', 'Enter']) for (const fn of listeners) fn({ key, target: edge, preventDefault() {}, stopPropagation() {} })
    assert.deepEqual(sent, ['44', '76', '16', '300', ''])
  } finally { for (const k in prev) globalThis[k] = prev[k] }
})

test('opening a step makes the tool calls region that much taller', () => {
  const heard = {}
  const step = { offsetHeight: 250, firstElementChild: { offsetHeight: 28 } }
  let open = [step]
  const region = { style: {}, scrollTop: 0, scrollHeight: 0, clientHeight: 0, matches: sel => sel === '.tool-calls', querySelectorAll: () => open, classList: { toggle() {} } }
  const root = { dataset: {}, style: {}, children: [], querySelector: () => null, querySelectorAll: sel => sel.includes('.tool-calls') ? [region] : [], addEventListener(type, fn) { (heard[type] ??= []).push(fn) } }
  const prev = {}
  for (const k of ['addEventListener', 'document', 'matchMedia', 'ResizeObserver', 'setTimeout', 'requestAnimationFrame']) prev[k] = globalThis[k]
  globalThis.addEventListener = () => {}
  globalThis.document = { documentElement: { dataset: {}, style: { setProperty() {} } }, body: { style: { setProperty() {} }, classList: { add() {}, remove() {} }, append() {} }, activeElement: null, addEventListener() {} }
  globalThis.matchMedia = () => ({ matches: false })
  globalThis.ResizeObserver = undefined
  globalThis.setTimeout = globalThis.requestAnimationFrame = () => 0
  try {
    eval(src.replace(/export /g, '') + '; moves')(root, { event() {} })
    for (const fn of heard.toggle ?? []) fn({ target: step })
    assert.equal(region.style.maxHeight, 'calc(min(18rem, 50dvh) + 222px)')
    open = []
    for (const fn of heard.toggle) fn({ target: step })
    assert.equal(region.style.maxHeight, '')
  } finally { for (const k in prev) globalThis[k] = prev[k] }
})
