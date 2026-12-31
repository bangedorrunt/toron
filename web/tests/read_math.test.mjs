import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'

const source = fs.readFileSync(new URL('../read.js', import.meta.url), 'utf8')
const { reads } = new Function(source.replace(/^import .*$/gm, '').replace(/^export /gm, '') + '\nreturn { reads }')()

// A small piece of DOM for Read aloud: text nodes, raw TeX, and MathML with words.
function scene() {
  const spoken = []
  const root = { dataset: {}, addEventListener() {}, querySelector: s => s.includes('data-name') ? msg : null }
  globalThis.ICONS = {}
  globalThis.CSS = { escape: x => x }
  globalThis.setInterval = () => 0
  globalThis.NodeFilter = { SHOW_TEXT: 4 }
  globalThis.document = {
    activeElement: null, hidden: true,
    addEventListener() {}, querySelector: () => null, querySelectorAll: () => [],
    createElement: () => ({ setAttribute() {}, append() {}, appendChild(x) { return x }, remove() {}, addEventListener() {}, classList: { contains: () => false }, isConnected: false }),
    createTreeWalker: b => {
      const all = []
      const visit = n => { all.push(n); for (const k of n.childNodes ?? []) visit(k) }
      visit(b)
      let i = 0
      return { nextNode: () => all[i++] ?? null }
    },
    createRange: () => ({ selectNode() {}, setStart() {}, setEnd() {}, setStartBefore() {}, setEndAfter() {}, getBoundingClientRect: () => ({ top: 100, bottom: 200 }), startContainer: {} }),
  }
  globalThis.SpeechSynthesisUtterance = class { constructor(text) { this.text = text } }
  globalThis.speechSynthesis = { getVoices: () => [{ localService: true, default: true, lang: 'en' }], speak: u => { spoken.push(u.text); u.onend?.() }, cancel() {} }
  globalThis.matchMedia = () => ({ matches: false, addEventListener() {} })
  globalThis.addEventListener = () => {}
  globalThis.innerHeight = 800
  globalThis.requestAnimationFrame = () => 0
  Object.defineProperty(globalThis, 'navigator', { value: { language: 'en', platform: '' }, configurable: true })

  const node = (tag, text = '', kids = [], cls = '') => {
    const el = {
      tagName: tag, nodeType: tag === '#text' ? 3 : 1, data: text, childNodes: kids, textContent: text,
      attrs: {}, className: cls, parentElement: null,
      getAttribute(k) { return this.attrs[k] ?? null }, querySelector: () => null,
      closest(q) {
        for (let at = this; at; at = at.parentElement) {
          for (const one of q.split(',')) {
            const parts = one.trim().split(/\s+/)
            let p = parts.length - 1, cur = at
            while (p >= 0 && cur) {
              const part = parts[p]
              const ok = part.startsWith('.') ? (cur.className ?? '').split(' ').includes(part.slice(1)) : cur.tagName?.toLowerCase() === part
              if (!ok) break
              p--
              cur = cur.parentElement
            }
            if (p < 0) return at
          }
        }
        return null
      },
    }
    for (const k of kids) k.parentElement = el
    return el
  }
  const text = t => node('#text', t)
  const tex = (raw, words, display = 'inline') => node('span', '', [
    node('span', '', [text(raw)], 'raw'),
    Object.assign(node('math', '', [text(words)]), { attrs: { 'aria-label': words, display } }),
  ], 'tex')
  const el = (tag, kids) => node(tag, '', kids)

  // The first case of t3code's readAloudMath.browser.test.ts, as toron draws it.
  const blocks = [
    el('p', [text('The loss is '), tex('$x^2 + y^2$', 'x squared plus y squared'), text(' over '), tex('$n$', 'n'), text(' samples.')]),
    el('p', [tex('$$\\frac{a}{b}$$', 'a over b', 'block')]),
    el('p', [text('Prices stay $5 and $10.')]),
  ]
  const msg = { querySelectorAll: () => blocks }
  const app = { drawn: null, event() { return true }, call: () => ['x', 'Read'] }
  reads(root, app, { calm: () => true })
  return {
    root,
    read() { app.drawn(); root.dataset.hand = '1 aloud read msg'; app.drawn(); return spoken },
  }
}

test('Read aloud speaks a rendered formula in words, not its raw TeX', () => {
  const w = scene()
  w.root.dataset.math = 'yes'
  assert.deepEqual(w.read() , ['The loss is x squared plus y squared over n samples.', 'a over b.', 'Prices stay $5 and $10.'])
})

test('Read aloud reads raw TeX when the formula is not drawn', () => {
  const w = scene()
  w.root.dataset.math = 'no'
  assert.deepEqual(w.read(), ['The loss is $x^2 + y^2$ over $n$ samples.', '$$\\frac{a}{b}$$', 'Prices stay $5 and $10.'])
})
