import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'

const source = fs.readFileSync(new URL('../app.js', import.meta.url), 'utf8').split('// ---- together')[0]
const names = ['ICONS', 'move', 'moves', 'reads', 'edge', 'edits', 'writes', 'laid', 'says', 'likes', 'had', 'keeps']
const { apply, focus_held, focus_restored, listen } = new Function(...names,
  source.replace(/^import .*$/gm, '').replace(/^export /gm, '') + '\nreturn { apply, focus_held, focus_restored, listen }',
)(...names.map(n => n === 'move' ? { left() {}, calm: () => true } : {}))
const likes = new Function(fs.readFileSync(new URL('../like.js', import.meta.url), 'utf8').replace(/^export /gm, '') + '\nreturn likes')()

function node(tag = 'DIV') {
  const n = {
    tagName: tag.toUpperCase(), childNodes: [], parentNode: null, attrs: {}, dataset: {}, value: '',
    get isConnected() { return this === document.body || !!this.parentNode },
    className: '',
    get classList() { return { contains: c => this.className.split(/\s+/).includes(c), add(c) { if (!this.classList.contains(c)) this.className = (this.className + ' ' + c).trim() }, remove(c) { this.className = this.className.split(/\s+/).filter(x => x !== c).join(' ') } } },
    scrollIntoView() {},
    listeners: {}, addEventListener(k, f) { (this.listeners[k] ??= []).push(f) },
    closest(sel) { for (let n = this; n; n = n.parentNode) if (n.matches?.(sel)) return n; return null },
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
      if (s === '.chip.lifted, .chip.on') {
        const walk = el => {
          if (el.classList?.contains('chip') && (el.classList.contains('lifted') || el.classList.contains('on'))) return el
          for (const k of el.childNodes ?? []) { const got = walk(k); if (got) return got }
          return null
        }
        return walk(this)
      }
      const m = s.match(/^\[data-row-chip="([^"]+)"\]$/)
      const parts = s.split(' ')
      const need = parts.length === 2 && parts[1] === '[data-row-chip]' && parts[0].startsWith('.') ? parts[0].slice(1).split('.') : null
      const walk = el => {
        if (m && el.getAttribute('data-row-chip') === m[1]) return el
        if (need && 'data-row-chip' in el.attrs && need.every(c => el.parentNode?.classList?.contains(c))) return el
        for (const k of el.childNodes ?? []) { const got = walk(k); if (got) return got }
        return null
      }
      return walk(this)
    },
  }
  return n
}

globalThis.document = {
  body: node('body'), documentElement: {},
  querySelector: () => null, querySelectorAll: () => [],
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

test('real key handlers lift, move and drop the lifted chip while another part is chosen', () => {
  const key_root = node('div'), lane0 = node('div'), lane1 = node('div')
  const chip = (key, label, cls) => {
    const wrap = node('div'), button = node('button')
    wrap.className = cls
    button.setAttribute('data-row-chip', key)
    button.setAttribute('aria-label', label)
    wrap.append(button)
    return wrap
  }
  lane0.append(chip('project', 'Move Project, 1 of 1', 'chip on'), chip('title', 'Move Thread title, 1 of 2', 'chip'))
  key_root.append(lane0, lane1)
  const model = { lift: '', at: 'project', hand: '' }
  const listeners = {}
  globalThis.addEventListener = (k, f) => { (listeners[k] ??= []).push(f) }
  globalThis.location = { pathname: '/', hostname: 'localhost' }
  const app = { drawn: null, event(name, target, value) {
    const from = target?.getAttribute?.('data-row-chip') ?? ''
    if (name === 'rowspace') {
      if (model.lift === from) { model.lift = ''; model.at = from; model.hand = '' }
      else if (from !== '') { model.lift = from; model.at = from; model.hand = '1 see row chip' }
    } else if (name === 'key' && value === 'ArrowDown' && model.lift === 'title') {
      model.hand = '2 see row chip'
    } else return false
    const held = focus_held(key_root, document.activeElement)
    if (model.hand === '1 see row chip') {
      apply(key_root, [['a', [0, 1], 'class', 'chip lifted']])
    } else if (model.hand === '2 see row chip') {
      // The focused node is still there, but now stands for Project; a new node is the lifted title.
      apply(key_root, [
        ['a', [0, 1, 0], 'data-row-chip', 'project'],
        ['a', [0, 1, 0], 'aria-label', 'Move Project, 1 of 1'],
        ['a', [0, 1], 'class', 'chip on'],
        ['k', [0], [0, 1, ['div', { class: 'chip lifted' }, [['button', { 'data-row-chip': 'title', 'aria-label': 'Move Thread title, 1 of 2' }, []]]]]],
      ])
    }
    key_root.dataset.hand = model.hand
    focus_restored(key_root, held)
    app.drawn?.()
    return true
  }}
  globalThis.document.querySelector = s => key_root.querySelector(s)
  likes(key_root, app, () => {})
  listen(key_root, app)
  document.activeElement = lane0.childNodes[1].childNodes[0]
  const press = key => { for (const f of listeners.keydown ?? []) f({ key, target: document.activeElement, preventDefault() {} }) }
  press(' ')
  assert.equal(model.lift, 'title')
  press('ArrowDown')
  press(' ')
  assert.equal(model.lift, '', 'the second space should drop the title, not lift Project')
})
