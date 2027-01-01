import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'

const source = fs.readFileSync(new URL('../paint.js', import.meta.url), 'utf8')
const { painter, COLORS, TOOLS } = new Function(source.replace(/^export /gm, '') + '\nreturn { painter, COLORS, TOOLS }')()

function scene(show = 200) {
  const calls = [], added = [], downloaded = [], buttons = [], inputs = []
  const ctx = {
    clearRect() { calls.push(['clear']) },
    drawImage(...a) { calls.push(['drawImage', ...a]) },
    beginPath() { calls.push(['begin']) },
    moveTo(x, y) { calls.push(['move', x, y]) },
    lineTo(x, y) { calls.push(['line', x, y]) },
    stroke() { calls.push(['stroke']) },
    closePath() {}, fill() { calls.push(['fill']) },
    fillText(t, x, y) { calls.push(['text', t, x, y]) },
    strokeText(t, x, y) { calls.push(['outline', t, x, y]) },
    set strokeStyle(v) {}, set fillStyle(v) {},
    set lineWidth(v) { calls.push(['width', v]) }, set lineCap(v) {}, set lineJoin(v) {},
    set font(v) { calls.push(['font', v]) },
  }
  globalThis.document = {
    documentElement: {}, body: { append(a) { downloaded.push(a) } },
    createElement(tag) {
      const el = {
        tag, className: '', dataset: {}, style: {}, kids: [], hidden: false, attrs: {}, value: '',
        setAttribute(k, v) { this.attrs[k] = v },
        append(...xs) { this.kids.push(...xs); for (const k of xs) k.parent = this }, remove() { this.gone = true },
        querySelectorAll(sel) { const all = []; const walk = n => { for (const k of n.kids ?? []) { if (sel === '[data-paint]' && k.dataset?.paint !== undefined) all.push(k); if (sel === '[data-color]' && k.dataset?.color !== undefined) all.push(k); walk(k) } }; walk(this); return all },
        addEventListener(k, f) { (this.listeners ??= {})[k] = f },
        getContext: () => ctx,
        toBlob(go) { go({ type: 'image/png' }) },
        click() { downloaded.push(this) },
        getBoundingClientRect: () => ({ left: 0, top: 0, width: show, height: show / 2 }),
        setPointerCapture() {},
        focus() {},
      }
      buttons.push(el)
      if (tag === 'input') inputs.push(el)
      return el
    },
  }
  globalThis.getComputedStyle = () => ({ getPropertyValue: () => '#2563eb' })
  globalThis.URL.createObjectURL = () => 'blob:painted'
  globalThis.File = class { constructor(parts, name, opts) { this.name = name; this.type = opts.type } }
  const veil = { classList: { add() {}, remove() {} }, append() {}, getBoundingClientRect: () => ({ left: 0, top: 0 }) }
  const pic = { naturalWidth: 400, naturalHeight: 200, getBoundingClientRect: () => ({ width: 200, height: 100 }) }
  let done = 0
  const p = painter(veil, pic, { add: files => added.push(files[0].name) }, () => done++)
  return { p, ctx, calls, buttons, inputs, added, downloaded, done: () => done }
}

test('the canvas paints the picture first, at the size of the marks on screen', () => {
  const w = scene()
  assert.deepEqual(TOOLS.map(t => t[1]), ['Draw freehand (D)', 'Arrow (A)', 'Text (T)', 'Erase (E)'])
  assert.deepEqual(COLORS.map(c => c[1]), ['Accent', 'Red', 'Amber', 'Green', 'White', 'Black'])
  assert.deepEqual(w.calls[0], ['clear'])
  assert.deepEqual(w.calls[1].slice(2), [0, 0, 400, 200])
  assert.equal(w.calls[1][0], 'drawImage')
  w.p.key({ key: 'd', preventDefault() {} })
  w.buttons.find(b => b.dataset.color === '1').listeners.click()
  assert.equal(w.p.color(), 1)
  const group = w.buttons.find(b => b.role === 'radiogroup')
  assert.equal(group.kids.length, 6)
  assert.equal(w.buttons.filter(b => b.attrs['aria-pressed'] !== undefined).length, 4)
  assert.equal(w.buttons.filter(b => b.attrs['aria-checked'] !== undefined).length, 6)
  assert.equal(w.buttons.filter(b => b.attrs.role === '').length, 0)
  assert.equal(w.p.key({ key: 'Escape' }), true)
  assert.equal(w.done(), 1)
})

