import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'

const source = fs.readFileSync(new URL('../read.js', import.meta.url), 'utf8')
const { reads } = new Function(source.replace(/^import .*$/gm, '').replace(/^export /gm, '') + '\nreturn { reads }')()

// A small piece of DOM for one message with three sentences, and a selection on a word in one of them.
function scene() {
  const spoken = []
  const events = []
  const timers = []
  const root = { dataset: { aloud: 'yes' }, addEventListener() {}, contains: () => true, querySelector: s => s.includes('data-name') ? msg : null }
  globalThis.ICONS = {}
  globalThis.CSS = { escape: x => x }
  globalThis.setInterval = () => 0
  globalThis.setTimeout = f => { timers.push(f); return timers.length }
  globalThis.clearTimeout = () => {}
  globalThis.NodeFilter = { SHOW_TEXT: 4 }
  globalThis.Range = { START_TO_END: 0, END_TO_START: 1 }

  const nodes = []
  const textNode = (data, parent) => { const n = { nodeType: 3, data, parentElement: parent, order: nodes.length }; nodes.push(n); return n }
  const el = (tag, kids = [], cls = '') => {
    const node = { tagName: tag, nodeType: 1, childNodes: kids, className: cls, parentElement: null, getAttribute: () => null, querySelector: () => null, closest: () => null }
    for (const k of kids) k.parentElement = node
    return node
  }
  const quotes = { matches: () => false, closest: () => quotes, contains: () => true, querySelectorAll: () => [], getBoundingClientRect: () => ({ top: 100, bottom: 200, left: 100, width: 200 }) }
  const blocks = ['One. ', 'Two. ', 'Three.'].map(s => {
    const p = el('p', [textNode(s, null)])
    p.closest = q => q.includes('data-quotes') ? quotes : null
    return p
  })
  const msg = { querySelectorAll: () => blocks }

  const cmp = (a, b) => a[0] !== b[0] ? a[0] - b[0] : a[1] - b[1]
  const docListeners = {}
  const listeners = {}
  globalThis.document = {
    activeElement: null, hidden: true, body: { append() {} },
    addEventListener(name, f) { docListeners[name] = f }, querySelector: () => msg, querySelectorAll: () => [],
    createElement: () => {
      const b = {
        className: '', style: {}, isConnected: false, setAttribute() {}, append(...kids) { for (const k of kids) if (typeof k === 'string') b.textContent = (b.textContent ?? '') + k },
        appendChild(x) { return x }, addEventListener(name, go) { b[name] = go }, remove() {},
        classList: { toggle() {}, contains: () => false }, getBoundingClientRect: () => ({ top: 100, bottom: 200, left: 100, width: 200 }),
      }
      return b
    },
    createTreeWalker: b => {
      const all = []
      const visit = n => { all.push(n); for (const k of n.childNodes ?? []) visit(k) }
      visit(b)
      let i = 0
      return { nextNode: () => all[i++] ?? null }
    },
    createRange: () => ({
      setStart(n, off) { this.from = [n.order, off] }, setEnd(n, off) { this.to = [n.order, off] },
      setStartBefore(n) { this.from = [n.order - 1, n.parentElement.childNodes[0].data.length] },
      setEndAfter(n) { this.to = [n.order, n.data.length] },
      getBoundingClientRect: () => ({ top: 100, bottom: 200, left: 100, width: 200 }),
      // DOM Range: "START_TO_END: compare the end boundary-point of this Range to the start boundary-point
      // of sourceRange"; "END_TO_START: compare the start boundary-point of this Range to the end
      // boundary-point of sourceRange".
      compareBoundaryPoints(how, other) { return cmp(how === Range.START_TO_END ? this.to : this.from, how === Range.START_TO_END ? other.from : other.to) },
    }),
  }
  globalThis.SpeechSynthesisUtterance = class { constructor(text) { this.text = text } }
  globalThis.speechSynthesis = { getVoices: () => [{ localService: true, default: true, lang: 'en' }], speak: u => { spoken.push(u.text); u.onend?.() }, cancel() {} }
  globalThis.matchMedia = () => ({ matches: false, addEventListener() {} })
  globalThis.addEventListener = (name, f) => { listeners[name] = f }
  globalThis.innerWidth = 1400
  globalThis.innerHeight = 800
  globalThis.requestAnimationFrame = () => 0
  Object.defineProperty(globalThis, 'navigator', { value: { language: 'en', platform: '' }, configurable: true })

  let selection = null
  globalThis.getSelection = () => selection
  const buttons = []
  const make = globalThis.document.createElement
  globalThis.document.createElement = () => { const b = make(); buttons.push(b); return b }
  const app = { drawn: null, event(name, _target, value) { events.push([name, value]); return true } }
  reads(root, app, { calm: () => true })
  return {
    choose(word) {
      const block = blocks.find(p => p.childNodes[0].data.includes(word))
      const n = block.childNodes[0]
      selection = {
        anchorNode: n, focusNode: n, toString: () => word,
        getRangeAt: () => ({ cloneRange() { const r = globalThis.document.createRange(); r.setStart(n, 0); r.setEnd(n, word.length); return r } }),
      }
      docListeners.selectionchange?.()
      for (const f of timers.splice(0)) f()
      const from = buttons.find(b => b.textContent === 'Read from here')
      assert.ok(from, 'a Read from here button is shown for selected words')
      if (from.hidden !== false) { throw new Error('buttons: ' + buttons.map(b => b.textContent + ':' + b.hidden).join(' | ') + ' events=' + JSON.stringify(events) + ' timers=' + timers.length) }
      from.click()
      root.dataset.hand = '1 aloud read msg'
      app.drawn()
      return spoken
    },
  }
}

test('reading aloud begins at the word you chose', () => {
  assert.deepEqual(scene().choose('Two'), ['Two.', 'Three.'])
})
