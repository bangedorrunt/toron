import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { execFileSync } from 'node:child_process'

// Real wasm builds swapped over a played page, using the exact joined app.js that tools/dev.sh serves.
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'toron-swap-test-'))
execFileSync(process.execPath, ['tools/dev.js', 'web/app.js', 'tools/dev-swap.js', `${tmp}/app.js`])
const source = fs.readFileSync(`${tmp}/app.js`, 'utf8')
const fragment = fs.readFileSync('tools/dev-swap.js', 'utf8')
const wasm = fs.readFileSync(new URL('../app.wasm', import.meta.url))
const { open, swap, set: setLive, record, give, put, places, watch, realAsk, get: getLive, reset } = new Function(
  source.split('// ---- together')[0].replace(/^import .*$/gm, '').replace(/^export /gm, '')
  + '\nlet build = "", there = () => {}, gone = () => {}, says_so = () => {}'
  + '\nconst tell = why => { const at = document.querySelector(".off-line"); if (at) at.textContent = why }, broke = () => {}'
  + '\n' + fragment.replace('if (typeof document !== \'undefined\' && app) {', 'if (false) {')
  + '\nreturn { open, swap, set: (a, r) => { app = a; root = r }, get: () => app, record: swap_record, give: swap_give, put: swap_put, places: swap_places, watch: swap_watch, realAsk: ask, reset: () => { swap_tail.length = 0 } }'
)()

const node = () => ({
  nodeType: 1, childNodes: [], parentNode: null, dataset: {}, style: {}, className: '', attrs: {}, tagName: 'DIV', scrollHeight: 0, clientHeight: 0,
  classList: { contains: () => false, add() {}, remove() {}, toggle: () => false },
  matches: () => false, getAttribute(k) { return this.attrs[k] ?? null }, setAttribute(k, v) { this.attrs[k] = v }, removeAttribute(k) { delete this.attrs[k] },
  append(...xs) { for (const x of xs) { x.parentNode = this; this.childNodes.push(x) } },
  after(...xs) { const p = this.parentNode; if (!p) return; const i = p.childNodes.indexOf(this); p.childNodes.splice(i + 1, 0, ...xs); for (const x of xs) x.parentNode = p },
  insertBefore(x, at) { x.parentNode = this; const i = at ? this.childNodes.indexOf(at) : this.childNodes.length; this.childNodes.splice(i < 0 ? this.childNodes.length : i, 0, x) },
  replaceWith(...xs) { if (this.parentNode) { const i = this.parentNode.childNodes.indexOf(this); this.parentNode.childNodes.splice(i, 1, ...xs); for (const x of xs) x.parentNode = this.parentNode } },
  remove() { if (this.parentNode) this.parentNode.childNodes.splice(this.parentNode.childNodes.indexOf(this), 1) },
  listeners: {}, addEventListener(k, f) { (this.listeners[k] ??= []).push(f) }, dispatchEvent() { return true },
  contains(n) { for (let c = n; c; c = c.parentNode) if (c === this) return true; return false },
  matches(sel) { return sel === 'textarea, input' && ['TEXTAREA', 'INPUT'].includes(this.tagName) },
  focus() { document.activeElement = this }, setSelectionRange(s, e) { this.selectionStart = s; this.selectionEnd = e },
  querySelector(sel) {
    const all = [...document.body.childNodes, ...this.childNodes].flatMap(n => [n, ...(n.querySelectorAll?.('*') ?? [])])
    return sel === 'link[href*="app.css"]' ? globalThis.swap_link : all.find(n => sel === '.off-line' && n.className === 'off-line' || sel === '.veil, .menu, .dlg, .finder' && /veil|menu|dlg|finder/.test(n.className ?? '') || sel === '.page' && /(^| )page( |$)/.test(n.className ?? '') || sel === '.chat' && /(^| )chat( |$)/.test(n.className ?? '')) ?? null
  },
  querySelectorAll(sel) {
    const out = []
    const walk = n => { for (const c of n.childNodes ?? []) { if (c.nodeType === 1 && (sel === '*' || /^(textarea|input), (textarea|input)$/.test(sel) && ['TEXTAREA', 'INPUT'].includes(c.tagName) || /^\.[a-z-]+$/.test(sel) && (c.className ?? '').split(' ').includes(sel.slice(1)))) out.push(c); walk(c) } }
    walk(this); return out
  },
  get textContent() { return this._t ?? '' }, set textContent(v) { this._t = v },
  get innerHTML() { return this._h ?? '' }, set innerHTML(v) { this._h = v },
  get value() { return this._v ?? '' }, set value(v) { this._v = v },
})
const html = n => n.nodeType === 3 ? (n.data ?? '') : `<${n.tagName.toLowerCase()}>${n.childNodes.map(html).join('')}</${n.tagName.toLowerCase()}>`