test('marks are sized by the canvas as it is shown, and labels stand at the place with an outline', () => {
  const w = scene(800)
  const canvas = w.buttons.find(b => b.tag === 'canvas')
  w.buttons.find(b => b.dataset.paint === 'text').listeners.click()
  canvas.listeners.pointerdown({ clientX: 40, clientY: 40, pointerId: 1, stopPropagation() {} })
  assert.equal(w.inputs[0].style.left, '40px', 'got ' + w.inputs[0].style.left)
  assert.equal(w.inputs[0].style.top, '40px')
  w.inputs[0].value = 'Hello'
  w.inputs[0].listeners.keydown({ key: 'Enter', preventDefault() {}, stopPropagation() {} })
  assert.equal(w.calls.some(c => c[0] === 'outline' && c[1] === 'Hello'), true)
  assert.equal(w.calls.some(c => c[0] === 'width' && c[1] === 2), true)
})

test('the pen follows every point of the hand, and Undo takes it back', () => {
  const w = scene()
  const canvas = w.buttons.find(b => b.tag === 'canvas')
  canvas.listeners.pointerdown({ clientX: 10, clientY: 10, pointerId: 1, stopPropagation() {} })
  canvas.listeners.pointermove({ clientX: 60, clientY: 60, pointerId: 1, stopPropagation() {}, getCoalescedEvents: () => [
    { clientX: 25, clientY: 40 }, { clientX: 40, clientY: 25 }, { clientX: 60, clientY: 60 },
  ] })
  canvas.listeners.pointerup({ pointerId: 1, stopPropagation() {} })
  assert.equal(w.p.marks().length, 1)
  assert.equal(w.p.marks()[0].kind, 'draw')
  assert.deepEqual(w.p.marks()[0].points, [[20, 20], [50, 80], [80, 50], [120, 120]])
  assert.equal(w.calls.filter(c => c[0] === 'line').length >= 3, true)
  assert.equal(w.p.key({ key: 'z', ctrlKey: true, preventDefault() {} }), true)
  assert.equal(w.p.marks().length, 0)
  assert.equal(w.calls.filter(c => c[0] === 'drawImage').length > 0, true)
})

test('text uses a field at the place, Escape cancels without closing, Enter sets it', () => {
  const w = scene()
  w.buttons.find(b => b.dataset.paint === 'text').listeners.click()
  const canvas = w.buttons.find(b => b.tag === 'canvas')
  canvas.listeners.pointerdown({ clientX: 20, clientY: 20, pointerId: 1, stopPropagation() {} })
  assert.equal(w.inputs.length, 1)
  w.inputs[0].value = 'No'
  w.inputs[0].listeners.keydown({ key: 'Escape', preventDefault() {}, stopPropagation() {} })
  assert.equal(w.p.marks().length, 0)
  assert.equal(w.done(), 0)
  canvas.listeners.pointerdown({ clientX: 20, clientY: 20, pointerId: 1, stopPropagation() {} })
  w.inputs[1].value = 'Yes'
  w.inputs[1].listeners.keydown({ key: 'Enter', preventDefault() {}, stopPropagation() {} })
  assert.equal(w.p.marks().length, 1)
  assert.equal(w.p.marks()[0].text, 'Yes')
  assert.equal(w.done(), 0)
})

