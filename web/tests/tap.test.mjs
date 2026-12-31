import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'

const source = fs.readFileSync(new URL('../touch.js', import.meta.url), 'utf8')
const part = source.slice(source.indexOf('  let went = null'), source.indexOf('  // ---- the parts of a thread row'))
const events = {}, clicks = [], click_stops = []
globalThis.addEventListener = (k, f, how) => { if (how === true) (events[k] ??= []).push(f) }
globalThis.removeEventListener = (k, f) => {
  if (k === 'click' && click_stops.includes(f)) click_stops.splice(click_stops.indexOf(f), 1)
}
globalThis.document = { elementFromPoint: () => globalThis.over }
new Function('moved', part)(false)
const down = ev => events.pointerdown.forEach(f => f(ev))
const up = ev => events.pointerup.forEach(f => f(ev))

function button() {
  const b = {
    disabled: false, isConnected: true, contains: n => n === b,
    closest: s => s === 'button' ? b : null,
    click() { clicks.push(this) },
  }
  return b
}

test('a touch tap whose click never comes presses the button once, and a click that does come is stopped', () => {
  const b = button()
  globalThis.over = b
  clicks.length = 0
  // Record the capture click stop installed after the fallback press.
  const add = globalThis.addEventListener
  globalThis.addEventListener = (k, f, how) => { if (k === 'click' && (how === true || how?.capture === true)) click_stops.push(f); else add(k, f, how) }
  down({ isPrimary: true, button: 0, pointerId: 1, pointerType: 'touch', clientX: 10, clientY: 20, target: { closest: () => b } })
  up({ pointerId: 1, clientX: 11, clientY: 21 })
  assert.equal(clicks.length, 1)
  assert.equal(clicks[0], b)
  assert.equal(click_stops.length, 1)
  // A key click (detail 0) always passes, even after a long wait.
  let stopped = false
  click_stops[0]({ detail: 0, stopPropagation() { stopped = true }, preventDefault() {} })
  assert.equal(stopped, false)
  // The ghost click of the finger can arrive a second later and is swallowed.
  click_stops[0]({ detail: 1, stopPropagation() { stopped = true }, preventDefault() {} })
  assert.equal(stopped, true)
  globalThis.addEventListener = add
  // A press that slides off the button does nothing.
  const other = button()
  down({ isPrimary: true, button: 0, pointerId: 2, pointerType: 'touch', clientX: 10, clientY: 20, target: { closest: () => b } })
  up({ pointerId: 2, clientX: 40, clientY: 40, target: { closest: () => other } })
  assert.equal(clicks.length, 1)
  // A quick next tap removes the earlier click stop before its own press.
  assert.equal(click_stops.length, 0)
  down({ isPrimary: true, button: 0, pointerId: 3, pointerType: 'touch', clientX: 10, clientY: 20, target: { closest: () => b } })
  assert.equal(click_stops.length, 0)
})

test('a mouse press on a button it let go on leaves the real click to the browser', () => {
  const b = button()
  globalThis.over = b
  clicks.length = 0
  down({ isPrimary: true, button: 0, pointerId: 4, pointerType: 'mouse', clientX: 10, clientY: 20, target: { closest: () => b } })
  up({ pointerId: 4, clientX: 11, clientY: 21 })
  assert.equal(clicks.length, 0)
})