const setup = () => {
  globalThis.swap_sends = []
  globalThis.swap_interval = null; globalThis.swap_reloads = 0
  globalThis.setInterval = fn => { globalThis.swap_interval = fn; return 0 }
  globalThis.swap_link = { attrs: {}, setAttribute(k, v) { this.attrs[k] = v } }
  globalThis.requestAnimationFrame = () => 0
  globalThis.addEventListener = () => {}
  globalThis.document = { hidden: false, activeElement: null, body: node(), addEventListener() {}, querySelector: sel => document.body.querySelector(sel), createElement: tag => { const el = node(); el.tagName = tag.toUpperCase(); return el }, createTextNode: t => ({ nodeType: 3, data: t, parentNode: null, replaceWith() {}, remove() {} }), documentElement: node() }
  Object.assign(globalThis, {
    ICONS: {}, move: { left() {}, calm: () => true }, moves: () => {},
    reads: () => {}, edge: () => {}, edits: () => {}, writes: () => {},
    laid: () => [], says: () => {}, likes: () => {}, had: () => {}, keeps: () => {},
    flow: () => {}, moment: () => '',
  })
  Object.defineProperty(globalThis, 'navigator', { value: { platform: '' }, configurable: true })
  globalThis.location = { pathname: '/', href: 'http://localhost/', hostname: 'localhost', reload: () => { globalThis.swap_reloads++ } }
  const store = {}
  globalThis.localStorage = { getItem: k => store[k] ?? null, setItem: (k, v) => { store[k] = String(v) }, removeItem: k => { delete store[k] } }
  globalThis.fetch = async url => { globalThis.swap_sends.push(String(url)); return { ok: true, status: 200, text: async () => '' } }
  reset()
}
const stubs = () => {
  Object.assign(globalThis, {
    moves: () => {}, says: () => {}, reads: () => {}, writes: () => {}, likes: () => {}, listen: () => {},
    follows: () => [], follow: () => {},
  })
  globalThis.swap_streams = []
}

const played = async (root, out = () => {}) => {
  let page = null
  page = await open(wasm, root, x => out(x, page), () => {})
  record(page, root)
  page.feed('0 {"name":"studio","projects":[{"id":1,"path":"/src/lantern","name":"lantern","stand":"Up"}],"machines":[],"marks":[],"guests":[],"version":"","build":"","now":0,"newer":{"tag":"","notes":"","looked":0,"step":"","why":"","was":""},"fetches":[],"signs":[]}')
  page.feed('1 @0')
  page.feed('1 {"by":"toron","at":1000,"world":{"seats":[{"name":"you","role":"You","model":"","at":"Idle","epoch":0,"crashes":0,"ear":false,"until":0,"why":"","words":"","crew":[],"panes":"","of":null,"runs":"","shown":"","born":"","stand":"","stood":false,"first":false,"away":false,"yours":false},{"name":"ada","role":"Captain","model":"claude:opus","at":"Off","epoch":0,"crashes":0,"ear":false,"until":0,"why":"","words":"","crew":[],"panes":"","of":null,"runs":"","shown":"","born":"","stand":"","stood":false,"first":false,"away":false,"yours":false}],"asks":[{"parent":null,"after":[],"to":1,"kind":{"Reply":{"choices":[],"there":0}},"text":"Hello","end":"Open","told":false,"heard":false,"nudges":0,"reds":0,"climbs":0,"held":false,"yours":false,"from":null,"letters":0,"below":0,"flying":false}],"programs":[],"routines":[],"recipes":[],"jobs":[],"decisions":{"read":"","cut":0,"why":"","all":[],"next":0,"shown":0,"turned":0,"fine":0,"weak":[]},"gating":[],"group":0,"halt":"","limits":{"nudges":3,"reds":3,"crashes":3,"pack":4}},"raised":[],"ended":[]}')
  page.draw()
  assert.equal(page.event('open', null, '#thread=1/0'), true)
  page.draw()
  page.streams = () => ['/1/0']
  return page
}