test('erase takes the upper mark touched, and Save and Add to chat carry the picture', () => {
  const w = scene()
  const canvas = w.buttons.find(b => b.tag === 'canvas')
  for (const [color, y] of [[0, 20], [1, 22]]) {
    w.buttons.find(b => b.dataset.color === String(color)).listeners.click()
    canvas.listeners.pointerdown({ clientX: 10, clientY: y, pointerId: 1, stopPropagation() {} })
    canvas.listeners.pointermove({ clientX: 60, clientY: y, pointerId: 1, stopPropagation() {} })
    canvas.listeners.pointerup({ pointerId: 1, stopPropagation() {} })
  }
  assert.equal(w.p.marks().length, 2)
  w.buttons.find(b => b.dataset.paint === 'erase').listeners.click()
  canvas.listeners.pointerdown({ clientX: 30, clientY: 21, pointerId: 1, stopPropagation() {} })
  assert.equal(w.p.marks().length, 1)
  assert.equal(w.p.marks()[0].color, 0)
  w.buttons.find(b => b.dataset.paint === 'save').listeners.click()
  w.buttons.find(b => b.dataset.paint === 'add').listeners.click()
  assert.deepEqual(w.added, ['painted.png'])
  assert.equal(w.done(), 1)
  // Every saved blob was drawn over the picture, not an empty canvas.
  assert.equal(w.calls.filter(c => c[0] === 'drawImage').length, w.calls.filter(c => c[0] === 'clear').length)
})

test('Done on a picture waiting in the box takes its place, with its own name as PNG', () => {
  const source = fs.readFileSync(new URL('../paint.js', import.meta.url), 'utf8')
  const { painter } = new Function(source.replace(/^export /gm, '') + '\nreturn { painter }')()
  const replaced = [], added = []
  globalThis.document = {
    documentElement: {}, body: { append() {} },
    createElement(tag) {
      return {
        tag, className: '', dataset: {}, style: {}, kids: [], attrs: {}, value: '',
        setAttribute(k, v) { this.attrs[k] = v },
        append(...xs) { this.kids.push(...xs); for (const k of xs) k.parent = this }, remove() {},
        querySelectorAll(sel) { const all = []; const walk = n => { for (const k of n.kids ?? []) { if (sel === '[data-paint]' && k.dataset?.paint !== undefined) all.push(k); if (sel === '[data-color]' && k.dataset?.color !== undefined) all.push(k); walk(k) } }; walk(this); return all },
        addEventListener(k, f) { (this.listeners ??= {})[k] = f },
        getContext: () => ({ clearRect() {}, drawImage() {}, beginPath() {}, moveTo() {}, lineTo() {}, stroke() {}, closePath() {}, fill() {}, fillText() {}, strokeText() {}, set strokeStyle(v) {}, set fillStyle(v) {}, set lineWidth(v) {}, set lineCap(v) {}, set lineJoin(v) {}, set font(v) {} }),
        toBlob(go) { go({ type: 'image/png' }) },
        getBoundingClientRect: () => ({ left: 0, top: 0, width: 200, height: 100 }),
      }
    },
  }
  globalThis.File = class { constructor(parts, name) { this.name = name } }
  const veil = { kids: [], classList: { add() {}, remove() {} }, append(...xs) { this.kids.push(...xs) }, getBoundingClientRect: () => ({ left: 0, top: 0 }) }
  const pic = { naturalWidth: 400, naturalHeight: 200, getBoundingClientRect: () => ({ width: 200, height: 100 }) }
  let closed = 0
  painter(veil, pic, { add: files => added.push(files[0].name) }, () => {}, { waiting: true, name: 'photo.heic', done: () => closed++, replace: blob => replaced.push(blob.type) })
  const done = veil.kids.flatMap(k => k.kids ?? []).find(b => b.dataset.paint === 'done')
  done.listeners.click()
  assert.deepEqual(replaced, ['image/png'])
  assert.deepEqual(added, [])
  assert.equal(closed, 1)
})

