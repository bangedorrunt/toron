import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'

// Every `e.page_…` the page calls must be tried here, so a new export or a wrong argument list is heard at once.
const source = fs.readFileSync(new URL('../app.js', import.meta.url), 'utf8')
const { open } = new Function(source.split('// ---- together')[0].replace(/^import .*$/gm, '').replace(/^export /gm, '') + '\nreturn { open }')()
const named = new Set([...source.matchAll(/\be\.(page_[a-z_]+)\b/g)].map(m => m[1]))
for (const [, one] of source.matchAll(/\btell\('([a-z_]+)'/g)) named.add('page_' + one)

const covered = new Set([
  'page_open', 'page_clock', 'page_sight', 'page_zone', 'page_take', 'page_keep', 'page_read',
  'page_change', 'page_streams', 'page_needs', 'page_over', 'page_ended',
  'page_feed', 'page_made', 'page_recall', 'page_hear', 'page_polled', 'page_beside', 'page_kept', 'page_from',
  'page_saved', 'page_spot', 'page_polls', 'page_call', 'page_copies', 'page_reply',
  'page_known', 'page_written', 'page_table', 'page_called', 'page_writes', 'page_event',
])

test('the built app answers every call the page makes of it', async () => {
  assert.deepEqual([...named].filter(n => !covered.has(n)).sort(), [])
  const node = () => ({
    nodeType: 1, childNodes: [], parentNode: null, dataset: {}, style: {}, className: '',
    classList: { contains: () => false, add() {}, remove() {}, toggle: () => false },
    matches: () => false, getAttribute: () => null, setAttribute() {}, removeAttribute() {},
    append(...xs) { for (const x of xs) { x.parentNode = this; this.childNodes.push(x) } },
    insertBefore(x, at) { x.parentNode = this; const i = at ? this.childNodes.indexOf(at) : this.childNodes.length; this.childNodes.splice(i < 0 ? this.childNodes.length : i, 0, x) },
    replaceWith(...xs) { if (this.parentNode) { const i = this.parentNode.childNodes.indexOf(this); this.parentNode.childNodes.splice(i, 1, ...xs); for (const x of xs) x.parentNode = this.parentNode } },
    remove() { if (this.parentNode) this.parentNode.childNodes.splice(this.parentNode.childNodes.indexOf(this), 1) },
    addEventListener() {}, contains: () => false, focus() {}, querySelector: () => null, querySelectorAll: () => [],
    get textContent() { return this._t ?? '' }, set textContent(v) { this._t = v },
    get innerHTML() { return this._h ?? '' }, set innerHTML(v) { this._h = v },
    get value() { return this._v ?? '' }, set value(v) { this._v = v },
  })
  const root = node()
  globalThis.requestAnimationFrame = () => 0
  globalThis.document = { hidden: false, activeElement: null, body: node(), addEventListener() {}, createElement: node, createTextNode: t => ({ nodeType: 3, data: t, parentNode: null, replaceWith() {}, remove() {} }), documentElement: node() }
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
  const built = fs.statSync(new URL('../app.wasm', import.meta.url)).mtimeMs
  const newer = []
  const newer_files = dir => { for (const one of fs.readdirSync(dir, { withFileTypes: true })) {
    const at = dir + '/' + one.name
    if (one.isDirectory()) newer_files(at)
    else if (one.name.endsWith('.blood') && fs.statSync(at).mtimeMs > built) newer.push(at)
  } }
  for (const dir of ['app', 'core', 'flow']) newer_files(new URL('../../' + dir, import.meta.url).pathname)
  assert.equal(newer.length, 0, 'build it first (tools/build.sh): ' + newer.join(', '))
  let broke = null
  const page = await open(wasm, root, () => {}, why => { broke = why })
  assert.equal(broke, null)
  assert.equal(page.event('key', null, 'mod+k', 0), true)
  page.draw()
  const classes = []
  const walk = n => { if (n.className) classes.push(...n.className.split(' ')); for (const k of n.childNodes ?? []) walk(k) }
  walk(root)
  assert.equal(classes.includes('veil'), true)
  page.draw()
  page.clock()
  page.feed('')
  page.made('{}')
  page.recall('{}')
  page.hear('', '')
  page.polled('', '')
  page.beside('')
  page.kept('')
  page.from('{}')
  page.saved()
  page.spot()
  page.polls()
  page.call()
  page.reply(0, true, 0, '')
  page.known('#thread=1/0')
  page.written('<b>hi</b>')
  page.table('<table><tr><td>a</td></tr></table>', 'copy')
  page.called('#thread=1/0')
  page.writes('hi', 0, 2, 'on')
  assert.equal(page.event('key', null, 'mod+k', 3), true)
  assert.equal(broke, null)
})
