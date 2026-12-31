import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'

const source = fs.readFileSync(new URL('../read.js', import.meta.url), 'utf8')
const { reads } = new Function(source.replace(/^import .*$/gm, '').replace(/^export /gm, '') + '\nreturn { reads }')()

test('Read aloud speaks a rendered formula in words, not its raw TeX', () => {
  const spoken = []
  const math = { getAttribute: k => k === 'aria-label' ? 'a over b plus x to the 2' : null }
  const raw = { closest: q => q.includes('.raw') ? raw : null, data: '\\frac{a}{b} + x^2' }
  raw.parentElement = raw
  const block = {
    closest: () => null,
    querySelector: () => null,
    querySelectorAll: sel => sel.includes('math[aria-label]') ? [math] : [],
  }
  const msg = { querySelectorAll: () => [block], querySelector: () => msg }
  globalThis.ICONS = {}
  globalThis.CSS = { escape: x => x }
  globalThis.setInterval = () => 0
  globalThis.NodeFilter = { SHOW_TEXT: 4 }
  globalThis.document = {
    activeElement: null, hidden: true,
    addEventListener() {}, querySelector: () => null, querySelectorAll: () => [],
    createElement: () => ({ setAttribute() {}, append() {}, appendChild(x) { return x }, remove() {}, addEventListener() {}, classList: { contains: () => false }, isConnected: false }),
    createTreeWalker: () => { let got = false; return { nextNode() { if (got) return null; got = true; return raw } } },
    createRange: () => ({ selectNode() {}, setStart() {}, setEnd() {}, getBoundingClientRect: () => ({ top: 100, bottom: 200 }), startContainer: raw }),
  }
  globalThis.SpeechSynthesisUtterance = class { constructor(text) { this.text = text } }
  globalThis.speechSynthesis = { getVoices: () => [{ localService: true, default: true, lang: 'en' }], speak: u => spoken.push(u.text), cancel() {} }
  globalThis.matchMedia = () => ({ matches: false, addEventListener() {} })
  globalThis.addEventListener = () => {}
  globalThis.requestAnimationFrame = () => 0
  globalThis.innerHeight = 800
  Object.defineProperty(globalThis, 'navigator', { value: { language: 'en', platform: '' }, configurable: true })
  const root = { dataset: {}, addEventListener() {}, querySelector: s => s.includes('data-name') ? msg : null }
  const app = { drawn: null, event() { return true }, call: () => ['x', 'Read'] }
  const drawn = app.drawn
  reads(root, app, { calm: () => true })
  drawn?.()
  root.dataset.hand = '1 aloud read msg'
  app.drawn()
  assert.deepEqual(spoken, ['a over b plus x to the 2'])
})