test('Done closes the waiting picture before delivering its blob, even if toBlob fails', () => {
  const source = fs.readFileSync(new URL('../paint.js', import.meta.url), 'utf8')
  const { painter } = new Function(source.replace(/^export /gm, '') + '\nreturn { painter }')()
  const order = []
  globalThis.document = {
    documentElement: {}, body: { append() {} },
    createElement(tag) {
      return {
        tag, className: '', dataset: {}, style: {}, kids: [], attrs: {}, value: '',
        setAttribute(k, v) { this.attrs[k] = v },
        append(...xs) { this.kids.push(...xs) }, remove() { order.push('shut') },
        querySelectorAll(sel) { const all = []; const walk = n => { for (const k of n.kids ?? []) { if (sel === '[data-paint]' && k.dataset?.paint !== undefined) all.push(k); if (sel === '[data-color]' && k.dataset?.color !== undefined) all.push(k); walk(k) } }; walk(this); return all },
        addEventListener(k, f) { (this.listeners ??= {})[k] = f },
        getContext: () => ({ clearRect() {}, drawImage() {}, beginPath() {}, moveTo() {}, lineTo() {}, stroke() {}, closePath() {}, fill() {}, fillText() {}, strokeText() {}, set strokeStyle(v) {}, set fillStyle(v) {}, set lineWidth(v) {}, set lineCap(v) {}, set lineJoin(v) {}, set font(v) {} }),
        toBlob() { order.push('blob'); return false },
        getBoundingClientRect: () => ({ left: 0, top: 0, width: 200, height: 100 }),
      }
    },
  }
  const veil = { classList: { add() {}, remove() {} }, append() {}, getBoundingClientRect: () => ({ left: 0, top: 0 }) }
  const pic = { naturalWidth: 400, naturalHeight: 200, getBoundingClientRect: () => ({ width: 200, height: 100 }) }
  const p = painter(veil, pic, { add() {} }, () => {}, { waiting: true, done: () => order.push('done'), replace: () => order.push('replace') })
  p.done()
  assert.equal(order.includes('shut'), true)
  assert.ok(order.indexOf('shut') < order.indexOf('done'), order.join(','))
  assert.equal(order.includes('done'), true)
  assert.equal(order.includes('blob'), true)
})

test('a second finger, a wrong pointerup, and a cancelled stroke each change the marks once', () => {
  const w = scene()
  const canvas = w.buttons.find(b => b.tag === 'canvas')
  const undo = w.buttons.find(b => b.dataset.paint === 'undo')
  const stroke = id => {
    canvas.listeners.pointerdown({ clientX: 10, clientY: 10, pointerId: id, stopPropagation() {} })
    canvas.listeners.pointermove({ clientX: 60, clientY: 60, pointerId: id, stopPropagation() {} })
    canvas.listeners.pointerup({ pointerId: id, stopPropagation() {} })
  }
  stroke(1)
  assert.equal(w.p.marks().length, 1)
  // A second finger while a stroke is open cannot start another stroke.
  canvas.listeners.pointerdown({ clientX: 10, clientY: 10, pointerId: 1, stopPropagation() {} })
  canvas.listeners.pointerdown({ clientX: 12, clientY: 12, pointerId: 2, stopPropagation() {} })
  // A pointerup from another pointer cannot commit the open stroke.
  canvas.listeners.pointerup({ pointerId: 9, stopPropagation() {} })
  assert.equal(w.p.marks().length, 1)
  // A cancelled stroke is committed once, so Undo can take it back.
  canvas.listeners.pointercancel({ pointerId: 1, stopPropagation() {} })
  assert.equal(w.p.marks().length, 2)
  undo.listeners.click()
  assert.equal(w.p.marks().length, 1)
  undo.listeners.click()
  assert.equal(w.p.marks().length, 0)
})

test('a stroke keeps its pointer events from the page, and an immediate tap on Undo acts once', () => {
  const w = scene()
  const canvas = w.buttons.find(b => b.tag === 'canvas')
  const undo = w.buttons.find(b => b.dataset.paint === 'undo')
  let passed = 0
  const handled = () => { passed++ }
  canvas.listeners.pointerdown({ clientX: 10, clientY: 10, pointerId: 1, stopPropagation: handled })
  canvas.listeners.pointermove({ clientX: 60, clientY: 60, pointerId: 1, stopPropagation: handled })
  canvas.listeners.pointerup({ pointerId: 1, stopPropagation: handled })
  assert.equal(passed, 3)
  assert.equal(w.p.marks().length, 1)
  // At once: a tap on Undo sends pointerup and click; only click acts.
  undo.listeners.pointerup?.()
  undo.listeners.click()
  assert.equal(w.p.marks().length, 0)
})

