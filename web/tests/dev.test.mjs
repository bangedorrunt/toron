import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { execFileSync } from 'node:child_process'

// The dev-only hot swap lives in tools/, never in what toron app serves or what the Mac app ships.
const read = p => fs.readFileSync(new URL(p, import.meta.url), 'utf8')
const dir = p => fs.readdirSync(new URL(p, import.meta.url), { withFileTypes: true })

test('nothing of the dev swap is served, kept offline, or in the Mac app', () => {
  const files = [...read('../had.js').match(/const FILES = \[([^\]]+)\]/)[1].matchAll(/'([^']+)'/g)].map(m => m[1])
  const hub = read('../../daemon/hub.blood')
  const served = hub.match(/"index\.html" => "text\/html; charset=utf-8"\n\s*"([\s\S]*?)" => "text\/javascript; charset=utf-8"/)[1]
  for (const word of ['dev-swap', 'dev.js', 'dev.sh', 'toronDev', 'toronSwap', 'swap_places', 'swap_wasm', 'no-store', 'dev_stamp']) {
    assert.equal(files.some(f => f.includes(word)), false, `${word} in FILES`)
    assert.equal(served.includes(word), false, `${word} in what toron app serves`)
    assert.equal(hub.includes(word), false, `${word} in the daemon`)
    assert.equal(read('../index.html').includes(word), false, `${word} in index.html`)
    assert.equal(read('../app.js').includes(word), false, `${word} in web/app.js`)
    for (const one of dir('../../desk')) if (one.name.endsWith('.blood')) assert.equal(read('../../desk/' + one.name).includes(word), false, `${word} in desk/${one.name}`)
  }
  assert.equal(read('../../tools/dev.sh').includes('dev-swap.js'), true)
  assert.equal(read('../../tools/dev.sh').includes('mktemp -d'), true)
  assert.equal(read('../../tools/dev.sh').includes('web/*.js'), true)
})

test('the join puts the few hooks into its own copy of app.js and fails loudly on a changed base', () => {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'toron-dev-'))
  try {
    const out = path.join(tmp, 'app.js'), manifest = path.join(tmp, 'app.webmanifest')
    const join = () => execFileSync(process.execPath, ['tools/dev.js', 'web/app.js', 'tools/dev-swap.js', out, manifest, '1 2 3'], { cwd: new URL('../../', import.meta.url).pathname, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] })
    join()
    assert.throws(() => execFileSync(process.execPath, ['tools/dev.js', out, 'tools/dev-swap.js', path.join(tmp, 'again.js'), manifest, '1 2 3'], { cwd: new URL('../../', import.meta.url).pathname, stdio: ['ignore', 'pipe', 'pipe'] }), /dev join: expected one/)
    const got = fs.readFileSync(out, 'utf8')
    assert.equal(got.includes('toronSwap'), true)
    assert.equal(got.includes('async function follow(tell, there, gone)'), true)
    assert.equal(got.includes('function follows()'), true)
    assert.equal(got.includes('let app = null'), true)
    assert.equal(got.includes('page_close(app)'), true)
    assert.equal(got.indexOf('swap_watch()') < got.lastIndexOf('}'), true, 'the swap sits inside the page block')
    assert.equal(JSON.parse(fs.readFileSync(manifest, 'utf8')).dev_stamp, '1 2 3')
  } finally { fs.rmSync(tmp, { recursive: true, force: true }) }
})