test('the same build swapped twenty times keeps the same page and sends each act once', async () => {
  setup(); stubs()
  const root = node(), body = document.body
  body.append(root)
  const first = await played(root), before = html(root), spot = first.spot()
  assert.ok(before.length > 100 && first.saved() !== '')
  const closed = [], seam = node(); seam.className = 'off-line'; body.append(seam)
  setLive(first, root)
  let current = root
  for (let i = 0; i < 20; i++) {
    const old = getLive(), close = old.close
    old.close = () => { closed.push(old); close() }
    await swap(wasm)
    assert.equal(seam.textContent, '', `swap ${i} failed`)
    current = body.childNodes.find(n => n.tagName === 'DIV' && n !== seam)
    assert.equal(html(current), before, `swap ${i} changed the page`)
    assert.equal(getLive().spot(), spot, `swap ${i} lost its place`)
    globalThis.swap_streams.push(getLive().streams())
    assert.equal(old.event('key', null, 'mod+k', 0), false)
    assert.equal(close(), false)
  }
  assert.equal(globalThis.swap_sends.length, 0)
  const box = current.querySelectorAll('textarea, input').find(n => n.tagName === 'TEXTAREA')
  box.value = 'hi'
  assert.equal(getLive().event('input', box, 'hi'), true)
  getLive().draw()
  const send = current.querySelectorAll('*').find(n => n.attrs?.['aria-label'] === 'Send')
  assert.equal(getLive().event('click', send), true)
  assert.ok(globalThis.swap_sends.length > 0, 'acts after a swap reach the daemon')
  assert.equal(globalThis.swap_streams.length, 20)
  assert.deepEqual([...new Set(globalThis.swap_streams.map(v => v.join()))], ['/1/0'])
  assert.equal(closed.length, 20)
})

test('a changed word in the build shows, and three broken builds leave a pressable page', async () => {
  setup(); stubs()
  const root = node(), body = document.body
  body.append(root)
  const first = await played(root), before = html(root)
  const seam = node(); seam.className = 'off-line'; body.append(seam)
  setLive(first, root)
  const liveRoot = () => body.childNodes.find(n => n.tagName === 'DIV' && n !== seam)
  const from = Buffer.from('Settled without you'), to = Buffer.from('Settled withouX you')
  const at = wasm.indexOf(from)
  assert.ok(at >= 0, 'the changed word is in the build')
  const changed = Buffer.from(wasm); to.copy(changed, at)
  await swap(changed)
  assert.equal(seam.textContent, '')
  assert.notEqual(html(liveRoot()), before)
  const still = html(liveRoot())
  seam.textContent = ''
  await swap(new Uint8Array([0, 1, 2]))
  assert.ok(seam.textContent.includes('did not take'))
  assert.equal(html(liveRoot()), still)
  const refusing = Object.assign({}, getLive(), { saved: () => '0 {not json' })
  setLive(refusing, liveRoot())
  seam.textContent = ''
  await swap(wasm)
  assert.ok(seam.textContent.includes('did not take'))
  assert.equal(html(liveRoot()), still)
  seam.textContent = ''
  await swap(trap_wasm())
  assert.ok(seam.textContent.includes('did not take'), `trap: ${seam.textContent}`)
  assert.equal(html(liveRoot()), still)
  assert.equal(getLive().event('key', null, 'mod+k', 0), true)
})

test('a swap carries the caret, the marked words and every scroll place', async () => {
  setup(); stubs()
  const root = node(), body = document.body
  body.append(root)
  const first = await played(root), seam = node(); seam.className = 'off-line'; body.append(seam)
  first.keep = all => localStorage.setItem('toron', JSON.stringify(all))
  setLive(first, root)
  const liveRoot = () => body.childNodes.find(n => n.tagName === 'DIV' && n !== seam)
  const chat = root.querySelectorAll('*').find(n => n.className?.includes('chat'))
  assert.ok(chat, root.querySelectorAll('*').map(n => n.className).filter(Boolean).join('|'))
  chat.scrollTop = 120
  const field = root.querySelectorAll('textarea, input')[0]
  assert.ok(field)
  field.value = 'half-written sentence'
  first.event('input', field, 'half-written sentence', 19)
  first.draw()
  const typed = root.querySelectorAll('textarea, input')[0]
  assert.equal(typed?.value, 'half-written sentence')
  typed.selectionStart = 4; typed.selectionEnd = 8
  document.activeElement = typed
  await swap(wasm)
  assert.equal(seam.textContent, '')
  const into = liveRoot()
  assert.equal(into.querySelectorAll('*').find(n => n.className === chat.className).scrollTop, 120)
  const field2 = into.querySelectorAll('textarea, input')[0]
  assert.equal(document.activeElement, field2)
  assert.deepEqual([field2.selectionStart, field2.selectionEnd], [4, 8])
  assert.equal(field2.value, 'half-written sentence')
})

