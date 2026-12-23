#!/usr/bin/env node
// Presses its way through the real app: the page as it is served, over a real `toron app`, with agents
// that this script speaks for. jsdom stands in for the browser, so what is checked is what stands on
// the page and what a press does, not how it looks.
//
//     JSDOM=/path/to/node_modules/jsdom tools/app.mjs path/to/toron [DIR that gets the page at each stop]
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { execFile, spawn } from 'node:child_process'
import { createPublicKey, verify } from 'node:crypto'

const here = path.resolve(import.meta.dirname, '..'), blood = path.resolve(process.argv[2]), out = process.argv[3]
const { JSDOM, VirtualConsole } = (await import(process.env.JSDOM ? process.env.JSDOM + '/lib/api.js' : 'jsdom')).default
const top = fs.mkdtempSync(path.join(os.tmpdir(), 'toron-app-')), port = 20000 + process.pid % 20000

// ---- programs on this machine: the harnesses only say which models they have, and `mine` is an agent
// that takes what it is told and stays until this script speaks for it.
fs.mkdirSync(top + '/bin'); fs.copyFileSync(blood, top + '/bin/toron'); fs.chmodSync(top + '/bin/toron', 0o755)
const program = (name, lines) => fs.writeFileSync(`${top}/bin/${name}`, ['#!/bin/sh', ...lines, ''].join('\n'), { mode: 0o755 })
const LIST = ['muse-ember-1.1-free', 'big'].map(id => `opencode/${id}\n${JSON.stringify({ id, status: 'active', name: id === 'big' ? 'Big' : 'Muse Ember 1.1 Free', providerID: 'opencode', cost: { input: id === 'big' ? 1 : 0, output: 0 } }, null, 2)}`).join('\n')
program('mine', [`f=${top}/$TORON_SEAT`, 'n=0; while [ -e "$f.env$n" ]; do n=$((n+1)); done', 'toron turn start > "$f.brief$n"', 'env | grep ^TORON_ > "$f.new"', 'mv "$f.new" "$f.env$n"', 'exec sleep 9999'])
program('opencode', ['if [ "$1" = --version ]; then echo 1; exit 0; fi', `if [ "$1" = models ]; then echo '${LIST}'; exit 0; fi`, 'exec sleep 9999'])
program('claude', ['if [ "$1" = --version ]; then echo 1; exit 0; fi', 'exec sleep 9999'])
// What would carry a ring to a phone: it keeps what it was given and says yes.
program('curl', [`{ cat; printf ' %s' "$@"; echo; } >> ${top}/rang`, 'printf 201'])
// Tailscale as far as toron asks it: one https address that can be put before a port here.
program('tailscale', [`w=${top}/way`, 'case "$*" in', `  "status --json") echo '{"BackendState":"Running","Self":{"DNSName":"studio.tail1.ts.net."}}';;`,
  '  "serve status --json") if [ -e "$w" ]; then echo "{\\"TCP\\":{\\"443\\":{\\"HTTPS\\":true}},\\"Web\\":{\\"studio.tail1.ts.net:443\\":{\\"Handlers\\":{\\"/\\":{\\"Proxy\\":\\"$(cat "$w")\\"}}}}}"; else echo "{}"; fi;;',
  '  "serve --bg --https=443 "*) echo "$4" > "$w";;', '  "serve --https=443 off") rm "$w";;', '  *) exit 1;;', 'esac'])
const env = { PATH: `${top}/bin:/usr/bin:/bin`, HOME: top + '/home', TORON_HOME: top + '/home/.toron' }
fs.mkdirSync(env.HOME); fs.writeFileSync(env.HOME + '/.gitconfig', '[user]\nname = y\nemail = y@l\n[init]\ndefaultBranch = main\n')

const wait = ms => new Promise(r => setTimeout(r, ms))
let bad = 0
const need = (what, ok, more = '') => { console.log(ok ? 'ok  ' : 'BAD ', what, ok ? '' : more); if (!ok) bad++ }
const until = async (f, ms = 12000) => { const t = Date.now(); while (Date.now() - t < ms) { try { if (await f()) return true } catch {} await wait(40) } return false }

