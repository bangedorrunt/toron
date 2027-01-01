import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'

// Every `e.page_…` the page calls must be tried here, so a new export or a wrong argument list is heard at once.
const source = fs.readFileSync(new URL('../app.js', import.meta.url), 'utf8')
const { open, listen } = new Function(source.split('// ---- together')[0].replace(/^import .*$/gm, '').replace(/^export /gm, '') + '\nreturn { open, listen }')()
const named = new Set([...source.matchAll(/\be\.(page_[a-z_]+)\b/g)].map(m => m[1]))
for (const [, one] of source.matchAll(/\btell\('([a-z_]+)'/g)) named.add('page_' + one)

const covered = new Set([
  'page_open', 'page_close', 'page_clock', 'page_sight', 'page_zone', 'page_take', 'page_keep', 'page_read',
  'page_change', 'page_streams', 'page_needs', 'page_over', 'page_ended',
  'page_feed', 'page_made', 'page_recall', 'page_hear', 'page_polled', 'page_beside', 'page_kept', 'page_from',
  'page_saved', 'page_spot', 'page_polls', 'page_call', 'page_copies', 'page_reply',
  'page_known', 'page_written', 'page_table', 'page_called', 'page_writes', 'page_event',
])

test('the built app answers every call the page makes of it', async () => {
  assert.deepEqual([...named].filter(n => !covered.has(n)).sort(), [])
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
  const root = node()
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
  const built = fs.statSync(new URL('../app.wasm', import.meta.url)).mtimeMs
  const newer = []
  const newer_files = dir => { for (const one of fs.readdirSync(dir, { withFileTypes: true })) {
    const at = dir + '/' + one.name
    if (one.isDirectory()) newer_files(at)
    else if (one.name.endsWith('.blood') && !one.name.endsWith('_tests.blood') && fs.statSync(at).mtimeMs > built) newer.push(at)
  } }
  for (const dir of ['app', 'core', 'flow']) newer_files(new URL('../../' + dir, import.meta.url).pathname)
  assert.equal(newer.length, 0, 'build it first (tools/build.sh): ' + newer.join(', '))
  let broke = null
  const wishes = []
  const page = await open(wasm, root, w => wishes.push(w), why => { broke = why })
  assert.equal(broke, null)
  page.feed('0 ' + "{\"name\":\"studio\",\"projects\":[{\"id\":1,\"path\":\"/src/lantern\",\"name\":\"lantern\",\"stand\":\"Up\"}],\"machines\":[],\"marks\":[],\"guests\":[],\"version\":\"\",\"build\":\"\",\"now\":0,\"newer\":{\"tag\":\"\",\"notes\":\"\",\"looked\":0,\"step\":\"\",\"why\":\"\",\"was\":\"\"},\"fetches\":[],\"signs\":[]}")
  page.feed('1 @0')
  page.feed('1 ' + "{\"by\":\"toron\",\"at\":1000,\"world\":{\"seats\":[{\"name\":\"you\",\"role\":\"You\",\"model\":\"\",\"at\":\"Idle\",\"epoch\":0,\"crashes\":0,\"ear\":false,\"until\":0,\"why\":\"\",\"words\":\"\",\"crew\":[],\"panes\":\"\",\"of\":null,\"runs\":\"\",\"shown\":\"\",\"born\":\"\",\"stand\":\"\",\"stood\":false,\"first\":false,\"away\":false,\"yours\":false},{\"name\":\"ada\",\"role\":\"Captain\",\"model\":\"claude:opus\",\"at\":\"Off\",\"epoch\":0,\"crashes\":0,\"ear\":false,\"until\":0,\"why\":\"\",\"words\":\"\",\"crew\":[],\"panes\":\"\",\"of\":null,\"runs\":\"\",\"shown\":\"\",\"born\":\"\",\"stand\":\"\",\"stood\":false,\"first\":false,\"away\":false,\"yours\":false}],\"asks\":[{\"parent\":null,\"after\":[],\"to\":1,\"kind\":{\"Reply\":{\"choices\":[],\"there\":0}},\"text\":\"Hello\",\"end\":\"Open\",\"told\":false,\"heard\":false,\"nudges\":0,\"reds\":0,\"climbs\":0,\"held\":false,\"yours\":false,\"from\":null,\"letters\":0,\"below\":0,\"flying\":false}],\"programs\":[],\"routines\":[],\"recipes\":[],\"jobs\":[],\"decisions\":{\"read\":\"\",\"cut\":0,\"why\":\"\",\"all\":[],\"next\":0,\"shown\":0,\"turned\":0,\"fine\":0,\"weak\":[]},\"gating\":[],\"group\":0,\"halt\":\"\",\"limits\":{\"nudges\":3,\"reds\":3,\"crashes\":3,\"pack\":4}},\"raised\":[],\"ended\":[]}")
  assert.equal(page.event('open', null, '#thread=1/0'), true)
  page.draw()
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
  // The message box itself hears dollar and skill: ths finder opens, and :name becomes skill words.
  const find = () => { const all = []; const walk = n => { if (n.tagName === 'INPUT' && n.attrs['aria-label'] === 'Name a skill or a command') all.push(n); for (const k of n.childNodes ?? []) walk(k) }; walk(root); return all[0] }
  const box = () => { const all = []; const walk = n => { if (n.tagName === 'TEXTAREA') all.push(n); for (const k of n.childNodes ?? []) walk(k) }; walk(root); return all[0] }
  const field = box()
  const tags = []; const allw = n => { tags.push(n.tagName + ':' + (n.className || '')); for (const k of n.childNodes ?? []) allw(k) }; allw(root)
  assert.ok(field, tags.slice(0, 60).join(' | '))
  assert.equal(page.event('dollar', field, 'd', 2), true)
  page.draw()
  assert.equal(find()?.value, 'd')
  // Answer the files wish with a skill, then :name is taken as its words.
  const ask = wishes.findLast(w => w.path.endsWith('/code'))
  assert.ok(ask, JSON.stringify(wishes))
  page.reply(ask.id, true, 0, '.agents/skills/my-skill/SKILL.md\n')
  const fresh = box()
  assert.equal(page.event('input', fresh, ':my-skill'), true)
  page.draw()
  const field2 = box()
  assert.equal(page.event('skill', field2, 'my-skill', 9), true)
  page.draw()
  assert.equal(box().value.includes('Use the skill my-skill.'), true)
  // Typing a colon skill through the page's own input listener asks for the files once, not at every letter.
  listen(root, page)
  const input = root.listeners.input[0]
  assert.ok(input.toString().includes("Please") || input.toString().includes("skill"), input.toString().slice(0, 200))
  assert.equal(root.listeners.input.length, 1)
  assert.ok(input)
  const code_before = wishes.filter(w => w.path.endsWith('/code')).length
  let value = '', skills = 0
  const raw_event = page.event.bind(page)
  const skill_calls = []
  page.event = (...a) => { if (a[0] === 'skill') { skills++; skill_calls.push(a[3]) } return raw_event(...a) }
  let value2 = ''
  for (const ch of 'Please :diagrams 10:30 ') {
    value2 += ch
    const f = box()
    f.value = value2
    f.selectionStart = value2.length
    input({ target: f, data: ch })
  }
  assert.equal(wishes.filter(w => w.path.endsWith('/code')).length - code_before, 1)
  assert.equal(skills, 1)
  assert.equal(skill_calls[0], 16)
  const late = wishes.findLast(w => w.path.endsWith('/code'))
  assert.ok(late, JSON.stringify(wishes.filter(w => w.path.endsWith('/code'))))
  const before_reply = box().value
  const replied = page.reply(late.id, true, 0, '.agents/skills/diagrams/SKILL.md\n')
  assert.equal(replied, undefined)
  page.draw()
  assert.equal(box().value, 'Please Use the skill diagrams. 10:30 ', 'before=' + before_reply)
  assert.equal(page.close(), true)
  assert.equal(broke, null)
})

// Dynamic names made up in web/app.js: `how` (mod+click, shift+click), `key` (named(ev)), and
// the `tell('name', ...)` exports (feed, made, recall, hear, kept, beside, zone).
const composed = ['mod+click', 'shift+click', 'key', 'feed', 'made', 'recall', 'hear', 'kept', 'beside', 'zone', 'from', 'polled']

test('every event the page sends has a listener in the app', () => {
  const webs = fs.readdirSync(new URL('../', import.meta.url).pathname).filter(n => n.endsWith('.js'))
  const names = new Set(composed)
  for (const one of webs) {
    const text = fs.readFileSync(new URL('../' + one, import.meta.url), 'utf8')
    for (const [, name] of text.matchAll(/app\.event\('([a-zA-Z0-9_+]+)'/g)) names.add(name)
    for (const [, name] of text.matchAll(/tell\('([a-z_]+)'/g)) names.add(name)
  }
  const blood = fs.readdirSync(new URL('../../app', import.meta.url).pathname).filter(n => n.endsWith('.blood'))
  const all = blood.map(n => fs.readFileSync(new URL('../../app/' + n, import.meta.url), 'utf8')).join('\n')
  const page = fs.readFileSync(new URL('../../app/page.blood', import.meta.url), 'utf8')
  const unheard = [...names].filter(n =>
    !new RegExp('\\("' + n.replace(/[.*+?^${}()|[\]\\]/g, '\\$&') + '", \\.').test(all) &&
    !all.includes('.when("' + n + '", ') &&
    !page.includes('"' + n + '" =>') &&
    !page.includes('name == "' + n + '"') &&
    !composed.includes(n)
  ).sort()
  assert.deepEqual(unheard, [])
})
