import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'

const source = fs.readFileSync(new URL('../paint.js', import.meta.url), 'utf8')
const { painter, COLORS, TOOLS } = new Function(source.replace(/^export /gm, '') + '\nreturn { painter, COLORS, TOOLS }')()

function scene() {
  const added = [], downloaded = [], listeners = {}, buttons = []
  globalThis.document = {
    documentElement: {}, body: { append() {} },
    createElement(tag) {
      const el = {
        tag, className: '', dataset: {}, style: {}, kids: [], hidden: false, attrs: {},
        setAttribute(k, v) { this.attrs[k] = v },
        append(...xs) { this.kids.push(...xs) },
        querySelectorAll(sel) { return this.kids.filter(k => k.matches?.(sel) !== false && (sel === '[data-paint]' ? k.dataset.paint !== undefined : k.dataset.color !== undefined)) },
        remove() { this.gone = true },
        addEventListener(k, f) { (this.listeners ??= {})[k] = f },
        getContext: () => ({ clearRect() {}, beginPath() {}, moveTo() {}, lineTo() {}, stroke() {}, closePath() {}, fill() {}, fillText() {}, set strokeStyle(v) {}, set fillStyle(v) {}, set lineWidth(v) {}, set lineCap(v) {}, set lineJoin(v) {}, set font(v) {} }),
        toBlob(go) { go({ type: 'image/png' }) },
        click() { downloaded.push(this.href) },
        getBoundingClientRect: () => ({ left: 0, top: 0, width: 200, height: 100 }),
        setPointerCapture() {},
      }
      buttons.push(el)
      return el
    },
  }
  globalThis.getComputedStyle = () => ({ getPropertyValue: () => '#2563eb' })
  globalThis.URL.createObjectURL = () => 'blob:painted'
  globalThis.File = class { constructor(parts, name, opts) { this.name = name; this.type = opts.type } }
  const veil = { classList: { add() {}, remove() {} }, append() {} }
  const pic = { naturalWidth: 200, naturalHeight: 100 }
  const app = { add: files => added.push(files[0].name) }
  const p = painter(veil, pic, app)
  return { p, buttons, added, downloaded }
}

test('pen, arrow, text, eraser, six colors and undo by key work on the canvas', () => {
  const w = scene()
  assert.equal(COLORS.length, 6) && assert.deepEqual(TOOLS, ['draw', 'arrow', 'text', 'erase'])
  const canvas = w.buttons.find(b => b.tag === 'canvas')
  const [toolButtons, dyes] = [w.buttons.filter(b => b.dataset.paint && TOOLS.includes(b.dataset.paint)), w.buttons.filter(b => b.dataset.color !== undefined)]
  assert.equal(toolButtons.length, 4) && assert.equal(dyes.length, 6)
  dyes[2].listeners.click()
  assert.equal(w.p.color(), 2)
  toolButtons[1].listeners.click()
  assert.equal(w.p.tool(), 'arrow')
  canvas.listeners.pointerdown({ clientX: 10, clientY: 10, pointerId: 1 })
  canvas.listeners.pointermove({ clientX: 40, clientY: 20, pointerId: 1 })
  canvas.listeners.pointerup({ pointerId: 1 })
  assert.equal(w.p.marks().length, 1) && assert.equal(w.p.marks()[0].kind, 'arrow') && assert.equal(w.p.marks()[0].color, 2)
  const undo = w.buttons.find(b => b.dataset.paint === 'undo')
  assert.equal(w.p.key({ key: 'z', ctrlKey: true, preventDefault() {} }), true)
  assert.equal(w.p.marks().length, 0)
  undo.listeners.click()
})

test('Save downloads a PNG and Add to chat hands a PNG to the composer', () => {
  const w = scene()
  const canvas = w.buttons.find(b => b.tag === 'canvas')
  canvas.listeners.pointerdown({ clientX: 5, clientY: 5, pointerId: 1 })
  canvas.listeners.pointerup({ pointerId: 1 })
  w.buttons.find(b => b.dataset.paint === 'save').listeners.click()
  assert.deepEqual(w.downloaded, ['blob:painted'])
  w.buttons.find(b => b.dataset.paint === 'add').listeners.click()
  assert.deepEqual(w.added, ['painted.png'])
})
