import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'

const source = fs.readFileSync(new URL('../app.js', import.meta.url), 'utf8')
const { open, listen } = new Function(source.split('// ---- together')[0].replace(/^import .*$/gm, '').replace(/^export /gm, '') + '\nreturn { open, listen }')()
const state = JSON.stringify({ name: 'studio', projects: [{ id: 1, path: '/src/lantern', name: 'lantern', stand: 'Up' }], machines: [], marks: [], guests: [], version: '', build: '', now: 0, newer: { tag: '', notes: '', looked: 0, was: '' } })
const snap = '{"by":"toron","at":1000,"world":{"seats":[{"name":"you","role":"You","model":"","at":"Idle","epoch":0,"crashes":0,"ear":false,"until":0,"why":"","words":"","crew":[],"panes":"","of":null,"runs":"","shown":"","born":"","stand":"","stood":false,"first":false,"away":false,"yours":false},{"name":"ada","role":"Captain","model":"claude:opus","at":"Off","epoch":0,"crashes":0,"ear":false,"until":0,"why":"","words":"","crew":[],"panes":"","of":null,"runs":"","shown":"","born":"","stand":"","stood":false,"first":false,"away":false,"yours":false}],"asks":[{"parent":null,"after":[],"to":1,"kind":{"Reply":{"choices":[],"there":0}},"text":"Hello","end":"Open","told":false,"heard":false,"nudges":0,"reds":0,"climbs":0,"held":false,"yours":false,"from":null,"letters":0,"below":0,"flying":false}],"programs":[],"routines":[],"recipes":[],"jobs":[],"decisions":{},"gating":[],"group":0,"halt":"","limits":{}},"raised":[],"ended":[]}'