test('a press that slides onto another tool and lets go there does nothing', () => {
  const w = scene()
  const draw = w.buttons.find(b => b.dataset.paint === 'draw')
  const text = w.buttons.find(b => b.dataset.paint === 'text')
  draw.listeners.pointerdown({ pointerId: 1, clientX: 10, clientY: 10 })
  text.listeners.pointerup({ pointerId: 1, clientX: 40, clientY: 40 })
  assert.equal(w.p.tool(), 'draw')
  assert.equal(w.inputs.length, 0)
})

test('a touch tap on Undo acts once even when the click never comes, and never twice when it does', () => {
  const w = scene()
  const canvas = w.buttons.find(b => b.tag === 'canvas')
  const undo = w.buttons.find(b => b.dataset.paint === 'undo')
  canvas.listeners.pointerdown({ clientX: 10, clientY: 10, pointerId: 1, stopPropagation() {} })
  canvas.listeners.pointermove({ clientX: 60, clientY: 60, pointerId: 1, stopPropagation() {} })
  canvas.listeners.pointerup({ pointerId: 1, stopPropagation() {} })
  assert.equal(w.p.marks().length, 1)
  // No click: the tap still undoes the stroke.
  undo.listeners.pointerdown({ pointerId: 2, clientX: 10, clientY: 20 })
  undo.listeners.pointerup({ pointerId: 2, clientX: 11, clientY: 21 })
  assert.equal(w.p.marks().length, 0)
  // A later click alone acts once.
  for (const [id, x] of [[10, 10], [11, 40]]) {
    canvas.listeners.pointerdown({ clientX: x, clientY: 10, pointerId: id, stopPropagation() {} })
    canvas.listeners.pointerup({ pointerId: id, stopPropagation() {} })
  }
  assert.equal(w.p.marks().length, 2)
  undo.listeners.click()
  assert.equal(w.p.marks().length, 1)
  // When a click does follow a tap, it does not undo a second time.
  canvas.listeners.pointerdown({ clientX: 10, clientY: 10, pointerId: 3, stopPropagation() {} })
  canvas.listeners.pointerup({ pointerId: 3, stopPropagation() {} })
  undo.listeners.pointerdown({ pointerId: 4, clientX: 10, clientY: 20 })
  undo.listeners.pointerup({ pointerId: 4, clientX: 11, clientY: 21 })
  undo.listeners.click({ detail: 1 })
  assert.equal(w.p.marks().length, 0)
})

test('words still being typed go onto the picture at the next press, Add to chat or Done', () => {
  const press = (w, what) => w.buttons.find(b => b.dataset.paint === what).listeners.click()
  const down = (w, x) => w.buttons.find(b => b.tag === 'canvas').listeners.pointerdown({ clientX: x, clientY: 40, pointerId: 1, stopPropagation() {} })
  for (const what of ['add', 'done', 'save']) {
    const w = scene(800)
    press(w, 'text')
    down(w, 40); w.inputs[0].value = 'First'
    down(w, 90); w.inputs[1].value = 'Second'
    assert.equal(w.inputs[0].gone, true)
    press(w, what)
    assert.deepEqual(w.p.marks().map(m => m.text), ['First', 'Second'], what)
  }
})

test('Undo is greyed while there is nothing to take back', () => {
  const w = scene()
  const undo = w.buttons.find(b => b.dataset.paint === 'undo'), canvas = w.buttons.find(b => b.tag === 'canvas')
  assert.equal(undo.disabled, true)
  canvas.listeners.pointerdown({ clientX: 10, clientY: 10, pointerId: 1, stopPropagation() {} })
  canvas.listeners.pointerup({ pointerId: 1, stopPropagation() {} })
  assert.equal(undo.disabled, false)
  w.p.undo()
  assert.equal(undo.disabled, true)
})