test('a half-written composer draft survives a swap with no dialog open', async () => {
  setup(); stubs()
  const root = node(), body = document.body
  body.append(root)
  const first = await played(root), seam = node(); seam.className = 'off-line'; body.append(seam)
  setLive(first, root)
  const box = () => root.querySelectorAll('textarea, input').find(n => n.tagName === 'TEXTAREA')
  assert.ok(box())
  box().value = 'half-written sentence'
  assert.equal(first.event('input', box(), 'half-written sentence'), true)
  first.draw()
  assert.equal(box().value, 'half-written sentence')
  await swap(wasm)
  assert.equal(seam.textContent, '')
  const into = body.childNodes.find(n => n.tagName === 'DIV' && n !== seam)
  assert.equal(into.querySelectorAll('textarea, input').find(n => n.tagName === 'TEXTAREA')?.value, 'half-written sentence')
  assert.equal(globalThis.swap_sends.length, 0)
  // The new wasm must have seen the draft, so Send actually asks the daemon.
  const send = into.querySelectorAll('*').find(n => n.attrs?.['aria-label'] === 'Send')
  assert.ok(send, 'Send stands once the draft is known')
  assert.equal(getLive().event('click', send), true)
  assert.ok(globalThis.swap_sends.some(u => u.includes('p/1/tell')), 'the draft reached the daemon')
})

test('restoring places also opens details that were open', () => {
  setup()
  const old = node(), into = node()
  const oldDetails = Object.assign(node(), { tagName: 'DETAILS', className: 'd', open: true, attrs: { 'aria-label': 'More' } })
  const newDetails = Object.assign(node(), { tagName: 'DETAILS', className: 'd', open: false, attrs: { 'aria-label': 'More' } })
  old.append(oldDetails); into.append(newDetails)
  const oldField = Object.assign(node(), { tagName: 'TEXTAREA', attrs: { 'aria-label': 'Say' }, selectionStart: 3, selectionEnd: 7 })
  const newField = Object.assign(node(), { tagName: 'TEXTAREA', attrs: { 'aria-label': 'Say' } })
  old.append(oldField); into.append(newField)
  document.activeElement = oldField
  give({ holds: [[[0], 0, 0, true]], focus: { label: 'Say', nth: 0, start: 3, end: 7, dir: 'none' } }, into)
  assert.equal(newDetails.open, true)
  assert.equal(document.activeElement, newField)
  assert.deepEqual([newField.selectionStart, newField.selectionEnd], [3, 7])
})

test('duplicate-labelled fields keep their own words and focus', () => {
  setup()
  const old = node(), into = node()
  const mk = (r, value) => {
    const n = Object.assign(node(), { tagName: 'INPUT', attrs: { 'aria-label': 'Time' }, value })
    r.append(n); return n
  }
  const a = mk(old, '10:30'), b = mk(old, '14:00')
  const x = mk(into, ''), y = mk(into, '')
  setLive(null, old); document.activeElement = b
  const state = places()
  assert.deepEqual(state.words, [['Time', 0, '10:30'], ['Time', 1, '14:00']])
  assert.equal(state.focus.nth, 1)
  give(state, into); put(state, into, { event: () => true })
  assert.equal(document.activeElement, y)
  assert.deepEqual([x.value, y.value], ['10:30', '14:00'])
})

