import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'

const likes = new Function(fs.readFileSync(new URL('../like.js', import.meta.url), 'utf8').replace(/^export /gm, '') + '\nreturn likes')()

function node(tag = 'DIV') {
  return {
    tagName: tag.toUpperCase(), childNodes: [], parentNode: null, dataset: {}, attrs: {}, className: '',
    scrolled: 0, scrollIntoView() { this.scrolled++ },
    get isConnected() { return this === document.body || !!this.parentNode },
    addEventListener() {}, append(...xs) { for (const x of xs) { x.parentNode = this; this.childNodes.push(x) } },
    setAttribute(k, v) { this.attrs[k] = String(v) }, getAttribute(k) { return this.attrs[k] ?? null },
    focus() { document.activeElement = this },
    querySelector(s) {
      const walk = el => {
        if (s.includes('[data-row-chip]') && el.attrs['data-row-chip'] !== undefined) {
          const lifted = s.includes('.chip.lifted') && el.closest('.chip.lifted')
          if (lifted || s.includes('.chip.on') && el.closest('.chip.on')) return el
        }
        if (s === '.sift .sift-on' && el.dataset.siftOn) return el
        for (const k of el.childNodes ?? []) { const got = walk(k); if (got) return got }
        return null
      }
      return walk(this)
    },
    closest(sel) {
      const need = sel.split('.').filter(Boolean)
      for (let n = this; n; n = n.parentNode) if (need.every(c => n.classList.contains(c))) return n
      return null
    },
    get classList() { const c = this.className.split(/\s+/); return { contains: x => c.includes(x) } },
  }
}

globalThis.document = {
  body: node('body'), documentElement: { style: { getPropertyValue: () => '' } },
  activeElement: null, hasFocus: () => true, createElement: t => node(t), querySelector: () => null,
}
globalThis.addEventListener = () => {}
globalThis.localStorage = { getItem: () => null, setItem() {}, removeItem() {} }

const root = node('div')
const lifted = node('div'), on = node('div'), mark = node('div')
lifted.className = 'chip lifted'; on.className = 'chip on'
const chip = node('button'); chip.setAttribute('data-row-chip', 'title')
lifted.append(chip); mark.dataset.siftOn = 'yes'
root.append(lifted, on, mark)
const app = { drawn() {} }
document.querySelector = s => root.querySelector(s)
likes(root, app, () => {})

test('multiword hands find their own words, not just the first two', () => {
  root.dataset.hand = '1 see row chip'
  app.drawn()
  assert.equal(document.activeElement, chip)
  assert.equal(chip.scrolled, 1)
  root.dataset.hand = '2 see settings search mark'
  app.drawn()
  assert.equal(mark.scrolled, 1)
})
