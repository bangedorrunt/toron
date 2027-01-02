import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'

const source = fs.readFileSync(new URL('../app.js', import.meta.url), 'utf8').split('// ---- together')[0]
const names = ['ICONS', 'move', 'moves', 'reads', 'edge', 'edits', 'writes', 'laid', 'says', 'likes', 'had', 'keeps']
const { apply, focus_held, focus_restored } = new Function(...names,
  source.replace(/^import .*$/gm, '').replace(/^export /gm, '') + '\nreturn { apply, focus_held, focus_restored }',
)(...names.map(n => n === 'move' ? { left() {}, calm: () => true } : {}))

function node(tag = 'DIV') {
  const n = {
    tagName: tag.toUpperCase(), childNodes: [], parentNode: null, attrs: {}, dataset: {}, value: '',
    className: '', classList: { contains: () => false, add() {}, remove() {} },
    setAttribute(k, v) { this.attrs[k] = String(v); if (k.startsWith('data-')) this.dataset[k.slice(5)] = String(v) },
    getAttribute(k) { return this.attrs[k] ?? null },
    hasAttribute(k) { return k in this.attrs },
    matches(s) { return s.startsWith('[') ? this.hasAttribute(s.slice(1, -1).split('=')[0]) : s === tag || s.split(',').some(x => x.trim() === tag) },
    append(...xs) { for (const x of xs) { x.parentNode = this; this.childNodes.push(x) } },
    insertBefore(x, at) { x.parentNode = this; const i = at ? this.childNodes.indexOf(at) : this.childNodes.length; this.childNodes.splice(i < 0 ? this.childNodes.length : i, 0, x) },
    remove() { if (this.parentNode) this.parentNode.childNodes.splice(this.parentNode.childNodes.indexOf(this), 1); this.parentNode = null; if (document.activeElement === this) document.activeElement = document.body },
    contains(x) { return x === this || this.childNodes.some(k => k.contains(x)) },
    focus() { document.activeElement = this },
    setSelectionRange(start, end, dir) { this.selectionStart = start; this.selectionEnd = end; this.selectionDirection = dir },
    querySelectorAll(sel) {
      const tags = sel.split(',').map(x => x.trim().toUpperCase())
      const out = []
      const walk = el => { if (tags.includes(el.tagName)) out.push(el); for (const k of el.childNodes ?? []) walk(k) }
      walk(this)
      return out
    },
    querySelector(s) {
      const m = s.match(/^\[data-row-chip="([^"]+)"\]$/)
      const walk = el => {
        if (m && el.getAttribute('data-row-chip') === m[1]) return el
        for (const k of el.childNodes) { const got = walk(k); if (got) return got }
        return null
      }
      return walk(this)
    },
  }
  return n
}

globalThis.document = {
  body: node('body'),
  createElement: tag => node(tag),
  createTextNode: t => ({ nodeType: 3, tagName: '#TEXT', data: t, childNodes: [], parentNode: null, replaceWith() {} }),
}
const root = node('div')
const edit = node('div'), top = node('div'), bottom = node('div')
const title = node('button'), project = node('button')
title.setAttribute('data-row-chip', 'title')
title.setAttribute('aria-label', 'Move Thread title, 1 of 2')
project.setAttribute('data-row-chip', 'project')
project.setAttribute('aria-label', 'Move Project, 1 of 1')
top.append(title)
bottom.append(project)
edit.append(top, bottom)
root.append(edit)
document.activeElement = title

test('focus follows a lifted chip that is made anew in another lane', () => {
  const held = focus_held(root, title)
  // The drawn tree took the title out of the top lane and put a new node in the bottom lane.
  apply(root, [
    ['k', [0, 0], []],
    ['k', [0, 1], [['button', { 'data-row-chip': 'title', 'aria-label': 'Move Thread title, 1 of 2' }, ['Move Thread title, 1 of 2']]]],
  ])
  assert.equal(title.parentNode, null)
  assert.equal(document.activeElement, document.body)
  focus_restored(root, held)
  assert.equal(document.activeElement.getAttribute('data-row-chip'), 'title')
  assert.equal(document.activeElement.parentNode, bottom)
})

test('focus and caret come back to a field that the drawing replaced', () => {
  const field_root = node('div')
  const before = node('textarea')
  before.setAttribute('aria-label', 'Describe the result you want')
  before.value = 'ship it'
  before.selectionStart = 5
  before.selectionEnd = 5
  before.selectionDirection = 'none'
  field_root.append(before)
  document.activeElement = before
  const held = focus_held(field_root, before)
  apply(field_root, [
    ['k', [], [['textarea', { 'aria-label': 'Describe the result you want', value: 'ship it tomorrow' }, []]]],
  ])
  assert.equal(before.parentNode, null)
  assert.equal(document.activeElement, document.body)
  focus_restored(field_root, held)
  assert.equal(document.activeElement.getAttribute('aria-label'), 'Describe the result you want')
  assert.equal(document.activeElement.value, 'ship it tomorrow')
  assert.equal(document.activeElement.selectionStart, 5)
})