test('only the short tail is played, and acts sent to toron are never sent twice', async () => {
  setup(); stubs()
  const root = node(), body = document.body
  body.append(root)
  const first = await played(root, (x, page) => realAsk(page, x)), seam = node(); seam.className = 'off-line'; body.append(seam)
  setLive(first, root)
  const liveRoot = () => body.childNodes.find(n => n.tagName === 'DIV' && n !== seam)
  // Send a message and answer a question: both ask the fake daemon something.
  const field = root.querySelectorAll('textarea, input').find(n => n.tagName === 'TEXTAREA')
  assert.ok(field, 'composer has a textarea')
  field.value = 'a message'
  first.event('input', field, 'a message'); first.draw()
  const send = root.querySelectorAll('*').find(n => n.attrs?.['aria-label'] === 'Send')
  assert.ok(send, 'the composer has a Send button')
  first.event('click', send); first.draw()
  first.event('sends', null); first.draw()
  const asks = [...globalThis.swap_sends]
  assert.ok(asks.length >= 2, `expected acts, got ${asks.length}`)
  // Open a dialog and type in it, with drawings in between; only this short tail may be replayed.
  assert.equal(first.event('key', null, 'mod+k', 0), true)
  first.draw()
  const veilInput = root.querySelectorAll('input, textarea')[0]
  assert.ok(veilInput, 'dialog has an input: ' + html(root).slice(0, 400))
  veilInput.value = 'lim'
  first.event('input', veilInput, 'lim')
  first.draw()
  const before = html(root)
  await swap(wasm)
  assert.equal(seam.textContent, '', `swap failed: ${seam.textContent}`)
  assert.equal(html(liveRoot()), before)
  assert.equal(liveRoot().querySelectorAll('input, textarea').find(n => n.value === 'lim')?.value, 'lim')
  for (let i = 0; i < 10; i++) getLive().draw()
  for (const once of asks.filter(u => u.includes('once='))) assert.equal(globalThis.swap_sends.filter(u => u === once).length, 1, `act sent twice: ${once}`)
  assert.deepEqual(globalThis.swap_sends.slice(0, asks.length), asks)
})


test('a build whose first or second draw throws leaves the old page typing and fed', async () => {
  setup(); stubs()
  const root = node(), body = document.body
  body.append(root)
  const first = await played(root), seam = node(); seam.className = 'off-line'; body.append(seam)
  setLive(first, root)
  const before = html(root)
  const orig = WebAssembly.instantiate
  let calls = 0, failAt = 1
  Object.defineProperty(WebAssembly, 'instantiate', { configurable: true, value: async (...a) => {
    const r = await orig(...a)
    const change = r.instance.exports.page_change
    Object.defineProperty(r.instance.exports, 'page_change', { configurable: true, value: () => {
      if (++calls === failAt) throw new Error('drawing broke')
      return change()
    } })
    return r
  } })
  try {
    for (const at of [1, 2]) {
      calls = 0; failAt = at
      seam.textContent = ''
      await swap(wasm)
      assert.ok(seam.textContent.includes('did not take'), `draw ${at} failed the swap`)
      assert.equal(html(root), before, `draw ${at} left the page as it was`)
      assert.equal(getLive(), first, `draw ${at} left the old app live`)
      const box = root.querySelectorAll('textarea, input').find(n => n.tagName === 'TEXTAREA')
      box.value = 'still typing'
      assert.equal(first.event('input', box, 'still typing'), true)
      assert.equal(box.value, 'still typing', 'the old field still takes words')
      assert.ok(first.feed('1 @2'), `draw ${at} left the feed open`)
    }
  } finally { Object.defineProperty(WebAssembly, 'instantiate', { configurable: true, value: orig }) }
})

test('the new page is given the saved chat place once through app.back', async () => {
  setup(); stubs()
  const root = node(), body = document.body
  body.append(root)
  const first = await played(root), seam = node(); seam.className = 'off-line'; body.append(seam)
  const chat = Object.assign(node(), { className: 'chat scroll', scrollTop: 40 })
  root.append(chat)
  const query = root.querySelector
  root.querySelector = sel => sel === '.chat' ? chat : query(sel)
  setLive(first, root)
  await swap(wasm)
  const now = Object.assign(node(), { className: 'chat scroll', scrollTop: 0 })
  assert.equal(getLive().back(now), true, 'the place is restored once')
  assert.equal(now.scrollTop, 40)
  assert.equal(getLive().back(now), false, 'then it hands over to the page own back')
})

test('two scrollable boxes of one class and label keep their own scroll places', () => {
  setup()
  const old = node(), into = node()
  for (const tree of [old, into]) {
    const a = Object.assign(node(), { className: 'scroll', attrs: { 'aria-label': 'List' } })
    const b = Object.assign(node(), { className: 'scroll', attrs: { 'aria-label': 'List' } })
    tree.append(a, b)
  }
  old.childNodes[0].scrollTop = 40; old.childNodes[1].scrollTop = 300
  setLive(null, old)
  give(places(), into)
  assert.deepEqual(into.childNodes.map(n => n.scrollTop), [40, 300])
})

