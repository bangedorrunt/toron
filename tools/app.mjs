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
const LIST = JSON.stringify({ data: ['muse-ember-1.1-free', 'big'].map(id => ({ id, providerID: 'opencode', name: id === 'big' ? 'Big' : 'Muse Ember 1.1 Free', limit: { context: 200000 }, variants: id === 'big' ? [] : ['low', 'high', 'max'].map(id => ({ id })), cost: [{ input: id === 'big' ? 1 : 0, output: 0 }] })) })
// As OpenCode does, its server says who may ask, and knows its models a moment after it is up.
fs.writeFileSync(top + '/bin/serve.cjs', `let n = 0; const s = require('http').createServer((q, r) => { if (q.headers.authorization !== 'Basic ' + Buffer.from('opencode:' + process.env.OPENCODE_PASSWORD).toString('base64')) { r.statusCode = 401; return r.end('{}') } r.end(q.url === '/api/plugin' ? (n++ ? '{"data":[{"id":"x"}]}' : '{"data":[]}') : ${JSON.stringify(LIST)}) }).listen(0, '127.0.0.1', () => console.log('server listening on http://127.0.0.1:' + s.address().port))`)
program('mine', [`f=${top}/$TORON_SEAT`, 'n=0; while [ -e "$f.env$n" ]; do n=$((n+1)); done', 'toron turn start > "$f.brief$n"', 'env | grep ^TORON_ > "$f.new"', 'mv "$f.new" "$f.env$n"', 'exec sleep 9999'])
program('opencode', ['if [ "$1" = --version ]; then echo "opencode v2.9.9"; exit 0; fi', `if [ "$1" = serve ]; then exec ${process.execPath} ${top}/bin/serve.cjs; fi`, `{ echo "$0"; printf '%s\\n' "$@"; env; } > ${top}/ran.new; mv ${top}/ran.new ${top}/ran`, 'exec sleep 9999'])
const CLAUDE = JSON.stringify({ type: 'control_response', response: { subtype: 'success', response: { models: [{ value: 'default', displayName: 'Default', supportedEffortLevels: ['low', 'high'] }, { value: 'opus', displayName: 'Opus', description: 'Opus 9.1 · For complex work', supportedEffortLevels: ['low', 'high', 'xhigh'] }, { value: 'haiku', displayName: 'Haiku', description: 'Haiku 9 · Fast' }] } } })
program('claude', ['if [ "$1" = --version ]; then echo "9.9 (Claude Code)"; exit 0; fi', `if [ "$1" = -p ]; then cat > /dev/null; echo '${CLAUDE}'; exit 0; fi`, 'exec sleep 9999'])
// What would carry a ring to a phone: it keeps what it was given and says yes.
program('curl', [`{ cat; printf ' %s' "$@"; echo; } >> ${top}/rang`, 'printf 201'])
// Tailscale as far as toron asks it: one https address that can be put before a port here.
program('tailscale', [`w=${top}/way`, 'case "$*" in', `  "status --json") echo '{"BackendState":"Running","Self":{"DNSName":"studio.tail1.ts.net."}}';;`,
  '  "serve status --json") if [ -e "$w" ]; then echo "{\\"TCP\\":{\\"443\\":{\\"HTTPS\\":true}},\\"Web\\":{\\"studio.tail1.ts.net:443\\":{\\"Handlers\\":{\\"/\\":{\\"Proxy\\":\\"$(cat "$w")\\"}}}}}"; else echo "{}"; fi;;',
  '  "serve --bg --https=443 "*) echo "$4" > "$w";;', '  "serve --https=443 off") rm "$w";;', '  *) exit 1;;', 'esac'])
const env = { TORON_PATH: '1', PATH: `${top}/bin:/usr/bin:/bin`, HOME: top + '/home', TORON_HOME: top + '/home/.toron', TMUX_TMPDIR: top }
fs.mkdirSync(env.HOME); fs.writeFileSync(env.HOME + '/.gitconfig', '[user]\nname = y\nemail = y@l\n[init]\ndefaultBranch = main\n')

const wait = ms => new Promise(r => setTimeout(r, ms))
let bad = 0
const need = (what, ok, more = '') => { console.log(ok ? 'ok  ' : 'BAD ', what, ok ? '' : more); if (!ok) bad++ }
const until = async (f, ms = 12000) => { const t = Date.now(); while (Date.now() - t < ms) { try { if (await f()) return true } catch {} await wait(40) } return false }