test('the joined app.js starts in a browser and swaps once', async () => {
  const wasm = fs.readFileSync(new URL('../app.wasm', import.meta.url))
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'toron-dev-start-'))
  // Everything the page starts is held here and let go at the end, or its follower of the feed keeps node waiting.
  const timers = [], open = [], realTimeout = globalThis.setTimeout, realClear = globalThis.clearTimeout
  let over = false
  const stays = signal => new Promise(done => { const end = () => done({ done: true }); open.push(end); signal?.addEventListener('abort', end) })
  try {
    execFileSync(process.execPath, ['tools/dev.js', 'web/app.js', 'tools/dev-swap.js', `${tmp}/app.js`], { cwd: new URL('../../', import.meta.url).pathname })
    const joined = fs.readFileSync(`${tmp}/app.js`, 'utf8').replace(/^import .*$/gm, '').replace(/^export /gm, '')
    const node = () => ({
      nodeType: 1, childNodes: [], parentNode: null, dataset: {}, style: {}, className: '', attrs: {}, tagName: 'DIV', scrollHeight: 0, clientHeight: 0,
      classList: { contains: () => false, add() {}, remove() {}, toggle: () => false },
      matches: () => false, getAttribute(k) { return this.attrs[k] ?? null }, setAttribute(k, v) { this.attrs[k] = v }, removeAttribute(k) { delete this.attrs[k] },
      append(...xs) { for (const x of xs) { x.parentNode = this; this.childNodes.push(x) } },
      appendChild(x) { this.append(x); return x },
      after(...xs) { const p = this.parentNode; if (!p) return; const i = p.childNodes.indexOf(this); p.childNodes.splice(i + 1, 0, ...xs); for (const x of xs) x.parentNode = p },
      insertBefore(x, at) { x.parentNode = this; const i = at ? this.childNodes.indexOf(at) : this.childNodes.length; this.childNodes.splice(i < 0 ? this.childNodes.length : i, 0, x) },
      replaceWith(...xs) { if (this.parentNode) { const i = this.parentNode.childNodes.indexOf(this); this.parentNode.childNodes.splice(i, 1, ...xs); for (const x of xs) x.parentNode = this.parentNode } },
      remove() { if (this.parentNode) this.parentNode.childNodes.splice(this.parentNode.childNodes.indexOf(this), 1) },
      addEventListener() {}, contains: () => false, focus() {}, setSelectionRange() {},
      querySelector(sel) { if (sel !== '.chat') return null; const walk = n => { for (const c of n?.childNodes ?? []) { if (c.className?.includes?.('chat')) return c; const got = walk(c); if (got) return got } }; return walk(this) },
      querySelectorAll: () => [],
      get textContent() { return this._t ?? '' }, set textContent(v) { this._t = v },
      get innerHTML() { return this._h ?? '' }, set innerHTML(v) { this._h = v },
      get value() { return this._v ?? '' }, set value(v) { this._v = v },
    })
    const doc = Object.assign(node(), { body: null, activeElement: null, hidden: false, title: '' })
    doc.body = Object.assign(node(), { dataset: {} })
    const store = {}
    Object.assign(globalThis, {
      ICONS: {}, move: { left() {}, calm: () => true }, moves: () => {}, reads: () => {}, edge: () => {}, edits: () => {}, writes: () => {},
      laid: () => [], says: () => {}, likes: () => {}, had: () => {}, keeps: () => {}, document: doc,
      addEventListener() {}, requestAnimationFrame: () => 0, setInterval: () => 0, setTimeout: (f, ms) => { if (over) return 0; const t = realTimeout(f, ms); timers.push(t); return t }, clearTimeout: realClear,
      location: { pathname: '/', href: 'http://localhost/', hostname: 'localhost', hash: '' },
      history: { replaceState() {} }, localStorage: { getItem: k => store[k] ?? null, setItem: (k, v) => { store[k] = String(v) }, removeItem: k => { delete store[k] } },
      fetch: async (_, { signal } = {}) => ({ ok: true, status: 200, arrayBuffer: async () => wasm, text: async () => '', json: async () => ({}), headers: { get: () => null }, body: { pipeThrough: () => ({ getReader: () => ({ read: () => stays(signal) }) }) } }),
    })
    Object.defineProperty(globalThis, 'navigator', { value: { platform: '' }, configurable: true })
    doc.createElement = tag => Object.assign(node(), { tagName: tag.toUpperCase() })
    doc.createTextNode = t => ({ nodeType: 3, data: t, parentNode: null, replaceWith() {}, remove() {} })
    doc.querySelector = sel => { if (sel === '.off-line') return doc.body.childNodes.find(n => n.className === 'off-line') ?? null; if (sel === '.chat') { const walk = n => { for (const c of n?.childNodes ?? []) { if (c.className?.includes?.('chat')) return c; const got = walk(c); if (got) return got } }; return walk(doc.body) }; return null }
    await new Function(`return (async () => { 'use strict'; ${joined} })()`)()
    assert.equal(typeof globalThis.toronSwap, 'function', 'the joined page started and installed the swap')
    assert.ok(doc.body.childNodes.length >= 2, 'the page drew its root and status line')
    await globalThis.toronSwap(wasm)
    assert.equal(typeof globalThis.toronSwap, 'function', 'the new page is live')
    assert.equal(doc.querySelector('.off-line').textContent, '', 'the swap did not fail')
  } finally {
    over = true; timers.forEach(realClear); for (const end of open) end()
    fs.rmSync(tmp, { recursive: true, force: true }); delete globalThis.toronSwap
  }
})