const hub = spawn(top + '/bin/toron', ['app', '--port', port, '--web', here + '/web'], { env, stdio: ['ignore', 'pipe', 'pipe'] })
hub.stderr.on('data', d => process.env.LOUD && process.stderr.write(d))
const base = `http://localhost:${port}/`
await until(async () => (await fetch(base)).ok)
const key = fs.readFileSync(env.TORON_HOME + '/key').toString('hex')

// ---- a browser with the page in it
const real = fetch, errors = [], store = {}
globalThis.fetch = (p, o = {}) => real(new URL(p, base), { ...o, headers: { authorization: 'Bearer ' + key } })
const vc = new VirtualConsole(); vc.on('jsdomError', e => errors.push(String(e.stack ?? e)))
const { window } = new JSDOM('<!doctype html><html><body></body></html>', { pretendToBeVisual: true, url: base, virtualConsole: vc }), d = window.document
window.Element.prototype.scrollTo = function (o) { this.scrollTop = o.top ?? 0 }
let on = window
const put = (k, get) => Object.defineProperty(globalThis, k, { get, configurable: true })
for (const k of ['document', 'Event', 'MouseEvent', 'history', 'location', 'innerWidth', 'innerHeight']) put(k, () => on[k])
put('localStorage', () => ({ getItem: k => store[k] ?? null, setItem: (k, v) => { store[k] = v } }))
globalThis.getComputedStyle = window.getComputedStyle.bind(window)
globalThis.addEventListener = window.addEventListener.bind(window)
globalThis.requestAnimationFrame = f => setTimeout(f, 0)
globalThis.matchMedia = () => ({ matches: false })
process.on('uncaughtException', e => errors.push(String(e.stack))); process.on('unhandledRejection', e => errors.push(String(e?.stack ?? e)))
await import(here + '/web/app.js')

const $ = s => d.querySelector(s), $$ = s => [...d.querySelectorAll(s)], txt = (s = '.app') => ($(s)?.textContent ?? '').replace(/\s+/g, ' ').trim()
const has = (t, s) => txt(s).includes(t)
const sees = async (what, t, s, ms) => { const ok = await until(() => has(t, s), ms); need(what, ok, `no "${t}" in: ${txt(s).slice(0, 900)}`) }
const find = (t, s = '.app') => { const all = $$(`${s} button, ${s} summary`).filter(b => !b.closest('.out')); return all.find(b => b.getAttribute('aria-label') === t || b.textContent.trim() === t) ?? all.find(b => b.textContent.includes(t)) }
const press = async (t, s) => { if (!await until(() => find(t, s), 6000)) return need(`there is "${t}" to press`, false, txt(s).slice(0, 900)); find(t, s).dispatchEvent(new window.MouseEvent('click', { bubbles: true, cancelable: true })); await wait(30) }
const type = async (s, v) => { if (!await until(() => $(s), 4000)) return need(`there is ${s} to type in`, false, txt().slice(0, 300)); const f = $(s); f.value = v; f.dispatchEvent(new window.Event('input', { bubbles: true })); await wait(30) }
const hit = async (s, name, more = {}) => { ($(s) ?? d.body).dispatchEvent(new window.KeyboardEvent('keydown', { key: name, bubbles: true, cancelable: true, ...more })); await wait(30) }
const keep = n => { if (out) { for (const f of $$('textarea')) f.textContent = f.value; for (const f of $$('input')) f.setAttribute('value', f.value); fs.mkdirSync(out, { recursive: true }); fs.writeFileSync(`${out}/${n}.html`, d.documentElement.outerHTML) } }

// ---- agents
class Seat {
  constructor(name) { this.name = name; this.n = 0 }
  async start() {
    const f = `${top}/${this.name}.env${this.n}`
    if (!await until(() => fs.existsSync(f), 25000)) { need(`${this.name} starts`, false); return '' }
    this.env = { ...env, ...Object.fromEntries(fs.readFileSync(f, 'utf8').trim().split('\n').map(l => [l.slice(0, l.indexOf('=')), l.slice(l.indexOf('=') + 1)])) }
    return fs.readFileSync(`${top}/${this.name}.brief${this.n++}`, 'utf8')
  }
  run(ms, ...a) { return new Promise(r => execFile(top + '/bin/toron', a, { env: this.env, cwd: top, timeout: ms }, (e, o) => r(o ?? ''))) }
  tool(name, a) { return this.run(20000, 'call', name, JSON.stringify(a)) }
  turn(what, ms = 20000) { return this.run(ms, 'turn', what) }
}
const world = async (p = 1) => (await fetch(`p/${p}/world`)).json()
const tell = (x, p = 1) => fetch(`p/${p}/tell`, { method: 'POST', body: JSON.stringify(x) })
const asked = async (part, p = 1) => (await world(p)).asks.findLastIndex(a => a.text.includes(part))