const hub = spawn(top + '/bin/toron', ['app', '--port', port, '--web', here + '/web'], { env, detached: true, stdio: ['ignore', 'pipe', 'pipe'] })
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
const leave = async (s, v) => { await type(s, v); $(s)?.dispatchEvent(new window.Event('change', { bubbles: true })); await wait(30) }
const row = name => $$('.sets .set').find(x => x.textContent.startsWith(name)) ?? d.body
const within = async (name, t) => { await until(() => row(name) !== d.body); const b = [...row(name).querySelectorAll('button')].find(b => b.textContent.trim() === t || b.getAttribute('aria-label') === t); if (!b) return need(`"${name}" has "${t}"`, false, row(name).textContent.slice(0, 200)); b.dispatchEvent(new window.MouseEvent('click', { bubbles: true, cancelable: true })); await wait(40) }
const kept = () => JSON.parse(fs.readFileSync(env.TORON_HOME + '/projects', 'utf8')).marks.reduce((all, m) => ({ ...all, [m.key]: m.value }), {})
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
  // What it runs on, and how hard that thinks: only what its harness says it can.
  await press('Claude Code', '.form'); await sees('the menu has the models of the harness', 'Opus 9.1', '.runs'); need('and every harness there is', has('OpenCode', '.runs .rail')); keep('2a-models')
  await press('Haiku 9', '.runs'); need('a model without levels offers none', await until(() => !$('.menu') && has('Haiku 9', '.form') && !$('.fld:nth-of-type(3) .thinks')), txt('.form').slice(0, 300))
  await press('Haiku 9', '.form'); await press('Star Opus 9.1', '.runs'); await sees('a star puts it first', 'Starred', '.runs'); await press('Opus 9.1', '.runs'); await sees('one that has levels shows them', 'Extra high', '.runs .thinks'); await press('High', '.runs .thinks'); await hit('body', 'Escape'); need('the menu closes', await until(() => !$('.menu')))
  need('the level stands in the form', $$('.form .thinks')[0]?.querySelector('.tab.on')?.textContent === 'High', txt('.form').slice(0, 400)); keep('2b-level')
  await press('Muse Ember 1.1 Free', '.form'); await type('.runs input', 'muse'); need('a search looks through all of them', await until(() => $$('.runs .bd .pair').length === 1), txt('.runs')); await hit('.runs input', 'Enter'); await press('Max', '.runs .thinks'); await hit('body', 'Escape')
  await type('[aria-label=Name]', 'ada'); await type('textarea.inp', 'No new files without a reason.')
  const MUSE = 'Muse Ember 1.1 Free'
  await press('One more on ' + MUSE); await sees('the crew grows by one', '4', '.num3'); await press('One less on ' + MUSE); await press('One less on ' + MUSE)
  await press('Add another kind', '.form'); need('another harness joins the crew', await until(() => $$('.form .hands').length === 2 && $$('.form .hands')[1].textContent.includes('Claude Code'))); await sees('and how many that makes', 'At most 3 at work at once', '.form'); keep('2c-kinds')
  await press('Ask me first', '.page'); keep('3-captain')
  await press('Create ada', '.page'); await wait(600); if ($('.word')) console.log(txt('.word'))
  await sees('then it asks for the first thing', 'What should ada do in lantern?')
  await sees('the captain stands at the side', 'ada', '.caps')
  let w = await world()
  need('everything set there arrived', w.seats[1].name === 'ada' && w.seats[1].words.startsWith('No new') && w.seats[1].first && JSON.stringify(w.seats[1].crew) === JSON.stringify([{ on: 'opencode:opencode/muse-ember-1.1-free#max', most: 2, stand: '' }, { on: 'claude', most: 1, stand: '' }]) && w.seats[1].model === 'claude:opus#high', JSON.stringify(w.seats[1]))
  // The box you write in says it too, and changes it.
  await sees('the box shows model and level', 'Opus 9.1', '.hero .pk.model'); await sees('beside each other', 'High', '.hero .think'); await press('High', '.hero'); await sees('its levels open by themselves', 'How hard Opus 9.1 thinks', '.menu'); keep('3b-effort'); await press('Extra high', '.menu')
  need('and it reaches the captain', await until(async () => (await world()).seats[1].model === 'claude:opus#xhigh'))
  // The crew, from the same box: one more of a kind, and none of the other.
  await press('3 crew', '.hero'); await sees('its menu has both kinds', 'Add another kind', '.menu'); await press('One more on ' + MUSE, '.menu'); need('one more reaches the captain', await until(async () => (await world()).seats[1].crew[0].most === 3)); await press('One less on Claude Code', '.menu'); need('none of a kind, and it is gone', await until(async () => (await world()).seats[1].crew.length === 1)); keep('3d-crew'); await hit('body', 'Escape')
  await hit('body', 'm'); need('a key opens the models', await until(() => $('.menu.runs'))); await hit('body', 'Escape')
  // What counts for every project: a check, and no commands of the agents' own.
  await press('Settings', '.foot'); await press('Work and landing', '.setnav'); keep('3c-work')
  await leave('[aria-label="What everything has to pass"]', 'test ! -e bad.txt'); need('a setting is kept by the machine', await until(() => kept()['set/check'] === '=test ! -e bad.txt'), JSON.stringify(kept()))
  await leave('[aria-label="What every agent is told"]', 'Speak plainly.'); await press('New thread', '.side')
  // From here on this script speaks for the agents.
  await tell({ Lead: { seat: 1, post: { name: 'ada', model: 'sh:mine', words: 'No new files without a reason.', crew: [{ on: 'sh:mine', most: 3 }], panes: 'none', first: true } } })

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
  await ada.tool('ask', { asks: [{ text: 'Write one.js with one()', kind: 'work', check: 'grep -q one one.js' }, { text: 'Write two.js with two()', kind: 'work', check: 'grep -q two two.js' }, { text: 'Paint it blue', kind: 'work', check: 'true' }] })
  const resting = ada.turn('rest', 60000)
  await sees('the plan stands there', 'The plan', '.chat'); await sees('and waits for you', 'Start it', '.chat'); await sees('the thread needs you', 'Needs you', '.side')
  need('nobody of the crew has come', (await world()).seats.length === 2); keep('5-plan')
  find('Paint it blue', '.chat'); $$('.hd.part').find(x => x.textContent.includes('Paint it blue')).querySelector('button').click(); await sees('a part is left out', 'Paint it blue', '.hd.part.off')
  await press('Start it', '.chat')
  await sees('the crew works', 'Crew', '.box'); need('two came', await until(async () => (await world()).seats.filter(s => s.of === 1).length === 2), JSON.stringify((await world()).seats.map(s => s.name)))
  const crew = []; for (const s of (await world()).seats.filter(s => s.of === 1)) { const c = new Seat(s.name); c.brief = await c.start(); crew.push(c) }
  need('each has its piece', crew.some(c => c.brief.includes('one.js')) && crew.some(c => c.brief.includes('two.js'))); await sees('the thread says it works', 'Working', '.side'); keep('6-work')

  // The settings hold for who is at work.
  const it = crew[0]; need('the check you added counts for every change', (await it.tool('change', { edits: [{ file: 'bad.txt', find: '', replace: 'x' }], why: 'to see' })).includes('RED')); await it.tool('change', { edits: [{ file: 'bad.txt', remove: true }], why: 'away again' })
  need('a command runs', (await it.tool('look', { what: ['$ echo here-$((40+2))'] })).includes('here-42'))
  await fetch('mark', { method: 'POST', body: JSON.stringify({ key: '1/set/run', value: '=check' }) }); need('and not where only checks may', await until(async () => { const said = await it.tool('look', { what: ['$ echo here-$((40+2))'] }); return !said.includes('here-42') && said.includes('did not run') })); await fetch('mark', { method: 'POST', body: JSON.stringify({ key: '1/set/run', value: '' }) })

  // A word in between, and the panel.
  await type('.compose textarea', 'Keep the functions small'); await hit('.compose textarea', 'Enter')
  await sees('what you say meanwhile stands in the conversation', 'Keep the functions small', '.chat')
  need('and reaches the captain at once', (await resting).includes('Keep the functions small'))
  await ada.tool('answer', { ask: await asked('Keep the functions small'), ok: true, text: 'I told them.' }); await sees('its answer comes back', 'I told them.', '.chat')
  const later = ada.turn('rest', 60000)
  await press('Crew', '.det'); await sees('the panel shows the crew', 'one.js', '.beside'); keep('7-crew')
  await press('one.js', '.beside'); await type('.beside textarea', 'Only one line'); await press('Send', '.beside'); need('a note reaches one agent', await until(async () => (await world()).asks.some(a => a.text.includes('Only one line') && a.kind === 'Note')))
  await press('Panes', '.beside'); await sees('panes are named', crew[0].name, '.beside'); await press('Mail', '.beside'); await sees('the mail is there', 'Write two.js', '.beside'); keep('8-mail')

  // Changes, a look first, main.
  const send = async (c, name, body) => { const a = await asked(`Write ${name}.js`); await c.tool('change', { edits: [{ file: `${name}.js`, find: '', replace: body }], why: 'a new file' }); return [a, await c.tool('send', { asks: [a], readers: [{ reader: 'a test', word: 'a new file only' }] })] }
  const one = crew.find(c => c.brief.includes('one.js')), two = crew.find(c => c.brief.includes('two.js'))
  const [a1, said1] = await send(one, 'one', 'exports.one = () => 1\n')
  await sees('a change waits for your look', 'is ready for main', '.chat', 20000); if (!has('is ready for main', '.chat')) console.log(said1.slice(0, 900))
  await press('Changes', '.beside'); await sees('its lines are there', '=> 1', '.beside'); keep('9-look')
  $$('.beside .l').find(l => l.textContent.includes('=> 1'))?.click(); await type('.remark textarea', 'Say what it is for'); await press('Send', '.remark')
  need('a word about a line sends it back', await until(async () => { const p = (await world()).programs[0]; return p.stage.Back !== undefined || p.stage === 'Back' }), JSON.stringify((await world()).programs[0]).slice(0, 300))
  await one.tool('change', { edits: [{ file: 'one.js', find: 'exports.one', replace: '// The first.\nexports.one' }], why: 'what it is for' }); await one.tool('send', { asks: [a1], readers: [{ reader: 'a test', word: 'a new file only' }] })
  await press('Put it on main', '.chat'); await until(async () => (await world()).asks[a1].end.Paid, 20000); await sees('one is on main', 'on main', '.chat')
  await send(two, 'two', 'exports.two = () => 2\n'); await press('Put it on main', '.chat')
  const last = await later
  need('the captain hears of both', /one\.js|two\.js/.test(last), last.slice(0, 500))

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
  await press('Settings', '.foot'); await press('Projects', '.setnav'); await sees('the project is listed', 'lantern', '.sets .form'); keep('12-projects'); await press('lantern', '.sets .form'); await sees('it has its page, and its key by name', 'API_KEY', '.sets .form'); await sees('and what it does its own way', 'As for every project', '.sets .form'); keep('12a-project')
  // Servers of your own, for this project alone: tried from here, with a key that was put in by hand.
  fs.writeFileSync(top + '/notes.js', `require('readline').createInterface({ input: process.stdin }).on('line', l => {
  const m = JSON.parse(l), it = m.method === 'tools/list' ? { tools: [{ name: 'say_' + (process.env.NOTES || 'nothing'), inputSchema: { type: 'object' } }] } : { protocolVersion: '2025-06-18', capabilities: {}, serverInfo: { name: 'n', version: '1' } }
  if ('id' in m) console.log(JSON.stringify({ jsonrpc: '2.0', id: m.id, result: it }))
})
`)
  await type('[aria-label="What the key is called"]', 'NOTES'); { const f = $('[aria-label="The key itself"]'); f.value = 'hush-hush'; f.dispatchEvent(new window.Event('change', { bubbles: true })) } await sees('a key can be put in by hand', 'NOTES', '.sets .form'); need('and is not shown again', !$('.sets').outerHTML.includes('hush-hush') && $('[aria-label="The key itself"]').value === '')
  { const f = $('[aria-label="MCP servers agents may use"]'); f.value = `notes: NOTES=$NOTES ${process.execPath} ${top}/notes.js\nlost: no-such-program`; f.dispatchEvent(new window.Event('change', { bubbles: true })) } await press('Try', '.sets .form')
  await sees('a server says what it can do', 'say_[NOTES]', '.sets .form'); await sees('and one that does not come up says why', 'Did not come up: it ended with', '.sets .form'); keep('12b-servers')
  await leave('[aria-label="Name"]', 'Lantern app'); await sees('it goes by the name you give it', 'Lantern app', '.thrs'); await within('Color', 'Color: Pink'); need('and in its color', await until(() => $('.card .sq')?.dataset.dye === 'pink'))
  await leave('[aria-label="What everything has to pass"]', ''); need('a project can have none of what all have', await until(() => kept()['1/set/check'] === '=')); await within('What everything has to pass', 'What everything has to pass: as for every project'); need('and be as all the others again', await until(() => !('1/set/check' in kept())))
  await press('Look', '.setnav'); await within('Light or dark', 'Light'); need('the look changes', await until(() => d.documentElement.dataset.look === 'light')); keep('12b-look')
  await within('Accent', 'Accent: Violet'); await within('Text in a conversation', 'Text in a conversation: more'); await within('Motion', 'Less'); need('color, sizes and motion too', await until(() => { const r = d.documentElement; return r.dataset.accent === 'violet' && r.dataset.motion === 'less' && r.style.getPropertyValue('--text') === '16px' }), d.documentElement.outerHTML.slice(0, 500))
  need('and stay in this browser', store.toron.includes('violet')); await within('Accent', 'Accent: as it was'); need('one press and it is as it was', await until(() => d.documentElement.dataset.accent === 'blue')); await within('Motion', 'Full')
  await press('Keys', '.setnav'); await within('Settings', 'Key for Settings: mod+,'); await hit('body', 'g'); need('a key can be another', await until(() => row('Settings').textContent.includes('G'))); keep('12c-keys'); await press('New thread', '.side'); d.activeElement?.blur?.(); await hit('body', 'g'); await sees('and then works', 'Tell me', '.sets')
  await type('[aria-label="Search the settings"]', 'glass'); await sees('a search finds a setting', 'How much shows through', '.sets .form'); need('and nothing else', !has('Tell me', '.sets .form')); keep('12d-search'); await type('[aria-label="Search the settings"]', '')
  await press('Agents and models', '.setnav'); await sees('each harness says its version', 'version 9.9', '.sets .form'); await press('OpenCode', '.sets .form .set'); await sees('and shows its models', 'opencode/big', '.inner'); keep('12e-agents')
  await press('Hide Big', '.inner'); need('a model can be taken out of the menus', await until(() => kept()['set/opencode/hide'] === '=opencode/big')); await leave('[aria-label="Add a model of OpenCode"]', 'me/own-model'); await sees('and one be added by name', 'me/own-model', '.inner')
  await leave('[aria-label="More words at its start"]', '--log-level "DEBUG"'); await leave('[aria-label="Environment"]', 'WALKED=yes'); await until(() => kept()['set/opencode/env'])
  await press('New captains', '.setnav'); await press('A free model', '.sets .form'); await press('OpenCode', '.runs .rail'); need('the hidden one is not offered, the added one is', await until(() => has('own-model', '.runs') && !has('Big', '.runs .bd')), txt('.runs')); await hit('body', 'Escape')
  await press('The first that', '.sets .form'); await press('OpenCode', '.runs .rail'); await press('Muse Ember', '.runs'); await press('Low', '.runs .thinks'); await hit('body', 'Escape'); need('what new captains run on is kept', await until(() => kept()['set/captain'] === '=opencode:opencode/muse-ember-1.1-free#low'), JSON.stringify(kept())); keep('12f-fresh')
  await hit('body', 'k', { metaKey: true }); await type('.dlg input', 'weather'); await sees('the finder finds the thread', 'fetch the weather', '.dlg'); await hit('.dlg input', 'Enter'); await sees('and goes there', 'And on the phone?', '.chat')
  // What was said, to speak about; what can be done from the field; and words that were said long ago.
  await hit('body', 'k', { metaKey: true }); await type('.dlg input', 'on the phone?'); await sees('the finder finds words inside a thread', 'fetch the weather', '.dlg'); await hit('.dlg input', 'Escape')
  await press('fetch the weather', '.thrs'); await press('Quote it, or what you marked in it', '.chat'); need('an answer is quoted into the field', await until(() => $('.compose textarea').value.startsWith('> ')), $('.compose textarea').value)
  await type('.compose textarea', '/'); $('.compose textarea').dispatchEvent(Object.assign(new window.Event('input', { bubbles: true }), { data: '/' })); await sees('a slash offers what can be done', 'As an automation', '.dlg'); keep('24-slash'); await hit('.dlg input', 'Escape'); await type('.compose textarea', '')
  await press('Add project', '.side'); await press('A folder on', '.dlg'); await sees('folders show', 'code', '.dlg'); keep('13-folder')
  const bare = env.HOME + '/notes'; fs.mkdirSync(bare); fs.writeFileSync(bare + '/a.txt', 'mine'); await type('.dlg input', '~'); await press('notes', '.dlg'); await sees('a folder without git is looked into', 'Use this folder', '.dlg'); await press('Use this folder', '.dlg'); await sees('and asks before a repository starts there', 'Start a repository here', '.dlg'); need('nothing is in it yet', !fs.existsSync(bare + '/.git')); keep('13b-bare')
  await hit('.dlg input', 'Escape'); need('escape closes', await until(() => !$('.app .veil')))
  await press('Add project', '.side'); await press('New project', '.dlg'); await type('.dlg input', 'quay'); await hit('.dlg input', 'Enter'); await sees('a second project', 'Give quay a captain'); await type('[aria-label=Name]', 'otto'); await press('Create otto'); await sees('two captains', 'otto', '.caps')
  need('it starts as you set for new ones', (await world(2)).seats[1].model === 'opencode:opencode/muse-ember-1.1-free#low', JSON.stringify((await world(2)).seats[1]))
  await type('.hero textarea', 'Say hello'); await hit('.hero textarea', 'Enter'); need('it is started the way you set', await until(() => fs.existsSync(top + '/ran'), 20000)); const ran = fs.readFileSync(top + '/ran', 'utf8').split('\n')
  need('with your words before toron’s own', ran[1] === '--log-level' && ran[2] === 'DEBUG' && ran.includes('--prompt'), ran.slice(0, 8).join(' ')); need('your environment, and the level', ran.includes('WALKED=yes') && ran.includes('TORON_EFFORT=low'))
  need('and told what every agent is told', await until(() => fs.readFileSync(`${env.HOME}/code/quay/.toron/seats/otto/rules.md`, 'utf8').includes('Speak plainly.')))
  // What waits its turn, what is put by, and what is noted on a thread.
  await sees('the thread is there', 'Say hello', '.chat'); await type('.compose textarea', 'And then goodbye'); await hit('.compose textarea', 'Enter', { metaKey: true }); await sees('words can wait their turn', 'Waits its turn', '.chat'); keep('13a-queue'); need('as the next thing in the thread', await until(async () => { const a = (await world(2)).asks[1]; return a.after[0] === 0 && a.parent === null }))
  await press('Say it now', '.chat'); need('or be said at once after all', await until(async () => { const w = await world(2); return w.asks[1].end.Dropped && w.asks[2]?.parent === 0 && w.asks[2].text === 'And then goodbye' }), JSON.stringify((await world(2)).asks))
  await type('.compose textarea', 'A thought for later'); await hit('.compose textarea', 's', { ctrlKey: true }); need('what you write can be put by', await until(() => $('.compose textarea').value === '')); await hit('.compose textarea', 's', { ctrlKey: true }); need('and taken back', await until(() => $('.compose textarea').value === 'A thought for later')); await type('.compose textarea', '')
  await press('Say hello', '.page .top'); await press('Rename', '.menu'); await type('.dlg input', 'Greetings'); await press('Rename', '.dlg .ft'); await sees('a thread goes by the name you give it', 'Greetings', '.thrs')
  await press('Greetings', '.page .top'); keep('13b-thread'); await press('Later', '.menu'); await press('Tomorrow', '.menu'); await sees('it can wait out of sight', 'Later', '.thrs'); need('and is not in the list', await until(() => !has('Greetings', '.thrs'))); await press('Later', '.thrs'); await press('Greetings', '.thrs'); await press('Greetings', '.page .top'); await press('Show it now again', '.menu')
  // Things to run by a press.
  await fetch('mark', { method: 'POST', body: JSON.stringify({ key: '2/set/acts', value: '=Hello: echo it says $((40+2)); sleep 30' }) }); await press('Run something of this project', '.top'); await press('Hello', '.menu')
  if (fs.existsSync('/usr/bin/tmux')) await sees('it runs in a pane that shows here', 'it says 42', '.beside', 20000); keep('13c-act'); if ($('.app').classList.contains('panel')) await press('Close', '.beside')
  // What is done again and again.
  await press('Automations', '.side'); await sees('examples show how it is meant', 'Every weekday at ', '.page'); keep('18-automations'); await press('New automation', '.page .more'); if ($('.page select[aria-label="Project"]')) { const f = $('.page select[aria-label="Project"]'); f.value = '1'; f.dispatchEvent(new window.Event('input', { bubbles: true })) }
  await type('[aria-label="What to do"]', 'See what broke overnight. Say so.'); await until(() => $('.page time')); need('it says when it comes next', /Next: .*0?9:00/.test(txt('.page')), txt('.page').slice(0, 700)); keep('19-automation')
  await press('On GitHub', '.page'); await sees('it can wait for something on GitHub', 'An issue is opened', '.page'); await sees('and passes strangers over unless you say so', 'Is passed over', '.page'); await press('Ask me about strangers', '.page'); await sees('or asks you first', 'You are asked first', '.page'); keep('19-github')
  await press('Cron line', '.page'); await type('[aria-label="Cron line"]', '0 25 * * *'); await sees('a line that cannot be says why', 'hour goes from 0 to 23', '.page'); need('and is not taken', find('Create', '.page').disabled || find('Create', '.page').hasAttribute('disabled'))
  await press('Every so often', '.page'); await type('[aria-label="How many"]', '1'); { const f = $('[aria-label="Of what"]'); f.value = 'minutes'; f.dispatchEvent(new window.Event('input', { bubbles: true })) } await press('Plan first', '.page'); await wait(200); await press('Create', '.page')
  await sees('it stands in the list', 'Every minute', '.page'); const [auto] = (await world()).routines; need('as you set it', auto.when === 'every 1' && auto.plan && auto.name === 'See what broke overnight' && auto.zone === Intl.DateTimeFormat().resolvedOptions().timeZone && auto.next > Date.now(), JSON.stringify(auto)); keep('20-automations')
  const had = (await world()).asks.length; await press('Run See what broke overnight now', '.page'); need('a press starts it now', await until(async () => (await world()).asks.length === had + 1)); await sees('and its plan is waited for', 'At work', '.page')
  await press('See what broke overnight', '.page .routine'); await sees('its page has the history', 'you started it', '.page'); keep('21-history'); await press('At work', '.page'); await sees('which leads to the thread', 'See what broke overnight. Say so.', '.chat');
  await fetch('p/1/tell', { method: 'POST', body: JSON.stringify({ Drop: { by: 0, epoch: 0, ask: had, why: '' } }) }); need('its time comes by itself', await until(async () => { const r = (await world()).routines[0].runs; return r.length > 1 && !r[1].hand && r[1].ask !== null }, 70000), JSON.stringify((await world()).routines[0].runs))
  await press('Automations', '.side'); await press('See what broke overnight is on', '.page'); need('it can rest', await until(async () => !(await world()).routines[0].on)); await sees('and says so', 'paused', '.page'); await press('See what broke overnight', '.page .routine'); await press('Delete', '.page .top'); await press('Delete', '.dlg .ft'); need('and go', await until(async () => (await world()).routines[0].gone))
  await press('ada', '.caps'); await sees('a captain has its page', 'Delete ada', '.page'); await type('textarea.inp', 'Small steps.'); await press('Save', '.page'); need('what it keeps in mind changes', await until(async () => (await world()).seats[1].words === 'Small steps.')); keep('14-captain')
  await press('Delete', '.page'); await sees('it asks before', 'Delete ada?', '.dlg'); keep('15-sure'); await press('Delete', '.dlg .ft'); need('the captain is gone', await until(() => !has('ada', '.caps'))); await sees('its thread stays', 'fetch the weather', '.thrs')

  // A workflow: written, run, stuck, helped along, and answered.
  await press('Automations', '.side'); await press('New workflow', '.page')
  await type('.inp.code', '# Ship\n## Tests\n'); await sees('a recipe says what is wrong with it', 'Tests says nothing to do', '.page'); need('and cannot be kept like that', $('.page .btns .btn[disabled]')?.textContent === 'Create')
  await type('.inp.code', '# Ship\nNeeds: version\n\n## Tests\n```sh\necho "one"; echo "two $VERSION"; test -e ' + top + '/fine\n```\n\n## Ship it?\nAsk: Ship {version}? {Tests}\nChoices: Ship, Hold\n'); await sees('a good one shows its steps', 'You are asked', '.page'); keep('22-recipe')
  await press('Create', '.page'); await sees('it is on the list', '2 steps', '.page'); await press('Ship', '.page'); await type('[aria-label="Version"]', '1.2'); await press('Run it', '.page')
  await sees('its thread opens and says what is stuck', 'It did not work', '.chat'); await press('All of what Tests said', '.chat'); await sees('with all it said', 'two 1.2', '.chat'); keep('23-run')
  fs.writeFileSync(top + '/fine', ''); await press('Try again', '.chat'); await sees('tried again it goes on to the question', 'Ship 1.2?', '.chat'); await press('Ship', '.chat .opts'); await sees('and is done with your word', 'Done', '.run-head')

  // Letting a phone in: it speaks to the app like any device that has no key.
  await press('Settings', '.foot'); await press('Who gets in', '.setnav'); await sees('no phone gets in before you say so', 'Closed', '.page')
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
  await tell({ Lead: { seat: null, post: { name: 'mia', model: 'sh:mine', words: '', crew: [], panes: 'none', first: false } } }); const at = (await world()).seats.findIndex(s => s.name === 'mia'); await tell({ Ask: { by: 0, epoch: 0, parent: null, to: at, kind: { Reply: { choices: [] } }, text: 'Pick a color', after: [] } })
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
  await press('Machines', '.setnav'); await sees('it stands under the machines, as connected', 'attic', '.page'); await sees('and that it is there', 'Connected', '.page'); keep('20-machines')
  await press('attic', '.page'); await sees('with who can work there', 'Agents to work with', '.page')
  await press('Rename', '.page'); await type('.dlg input', 'Upstairs'); await press('Rename', '.dlg .ft'); await sees('it goes by the name you give it', 'Upstairs', '.page'); keep('21-machine')
  await press('Disconnect', '.page'); await sees('you can leave it alone for a while', 'Disconnected', '.page'); need('and then nothing goes there', await until(async () => !(await fetch('m/attic/ready')).ok))
  await press('Remove Upstairs', '.page'); await press('Remove', '.dlg .ft'); await sees('and forget it', 'Add a machine', '.page'); need('it is off the list', await until(() => !txt('.page').includes('Upstairs'))); attic.kill()
  await press('Who gets in', '.setnav')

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

  // A project that toron 2.1.0 kept: its log goes on, and no line of it makes the page think that it is an old one.
  const aged = env.HOME + '/code/aged'; fs.mkdirSync(aged + '/.toron', { recursive: true }); fs.writeFileSync(aged + '/.toron/.gitignore', '*\n'); fs.copyFileSync(here + '/trials/toron-2.1.0.log', aged + '/.toron/log')
  for (const a of [['init', '-q'], ['commit', '-q', '--allow-empty', '-m', 'start']]) await new Promise(r => execFile('git', ['-C', aged, ...a], { env }, r))
  await fetch('wish', { method: 'POST', body: JSON.stringify({ Folder: { path: aged } }) }); await sees('a project of an older toron shows what was said there', 'Add an option -l', '.thrs'); await wait(1800)
  need('and the page is not taken for an old one', !errors.length, errors[0]?.slice(0, 200))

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
// Ctrl-C in the terminal of the app ends the app, and nothing it has started.
const doors = JSON.parse(fs.readFileSync(env.TORON_HOME + '/projects', 'utf8')).projects.map(p => fs.readFileSync(p.path + '/.toron/door', 'utf8').split(' '))
const door = ([p, k], at, o = {}) => real(`http://localhost:${p}/${at}`, { ...o, headers: { authorization: 'Bearer ' + k } })
const over = new Promise(r => hub.on('exit', r)); process.kill(-hub.pid, 'SIGINT'); await Promise.race([over, wait(4000)]); await wait(300)
need('Ctrl-C ends the app', hub.exitCode !== null); for (const x of doors) need('and its projects go on', await door(x, 'world').then(r => r.ok, () => false))
for (const x of doors) await door(x, 'down', { method: 'POST', body: '' }).catch(() => {})
execFile('/usr/bin/tmux', ['kill-server'], { env }, () => {}); await wait(300)
console.log(bad ? `${bad} wrong` : 'all of it works', top)
process.exit(bad ? 1 : 0)
