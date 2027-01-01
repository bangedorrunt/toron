import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'

const source = fs.readFileSync(new URL('../said.js', import.meta.url), 'utf8')
const says = new Function(source.replace(/^import .*$/gm, '').replace(/^export /gm, '') + '\nreturn says')()

function box() {
  const attrs = {}, classes = new Set()
  const button = {
    attrs, dataset: { do: 'preview' },
    title: '',
    closest: s => s === '.code' ? code : s === '.md' ? { nodeType: 1 } : null,
    setAttribute(k, v) { attrs[k] = v },
  }
  const code = {
    classList: {
      toggle(name) { if (classes.has(name)) { classes.delete(name); return false }; classes.add(name); return true },
    },
  }
  let click = null
  const root = {
    dataset: {}, querySelector: () => null,
    addEventListener(k, f) { if (k === 'click') click = f },
    querySelector: () => null,
  }
  globalThis.document = { addEventListener() {}, querySelector: () => null, querySelectorAll: () => [] }
  globalThis.setTimeout = () => 0
  globalThis.matchMedia = () => ({ matches: false, addEventListener() {} })
  globalThis.addEventListener = () => {}
  says(root, { event() { return true } })
  return { button, code, classes, fire: () => click({ target: { closest: () => button }, preventDefault() {}, stopImmediatePropagation() {} }) }
}

test('a rendered markdown fence swaps between source and preview labels', () => {
  const w = box()
  w.fire()
  assert.equal(w.classes.has('previewing'), true)
  assert.equal(w.button.attrs['aria-pressed'], 'true')
  assert.equal(w.button.attrs['aria-label'], 'Show markdown source')
  w.fire()
  assert.equal(w.button.attrs['aria-pressed'], 'false')
  assert.equal(w.button.attrs['aria-label'], 'Show rendered markdown')
})

test('read aloud skips a hidden markdown preview', () => {
  const source = fs.readFileSync(new URL('../read.js', import.meta.url), 'utf8')
  const reads = new Function(source.replace(/^import .*$/gm, '').replace(/^export /gm, '') + '\nreturn reads')()
  const spoken = []
  const block = (text, rendered) => {
    const textNode = { nodeType: 3, data: text, parentElement: null }
    const el = {
      className: rendered ? 'rolls rendered' : 'md',
      closest(q) { return rendered && q.includes('rendered') ? el : q === 'pre' ? null : null },
      querySelector: () => null, querySelectorAll: () => [],
    }
    textNode.parentElement = el
    return { el, textNode }
  }
  const one = block('Hello once.', false), two = block('Hello twice.', true)
  const msg = {
    querySelectorAll: () => [one.el, two.el],
  }
  globalThis.innerHeight = 800
  globalThis.CSS = { escape: x => x }
  globalThis.NodeFilter = { SHOW_TEXT: 4 }
  globalThis.ICONS = {}
  globalThis.setInterval = () => 0
  globalThis.document = {
    activeElement: null, hidden: true,
    addEventListener() {}, createElement: () => ({ setAttribute() {}, append() {}, appendChild(x) { return x }, remove() {}, addEventListener() {}, classList: { contains: () => false }, isConnected: false }),
    querySelector: () => null,
    createTreeWalker: b => { const n = b === one.el ? one.textNode : two.textNode; let got = false; return { nextNode() { if (got) return null; got = true; return n } } },
    createRange: () => ({ startContainer: one.textNode, setStart() {}, setEnd() {}, getBoundingClientRect: () => ({ top: 100, bottom: 200 }) }),
  }
  globalThis.SpeechSynthesisUtterance = class { constructor(text) { this.text = text } }
  globalThis.speechSynthesis = { getVoices: () => [{ localService: true, default: true, lang: 'en' }], speak: u => spoken.push(u.text), cancel() {} }
  Object.defineProperty(globalThis, 'navigator', { value: { language: 'en', platform: '' }, configurable: true })
  globalThis.matchMedia = () => ({ matches: false, addEventListener() {} })
  globalThis.addEventListener = () => {}
  globalThis.requestAnimationFrame = () => 0
  const root = {
    dataset: {}, addEventListener() {}, querySelector(s) { return s.includes('data-name') ? msg : null },
  }
  const app = { drawn: null, event() { return true }, call: () => ['x', 'Hello once.'] }
  const drawn = app.drawn
  reads(root, app, { calm: () => true })
  drawn?.()
  root.dataset.hand = '1 aloud read msg'
  app.drawn()
  root.dataset.hand = '2 aloud next'
  app.drawn()
  assert.deepEqual(spoken, ['Hello once.'])
})

test('rendered markdown has no lines to break, so the button for that is gone', () => {
  const css = fs.readFileSync(new URL('../app.css', import.meta.url), 'utf8')
  assert.match(css, /\.code\.previewing \[data-do=wrap\]\{display:none\}/)
})