// ---- the walk
try {
  await sees('the first page asks what to work on', 'What should we work on?')
  await sees('it says what is installed', 'OpenCode', '.have')
  keep('1-first')
  await press('New project', '.starts'); await type('.dlg input', 'lantern'); keep('2-new'); await press('Create project')
  await sees('the project gets a captain next', 'Give lantern a captain')
  await sees('its crew is set to a free model by itself', 'Muse Ember 1.1 Free')
  need('a harness has its proper name', has('Claude Code') && has('OpenCode') && !txt('.page').includes('claude'))
  await type('[aria-label=Name]', 'ada'); await type('textarea.inp', 'No new files without a reason.')
  await press('One more'); await sees('the crew grows by one', '4', '.num3'); await press('One less')
  await press('Ask me first', '.page'); keep('3-captain')
  await press('Create ada', '.page'); await wait(600); if ($('.word')) console.log(txt('.word'))
  await sees('then it asks for the first thing', 'What should ada do in lantern?')
  await sees('the captain stands at the side', 'ada', '.caps')
  let w = await world()
  need('everything set there arrived', w.seats[1].name === 'ada' && w.seats[1].words.startsWith('No new') && w.seats[1].first && w.seats[1].crew === 'opencode:opencode/muse-ember-1.1-free' && w.seats[1].most === 3, JSON.stringify(w.seats[1]))
  // From here on this script speaks for the agents.
  await tell({ Lead: { seat: 1, post: { name: 'ada', model: 'sh:mine', words: 'No new files without a reason.', crew: 'sh:mine', most: 3, panes: 'none', first: true } } })

  // Plan first, with a key in the words.
  await type('.hero textarea', 'Use sk-demo-0000000000000000abcd to fetch the weather')
  await sees('a key is seen', 'That looks like a key', '.comp'); await sees('and what can still happen is said', 'could still print it', '.comp'); keep('4-key')
  await hit('.hero textarea', 'Enter'); need('it does not go out like that', (await world()).asks.length === 0)
  need('nor into the browser’s store', !JSON.stringify(store).includes('sk-demo'))
  await press('Keep it out'); need('its name stands there instead', $('.hero textarea').value.includes('$API_KEY') && !$('.hero textarea').value.includes('sk-demo'))
  await press('Plan first', '.hero'); await press('Send', '.hero')
  await sees('the thread opens', 'fetch the weather', '.chat'); await until(async () => (await world()).asks.length)
  need('the log has no key in it', !JSON.stringify(await world()).includes('sk-demo'))
  const ada = new Seat('ada'); const brief = await ada.start()
  need('the captain knows it is to plan', /plan/i.test(brief) && brief.includes('$API_KEY'), brief.slice(0, 600))
  await ada.tool('ask', { asks: [{ text: 'Write one.py with one()', kind: 'work', check: 'python3 -c "import one"' }, { text: 'Write two.py with two()', kind: 'work', check: 'python3 -c "import two"' }, { text: 'Paint it blue', kind: 'work', check: 'true' }] })
  const resting = ada.turn('rest', 60000)
  await sees('the plan stands there', 'The plan', '.chat'); await sees('and waits for you', 'Start it', '.chat'); await sees('the thread needs you', 'Needs you', '.side')
  need('nobody of the crew has come', (await world()).seats.length === 2); keep('5-plan')
  find('Paint it blue', '.chat'); $$('.hd.part').find(x => x.textContent.includes('Paint it blue')).querySelector('button').click(); await sees('a part is left out', 'Paint it blue', '.hd.part.off')
  await press('Start it', '.chat')
  await sees('the crew works', 'Crew', '.box'); need('two came', await until(async () => (await world()).seats.filter(s => s.of === 1).length === 2), JSON.stringify((await world()).seats.map(s => s.name)))
  const crew = []; for (const s of (await world()).seats.filter(s => s.of === 1)) { const c = new Seat(s.name); c.brief = await c.start(); crew.push(c) }
  need('each has its piece', crew.some(c => c.brief.includes('one.py')) && crew.some(c => c.brief.includes('two.py'))); await sees('the thread says it works', 'Working', '.side'); keep('6-work')

  // A word in between, and the panel.
  await type('.compose textarea', 'Keep the functions small'); await hit('.compose textarea', 'Enter')
  await sees('what you say meanwhile stands in the conversation', 'Keep the functions small', '.chat')
  need('and reaches the captain at once', (await resting).includes('Keep the functions small'))
  await ada.tool('answer', { ask: await asked('Keep the functions small'), ok: true, text: 'I told them.' }); await sees('its answer comes back', 'I told them.', '.chat')
  const later = ada.turn('rest', 60000)
  await press('Crew', '.det'); await sees('the panel shows the crew', 'one.py', '.beside'); keep('7-crew')
  await press('one.py', '.beside'); await type('.beside textarea', 'Only one line'); await press('Send', '.beside'); need('a note reaches one agent', await until(async () => (await world()).asks.some(a => a.text.includes('Only one line') && a.kind === 'Note')))
  await press('Panes', '.beside'); await sees('panes are named', crew[0].name, '.beside'); await press('Mail', '.beside'); await sees('the mail is there', 'Write two.py', '.beside'); keep('8-mail')

  // Changes, a look first, main.
  const send = async (c, name, body) => { const a = await asked(`Write ${name}.py`); await c.tool('change', { edits: [{ file: `${name}.py`, find: '', replace: body }], why: 'a new file' }); return [a, await c.tool('send', { asks: [a], readers: [{ reader: 'a test', word: 'a new file only' }] })] }
  const one = crew.find(c => c.brief.includes('one.py')), two = crew.find(c => c.brief.includes('two.py'))
  const [a1, said1] = await send(one, 'one', 'def one():\n    return 1\n')
  await sees('a change waits for your look', 'is ready for main', '.chat', 20000); if (!has('is ready for main', '.chat')) console.log(said1.slice(0, 900))
  await press('Changes', '.beside'); await sees('its lines are there', 'return 1', '.beside'); keep('9-look')
  $$('.beside .l').find(l => l.textContent.includes('return 1'))?.click(); await type('.remark textarea', 'Say what it is for'); await press('Send', '.remark')
  need('a word about a line sends it back', await until(async () => { const p = (await world()).programs[0]; return p.stage.Back !== undefined || p.stage === 'Back' }), JSON.stringify((await world()).programs[0]).slice(0, 300))
  await one.tool('change', { edits: [{ file: 'one.py', find: 'def one():\n', replace: 'def one():\n    "The first."\n' }], why: 'what it is for' }); await one.tool('send', { asks: [a1], readers: [{ reader: 'a test', word: 'a new file only' }] })
  await press('Put it on main', '.chat'); await until(async () => (await world()).asks[a1].end.Paid, 20000); await sees('one is on main', 'on main', '.chat')
  await send(two, 'two', 'def two():\n    return 2\n'); await press('Put it on main', '.chat')
  const last = await later
  need('the captain hears of both', /one\.py|two\.py/.test(last), last.slice(0, 500))

  // A question with a key, the end, and what comes after.
  await ada.tool('ask', { asks: [{ kind: 'question', text: 'Celsius or Fahrenheit?', choices: ['Celsius', 'Fahrenheit'] }] })
  const quiet = ada.turn('rest', 60000)
  await sees('it asks you', 'Celsius or Fahrenheit?', '.ask'); keep('10-ask'); await wait(800); await hit('body', '2')
  await sees('a key answers it', 'You said: Fahrenheit', '.chat'); await quiet
  const root = await asked('fetch the weather')
  await ada.tool('answer', { ask: root, ok: true, text: 'Both are there: **one** and `two`.' })
  await sees('the result stands there', 'Both are there', '.chat'); await sees('with what it did', 'Worked for', '.chat'); await sees('and what is on main', 'It is on main.', '.chat'); await sees('the thread is done', '2 changed files', '.chat'); keep('11-done')
  await type('.compose textarea', 'And on the phone?'); await press('Send', '.compose'); await sees('you go on in the same thread', 'And on the phone?', '.chat'); need('with the same captain', await until(async () => { const x = (await world()).asks.at(-1); return x.text === 'And on the phone?' && x.to === 1 && x.after.length === 1 }))
  await press('Stop', '.compose'); await sees('you can stop it', 'is stopped', '.chat'); await press('Let it go on', '.chat'); need('and let it go on', await until(() => !has('is stopped', '.chat')))

  // Settings, the finder, a second project, and letting go.
  await press('Settings', '.foot'); await press('Projects', '.page'); await sees('the project is listed', 'lantern', '.page'); await sees('and its key by name', 'API_KEY', '.page'); keep('12-projects')
  await press('General', '.page'); await press('light', '.page'); need('the look changes', await until(() => d.documentElement.dataset.look === 'light'))
  await hit('body', 'k', { metaKey: true }); await type('.dlg input', 'weather'); await sees('the finder finds the thread', 'fetch the weather', '.dlg'); await hit('.dlg input', 'Enter'); await sees('and goes there', 'And on the phone?', '.chat')
  await press('Add project', '.side'); await press('A folder on', '.dlg'); await sees('folders show', 'code', '.dlg'); keep('13-folder'); await hit('.dlg input', 'Escape'); need('escape closes', await until(() => !$('.app .veil')))
  await press('Add project', '.side'); await press('New project', '.dlg'); await type('.dlg input', 'quay'); await hit('.dlg input', 'Enter'); await sees('a second project', 'Give quay a captain'); await type('[aria-label=Name]', 'otto'); await press('Create otto'); await sees('two captains', 'otto', '.caps')
  await press('ada', '.caps'); await sees('a captain has its page', 'Delete ada', '.page'); await type('textarea.inp', 'Small steps.'); await press('Save', '.page'); need('what it keeps in mind changes', await until(async () => (await world()).seats[1].words === 'Small steps.')); keep('14-captain')
  await press('Delete', '.page'); await sees('it asks before', 'Delete ada?', '.dlg'); keep('15-sure'); await press('Delete', '.dlg .ft'); need('the captain is gone', await until(() => !has('ada', '.caps'))); await sees('its thread stays', 'fetch the weather', '.thrs')

  // Letting a phone in: it speaks to the app like any device that has no key.
  await press('Settings', '.foot'); await press('Phone', '.page'); await sees('no phone gets in before you say so', 'Closed', '.page')
  await press('Open', '.page'); await sees('the app has an address in your tailnet', 'https://studio.tail1.ts.net', '.page'); keep('17-way')
  const site = 'https://studio.tail1.ts.net', guest = (p, o = {}) => real(new URL(p, base), { ...o, headers: { origin: site, 'x-forwarded-proto': 'https', ...o.headers } })
  await press('Add a phone', '.page'); await until(() => $('.told b')); need('a picture to scan and a code show', $('.qr img')?.src.startsWith('data:image/svg')); keep('18-code')
  const code = txt('.told b').replace(' ', ''), come = c => real(new URL('enter', base), { method: 'POST', body: JSON.stringify({ code: c, name: 'iPhone' }) })
  need('a page from somewhere else gets nowhere', (await guest('enter', { method: 'POST', body: '{}' })).status === 403)
  need('nobody comes in without a key', (await real(new URL('ready', base))).status === 401); need('or with a wrong code', (await come('AAAAAAAA')).status === 403)
  const inn = await come(code.toLowerCase()), cookie = (inn.headers.get('set-cookie') ?? '').split(';')[0], as = { cookie }
  need('the code lets it in', inn.ok && /HttpOnly/.test(inn.headers.get('set-cookie')) && !cookie.includes(key), String(inn.status)); need('and only once', (await come(code)).status === 403)
  await sees('it stands in the list', 'iPhone', '.page'); need('and the code is gone', !$('.app .veil'))
  const its = (p, o = {}) => real(new URL(p, base), { ...o, headers: as })
  need('the phone sees what you see', (await its('ready')).ok && (await its('p/2/world')).ok); need('but lets nobody else in', (await its('pair', { method: 'POST', body: '' })).status === 403 && (await its('gone', { method: 'POST', body: '{"Guest":{"id":1}}' })).status === 403 && (await its('wish', { method: 'POST', body: '{"Way":{"open":true}}' })).status === 403)
  const line = (await its('feed?at=')).body.getReader(); await line.read(); let ended = false; (async () => { try { while (!(await line.read()).done); } catch {} ended = true })()
  need('no key of a phone is kept as it is', !fs.readFileSync(env.TORON_HOME + '/projects', 'utf8').includes(cookie.split('=')[1]))
  // Ringing it: the way there, the ticket, and what it asks when it was rung.
  const bell = 'https://web.push.apple.com/QExample', name = await (await its('alerts')).text()
  need('nothing is rung at an address nobody knows', (await its('alerts', { method: 'POST', body: JSON.stringify({ at: 'https://example.com/x' }) })).status === 400); need('a phone can ask to be rung', (await its('alerts', { method: 'POST', body: JSON.stringify({ at: bell }) })).ok)
  await tell({ Lead: { seat: null, post: { name: 'mia', model: 'sh:mine', words: '', crew: '', most: 0, panes: 'none', first: false } } }); const at = (await world()).seats.findIndex(s => s.name === 'mia'); await tell({ Ask: { by: 0, epoch: 0, parent: null, to: at, kind: { Reply: { choices: [] } }, text: 'Pick a color', after: [] } })
  const mia = new Seat('mia'); await mia.start(); await mia.tool('ask', { asks: [{ kind: 'question', text: 'Red or blue?', choices: ['red', 'blue'] }] })
  need('a question rings it', await until(() => fs.readFileSync(top + '/rang', 'utf8').includes(bell), 20000)); const rang = fs.readFileSync(top + '/rang', 'utf8')
  const [, jwt, k] = /vapid t=(\S+), k=([\w-]+)/.exec(rang) ?? [], [head, claims, sign] = (jwt ?? '..').split('.'), point = Buffer.from(k ?? '', 'base64url')
  need('signed by the key the phone was told', k === name && point.length === 65 && verify('sha256', Buffer.from(`${head}.${claims}`), { key: createPublicKey({ format: 'jwk', key: { kty: 'EC', crv: 'P-256', x: point.subarray(1, 33).toString('base64url'), y: point.subarray(33).toString('base64url') } }), dsaEncoding: 'ieee-p1363' }, Buffer.from(sign, 'base64url')) && JSON.parse(Buffer.from(claims, 'base64url')).aud === 'https://web.push.apple.com')
  need('whoever carries it reads nothing of it', !rang.includes('Red')); need('the phone gets the words from here', (await (await its('need')).text()).includes('Red or blue?'))
  // Another machine's app, with the door to it put where Rex would put it: what it needs rings here too.
  const far = top + '/far', attic = spawn(top + '/bin/toron', ['app', '--port', port + 1, '--web', here + '/web'], { env: { ...env, TORON_HOME: far }, stdio: 'ignore' })
  await until(() => fs.existsSync(far + '/door')); await fetch('reach/attic', { method: 'POST', body: '' }); fs.writeFileSync(env.TORON_HOME + '/run/attic', fs.readFileSync(far + '/door'))
  need('another machine is there', await until(async () => (await fetch('m/attic/ready')).ok)); await wait(1200)
  const rings = () => fs.readFileSync(top + '/rang', 'utf8').split(bell).length - 1, before = rings()
  execFile(top + '/bin/toron', ['ring', 'Which attic?'], { env: { ...env, TORON_HOME: far } })
  need('what needs you there rings your phone as well', await until(() => rings() > before)); await wait(1500); need('once', rings() === before + 1, `${rings() - before}`); need('with its words', (await (await its('need')).text()) === 'Which attic?')
  await fetch('gone', { method: 'POST', body: '{"Machine":{"label":"attic"}}' }); attic.kill()

  await press('Put out', '.page'); await press('Put out', '.dlg .ft'); need('put out, it gets nowhere', await until(async () => (await its('ready')).status === 401)); need('and hears nothing more', await until(() => ended))
  await press('Close', '.page'); await sees('the way closes', 'Closed', '.page')

  // The phone: by finger.
  window.innerWidth = 390
  const ev = (t, x, y, el, at) => { const q = new window.Event(t, { bubbles: true, cancelable: true }); Object.assign(q, { clientX: x, clientY: y, pointerId: 1, isPrimary: true, button: 0, pointerType: 'touch' }); Object.defineProperty(q, 'timeStamp', { value: at }); el.dispatchEvent(q) }
  const swipe = async (el, dx, dy, ms = 60) => { ev('pointerdown', 200, 300, el, 0); for (let k = 1; k <= 6; k++) ev('pointermove', 200 + dx * k / 6, 300 + dy * k / 6, el, ms * k / 6); ev('pointerup', 200 + dx, 300 + dy, el, ms + 1); await wait(120) }
  const root_ = $('.app'), is = c => root_.classList.contains(c)
  if (is('panel')) await press('Close', '.beside'); await press('fetch the weather', '.thrs'); need('a thread slides in', await until(() => is('in'))); if (is('panel')) await press('Back', '.beside'); await swipe($('.chat'), 6, 160); need('scrolling does not go back', is('in')); await swipe($('.chat'), 170, 8); need('a swipe to the right goes back', await until(() => !is('in')))
  await press('Captains', '.dock'); need('the dock changes the list', await until(() => $('.side').dataset.tab === 'captains')); await press('Threads', '.dock')
  await press('Add project', '.find'); await until(() => $('.grab')); await swipe($('.grab'), 0, 50, 900); need('a small pull leaves the sheet', !!$('.app .veil')); await swipe($('.grab'), 0, 220, 300); need('a long one takes it down', await until(() => !$('.app .veil')))
  await swipe($('.swipe .card'), -140, 2, 300); need('a row opens to the left', !!$('.swipe.slid')); keep('16-phone')

  // The phone's own page: it was not let in, the code it brings is old, and the one it types is right.
  const phone = new JSDOM('<!doctype html><html><body></body></html>', { pretendToBeVisual: true, url: base + '#pair=OLDCODE2', virtualConsole: vc }).window, near = globalThis.fetch
  const invite = async () => (await near('pair', { method: 'POST', body: '' })).json(), fresh = (await invite()).code
  let ticket = ''
  phone.Element.prototype.scrollTo = () => {}
  on = phone; globalThis.fetch = async (p, o = {}) => { const res = await real(new URL(p, base), { ...o, headers: { cookie: ticket } }); ticket = (res.headers.get('set-cookie') ?? ticket).split(';')[0]; return res }
  globalThis.addEventListener = phone.addEventListener.bind(phone)
  await import(here + '/web/app.js?phone')
  const page = () => phone.document.body.textContent
  need('a page with an old code is told so and asks for another', await until(() => phone.document.querySelector('.lock') && page().includes('A code works once'))); need('and the code is out of its address', !phone.location.hash)
  if (out) fs.writeFileSync(out + '/19-lock.html', phone.document.documentElement.outerHTML)
  phone.document.querySelector('.lock input').value = fresh.toLowerCase(); phone.document.querySelector('.lock form').dispatchEvent(new phone.Event('submit', { bubbles: true, cancelable: true }))
  need('with the right one it opens', await until(() => !phone.document.querySelector('.lock') && page().includes('fetch the weather')), page().slice(0, 300))
  on = window; globalThis.fetch = near
  need('nothing broke on the way', !errors.length, errors.slice(0, 3).join('\n').slice(0, 1500))
} catch (e) { need('the walk goes to its end', false, String(e.stack).slice(0, 700)) }
for (const p of [1, 2]) await fetch(`p/${p}/down`, { method: 'POST', body: '' }).catch(() => {})
await fetch('down', { method: 'POST', body: '' }).catch(() => {})
await Promise.race([new Promise(r => hub.on('exit', r)), wait(4000)])
console.log(bad ? `${bad} wrong` : 'all of it works', top)
process.exit(bad ? 1 : 0)