test('the polling loop swaps only the wasm when the wasm stamp changes, and reloads only on a js change', async () => {
  setup(); stubs()
  const root = node(), body = document.body
  body.append(root)
  const first = await played(root), seam = node(); seam.className = 'off-line'; body.append(seam)
  setLive(first, root)
  globalThis.swap_stamp = '1 1 1'; globalThis.swap_fetched = []
  globalThis.fetch = async url => {
    globalThis.swap_fetched.push(String(url))
    if (url === 'app.webmanifest') return { json: async () => ({ dev_stamp: globalThis.swap_stamp }) }
    if (url === 'app.wasm') return { ok: true, arrayBuffer: async () => wasm }
    if (url === 'app.css' || url === 'app.js') return { text: async () => 'body{}' }
    return { ok: true, status: 200, text: async () => '' }
  }
  watch()
  await globalThis.swap_interval()
  assert.deepEqual(globalThis.swap_fetched, ['app.webmanifest'])
  const before = html(root)
  globalThis.swap_stamp = '2 1 1'; globalThis.swap_fetched = []
  await globalThis.swap_interval()
  assert.deepEqual(globalThis.swap_fetched, ['app.webmanifest', 'app.wasm'])
  assert.equal(seam.textContent, '')
  assert.notEqual(body.childNodes.find(n => n.tagName === 'DIV' && n !== seam), root)
  assert.equal(globalThis.swap_reloads, 0)
  assert.equal(globalThis.swap_link.attrs.href, undefined)
  const live = body.childNodes.find(n => n.tagName === 'DIV' && n !== seam), after = html(live)
  globalThis.swap_stamp = '2 1 2'; globalThis.swap_fetched = []
  await globalThis.swap_interval()
  assert.deepEqual(globalThis.swap_fetched, ['app.webmanifest'])
  assert.equal(globalThis.swap_link.attrs.href, 'app.css?2')
  assert.equal(body.childNodes.find(n => n.tagName === 'DIV' && n !== seam), live)
  assert.equal(html(live), after)
  assert.equal(globalThis.swap_reloads, 0)
  globalThis.swap_stamp = '2 2 2'; globalThis.swap_fetched = []
  await globalThis.swap_interval()
  assert.deepEqual(globalThis.swap_fetched, ['app.webmanifest'])
  assert.equal(globalThis.swap_reloads, 1)
  assert.equal(body.childNodes.find(n => n.tagName === 'DIV' && n !== seam), live)
  assert.equal(html(live), after)
})

// The smallest wasm that opens and answers `recall`, but gives broken changes when drawn.
function trap_wasm() {
  const uleb = n => { const b = [n & 127]; n >>= 7; while (n) { b.push(128 | (n & 127)); n >>= 7 } return b }
  const sec = (id, body) => [id, ...uleb(body.length), ...body]
  const names = ['blood_alloc', 'blood_free', 'page_open', 'page_close', 'page_change', 'page_read', 'page_take', 'page_keep', 'page_streams', 'page_needs', 'page_over', 'page_recall', 'page_sight', 'page_clock', 'page_zone', 'page_feed', 'page_kept', 'page_made', 'page_from', 'page_event']
  const kind = n => n === 'page_read' ? [0x20, 1, 0x41, 0x7d, 0x3a, 0x00, 0x00, 0x41, 0, 0x0b] : [0x41, 1, 0x0b]
  const body = names.map(n => [...uleb(0), ...kind(n)])
  const exports = [['memory', 2, 0], ...names.map((n, i) => [n, 0, i])]
  return new Uint8Array([
    0, 97, 115, 109, 1, 0, 0, 0,
    ...sec(1, [1, 0x60, 5, 0x7f, 0x7f, 0x7f, 0x7f, 0x7f, 1, 0x7f]),
    ...sec(3, [...uleb(names.length), ...names.map(() => 0)]),
    ...sec(5, [1, 0, 1]),
    ...sec(7, [...uleb(exports.length), ...exports.flatMap(([n, k, i]) => [...uleb(n.length), ...[...n].map(c => c.charCodeAt(0)), k, ...uleb(i)])]),
    ...sec(10, [...uleb(body.length), ...body.flatMap(b => [...uleb(b.length), ...b])]),
  ])
}
