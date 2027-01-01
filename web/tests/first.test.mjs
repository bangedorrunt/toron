import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'

// The smallest guard for a broken wasm page: first answer, one press with a word, page drawn again.
const source = fs.readFileSync(new URL('../app.js', import.meta.url), 'utf8')
const { open } = new Function(source.split('// ---- together')[0].replace(/^import .*$/gm, '').replace(/^export /gm, '') + '\nreturn { open }')()

test('the first answer and one press draw the page again without trapping', async () => {
  const node = () => ({
    nodeType: 1, childNodes: [], parentNode: null, dataset: {}, style: {}, className: '', attrs: {}, tagName: 'DIV',
    classList: { contains: () => false, add() {}, remove() {}, toggle: () => false },
    matches: () => false, getAttribute(k) { return this.attrs[k] ?? null }, setAttribute(k, v) { this.attrs[k] = v }, removeAttribute(k) { delete this.attrs[k] },
    append(...xs) { for (const x of xs) { x.parentNode = this; this.childNodes.push(x) } },
    insertBefore(x, at) { x.parentNode = this; const i = at ? this.childNodes.indexOf(at) : this.childNodes.length; this.childNodes.splice(i < 0 ? this.childNodes.length : i, 0, x) },
    replaceWith(...xs) { if (this.parentNode) { const i = this.parentNode.childNodes.indexOf(this); this.parentNode.childNodes.splice(i, 1, ...xs); for (const x of xs) x.parentNode = this.parentNode } },
    remove() { if (this.parentNode) this.parentNode.childNodes.splice(this.parentNode.childNodes.indexOf(this), 1) },
    listeners: {}, addEventListener(k, f) { (this.listeners[k] ??= []).push(f) }, contains: () => false, focus() {}, querySelector: () => null, querySelectorAll: () => [],
    get textContent() { return this._t ?? '' }, set textContent(v) { this._t = v },
    get innerHTML() { return this._h ?? '' }, set innerHTML(v) { this._h = v },
    get value() { return this._v ?? '' }, set value(v) { this._v = v },
  })
  const root = node(), drawn = []
  globalThis.requestAnimationFrame = () => 0
  globalThis.addEventListener = () => {}
  globalThis.document = { hidden: false, activeElement: null, body: node(), addEventListener() {}, createElement: tag => { const el = node(); el.tagName = tag.toUpperCase(); return el }, createTextNode: t => ({ nodeType: 3, data: t, parentNode: null, replaceWith() {}, remove() {} }), documentElement: node() }
  Object.assign(globalThis, {
    ICONS: {}, move: { left() {}, calm: () => true }, moves: {},
    reads: () => {}, edge: () => {}, edits: () => {}, writes: () => {},
    laid: () => [], says: () => {}, likes: () => {}, had: () => {}, keeps: () => {},
    flow: () => {}, moment: () => '',
  })
  Object.defineProperty(globalThis, 'navigator', { value: { platform: '' }, configurable: true })
  globalThis.location = { pathname: '/', href: 'http://localhost/', hostname: 'localhost' }
  globalThis.localStorage = { getItem: () => null, setItem() {}, removeItem() {} }
  const wasm = fs.readFileSync(new URL('../app.wasm', import.meta.url))
  let broke = null
  const page = await open(wasm, root, c => drawn.push(c), why => { broke = why })
  assert.equal(broke, null)
  page.feed('0 {"name":"studio","projects":[{"id":1,"path":"/src/lantern","name":"lantern","stand":"Up"}],"machines":[],"marks":[],"guests":[],"version":"","build":"","now":0,"newer":{"tag":"","notes":"","looked":0,"step":"","why":"","was":""},"fetches":[],"signs":[]}')
  page.feed('1 @0')
  page.feed('1 {"by":"toron","at":1000,"world":{"seats":[{"name":"you","role":"You","model":"","at":"Idle","epoch":0,"crashes":0,"ear":false,"until":0,"why":"","words":"","crew":[],"panes":"","of":null,"runs":"","shown":"","born":"","stand":"","stood":false,"first":false,"away":false,"yours":false},{"name":"ada","role":"Captain","model":"claude:opus","at":"Off","epoch":0,"crashes":0,"ear":false,"until":0,"why":"","words":"","crew":[],"panes":"","of":null,"runs":"","shown":"","born":"","stand":"","stood":false,"first":false,"away":false,"yours":false}],"asks":[{"parent":null,"after":[],"to":1,"kind":{"Reply":{"choices":[],"there":0}},"text":"Hello","end":"Open","told":false,"heard":false,"nudges":0,"reds":0,"climbs":0,"held":false,"yours":false,"from":null,"letters":0,"below":0,"flying":false}],"programs":[],"routines":[],"recipes":[],"jobs":[],"decisions":{"read":"","cut":0,"why":"","all":[],"next":0,"shown":0,"turned":0,"fine":0,"weak":[]},"gating":[],"group":0,"halt":"","limits":{"nudges":3,"reds":3,"crashes":3,"pack":4}},"raised":[],"ended":[]}')
  page.draw()
  assert.equal(broke, null)
  assert.equal(page.event('open', null, '#thread=1/0'), true)
  page.draw()
  assert.equal(page.event('key', null, 'mod+k', 0), true)
  page.draw()
  assert.equal(broke, null)
  assert.ok(drawn.length > 0 && root.childNodes.length > 0)
})