test('a fast key draws the field before it changes it', async () => {
  globalThis.requestAnimationFrame = () => 0
  globalThis.addEventListener = () => {}
  Object.assign(globalThis, { laid: () => [], flow: () => {}, moment: () => "", ICONS: {}, move: { left() {}, calm: () => true }, read: () => {}, said: () => {}, likes: () => {}, had: () => {}, keeps: () => {}, writes: () => {}, edge: () => {}, edits: () => {} })
  globalThis.setTimeout = () => 0
  const root = {
    dataset: {}, tagName: 'DIV', nodeType: 1, className: '', attrs: {}, style: {}, childNodes: [], parentNode: null, listeners: {},
    classList: { contains: () => false }, matches: () => false, contains(n) { for (let x = n; x; x = x.parentNode) if (x === root) return true; return false }, addEventListener(k, f) { (this.listeners[k] ??= []).push(f) },
    getAttribute(k) { return this.attrs[k] ?? null }, setAttribute(k, v) { this.attrs[k] = v }, removeAttribute(k) { delete this.attrs[k] },
    querySelector: () => null, querySelectorAll(sel) { const all = []; const walk = n => { if (n.tagName && sel.includes(n.tagName.toLowerCase())) all.push(n); for (const k of n.childNodes ?? []) walk(k) }; walk(this); return all }, append() {},
    insertBefore(x, at) { x.parentNode = this; const i = at ? this.childNodes.indexOf(at) : this.childNodes.length; this.childNodes.splice(i < 0 ? this.childNodes.length : i, 0, x) },
    replaceWith(...xs) { if (this.parentNode) { const i = this.parentNode.childNodes.indexOf(this); this.parentNode.childNodes.splice(i, 1, ...xs); for (const x of xs) x.parentNode = this.parentNode } },
    remove() { if (this.parentNode) this.parentNode.childNodes.splice(this.parentNode.childNodes.indexOf(this), 1) },
  }
  const node = () => ({
    nodeType: 1, childNodes: [], parentNode: null, dataset: {}, style: {}, className: '', attrs: {}, tagName: 'DIV', listeners: {},
    classList: { contains: () => false, add() {}, remove() {}, toggle: () => false }, matches(sel) { return sel.includes(this.tagName.toLowerCase()) },
    getAttribute(k) { return this.attrs[k] ?? null }, setAttribute(k, v) { this.attrs[k] = v }, removeAttribute(k) { delete this.attrs[k] },
    append(...xs) { for (const x of xs) { x.parentNode = this; this.childNodes.push(x) } },
    insertBefore(x, at) { x.parentNode = this; const i = at ? this.childNodes.indexOf(at) : this.childNodes.length; this.childNodes.splice(i < 0 ? this.childNodes.length : i, 0, x) },
    replaceWith(...xs) { if (this.parentNode) { const i = this.parentNode.childNodes.indexOf(this); this.parentNode.childNodes.splice(i, 1, ...xs); for (const x of xs) x.parentNode = this.parentNode } },
    remove() { if (this.parentNode) this.parentNode.childNodes.splice(this.parentNode.childNodes.indexOf(this), 1) },
    addEventListener(k, f) { (this.listeners[k] ??= []).push(f) }, contains: () => false, focus() {}, querySelector: () => null, querySelectorAll: () => [],
    setSelectionRange(a, b, dir = 'none') { this.selectionStart = a; this.selectionEnd = b; this.selectionDirection = dir },
    get textContent() { return this._t ?? '' }, set textContent(v) { this._t = v },
    get innerHTML() { return this._h ?? '' }, set innerHTML(v) { this._h = v },
    get value() { return this._v ?? '' }, set value(v) { this._v = v },
  })
  globalThis.document = { hidden: false, activeElement: null, body: node(), addEventListener() {}, createElement: tag => { const el = node(); el.tagName = tag.toUpperCase(); return el }, createTextNode: t => ({ nodeType: 3, data: t, parentNode: null, replaceWith() {}, remove() {} }), documentElement: node() }
  Object.defineProperty(globalThis, 'navigator', { value: { platform: '' }, configurable: true })
  globalThis.location = { pathname: '/', href: 'http://localhost/', hostname: 'localhost' }
  globalThis.localStorage = { getItem: () => null, setItem() {}, removeItem() {} }
  const wasm = fs.readFileSync(new URL('../app.wasm', import.meta.url))
  const wishes = []
  const page = await open(wasm, root, w => wishes.push(w), () => {})
  page.feed('0 ' + state)
  page.feed('1 @0')
  page.feed('1 ' + snap)
  page.event('open', null, '#thread=1/0')
  page.draw()
  // The answer already names the diagrams skill.
  const box = () => { const all = []; const walk = n => { if (n.tagName === 'TEXTAREA') all.push(n); for (const k of n.childNodes ?? []) walk(k) }; walk(root); return all[0] }
  page.event('files', box(), '')
  const code = wishes.findLast(w => w.path.endsWith('/code'))
  page.reply(code.id, true, 0, '.claude/skills/diagrams/SKILL.md\n')
  page.draw()
  globalThis.document.activeElement = box()
  listen(root, page)
  const input = root.listeners.input[0], beforeinput = root.listeners.beforeinput?.[0]
  const type = ch => {
    const f = box()
    if (beforeinput) beforeinput({ target: f, data: ch })
    const at = f.selectionStart ?? f.value.length
    f.value = f.value.slice(0, at) + ch + f.value.slice(at)
    f.selectionStart = f.selectionEnd = at + 1
    input({ target: f, data: ch })
  }
  for (const ch of 'Please :diagrams ') type(ch)
  // No draw() between the space and the next letter, as in a real browser.
  type('n')
  page.draw()
  assert.equal(box().value, 'Please Use the skill diagrams. n')
  // The same in the middle of words: caret stands right after the replacement before the next key.
  box().setSelectionRange(7, 7)
  const type_at = ch => {
    const f = box()
    if (beforeinput) beforeinput({ target: f, data: ch })
    const at = f.selectionStart
    if (ch === 'x') assert.equal(at, 31, 'caret before x: ' + f.value + ' at ' + at + ' call=' + JSON.stringify(globalThis.__caret_call))
    f.value = f.value.slice(0, at) + ch + f.value.slice(at)
    f.selectionStart = f.selectionEnd = at + 1
    input({ target: f, data: ch })
  }
  for (const ch of ':diagrams x') type_at(ch)
  assert.equal(box().value, 'Please Use the skill diagrams. xUse the skill diagrams. n')
  // A plain draw never touches a selection or its direction.
  const f = box()
  f.setSelectionRange(3, 8, 'backward')
  let sets = 0
  const set_range = f.setSelectionRange
  f.setSelectionRange = (...a) => { sets++; return set_range.apply(f, a) }
  page.clock()
  assert.equal(sets, 0)
  assert.equal(f.selectionDirection, 'backward')
  // While composing (Japanese, accents), beforeinput does not draw into the field.
  root.listeners.compositionstart[0]({})
  page.clock()
  root.listeners.beforeinput[0]({ target: f, data: 'x', isComposing: true })
  assert.equal(sets, 0)
  root.listeners.compositionend[0]({})
})
