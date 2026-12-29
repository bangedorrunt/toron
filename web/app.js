// The page's half of toron: it keeps the browser's nodes in step with the tree the app draws, says
// what happened where, and carries lines between the app and the daemons. What anything means is
// not decided here; how it moves is in `touch.js`.
import { ICONS } from './icons.js'
import { move, moves } from './touch.js'

const enc = new TextEncoder(), dec = new TextDecoder()

// ---- the tree -----------------------------------------------------------------------------------

export function make(node) {
  if (typeof node === 'string') return document.createTextNode(node)
  const [tag, attrs, kids] = node
  const el = document.createElement(tag)
  for (const kid of kids) el.append(make(kid))
  for (const name in attrs) set(el, name, attrs[name])
  if ('flow' in attrs) flow(el)
  return el
}

// Classes that say how something moves right now; the app knows nothing of them.
const OURS = ['down', 'held', 'snap', 'out', 'slid']

function set(el, name, value) {
  if (name === 'value' && el.tagName !== 'OPTION') { if (el.value !== value) el.value = value ?? '' }
  else if (name === 'html') {
    el.innerHTML = value ?? ''; el.whole = true
    if (/<pre/.test(value)) for (const pre of el.querySelectorAll('pre')) pre.append(Object.assign(document.createElement('button'), { className: 'copy', title: 'Copy', ariaLabel: 'Copy this code', innerHTML: `<svg viewBox="0 0 24 24">${ICONS.copy}</svg>` }))
  }
  else if (name === 'icon') { el.innerHTML = `<svg viewBox="0 0 24 24">${ICONS[value] ?? ''}</svg>`; el.whole = true; el.setAttribute(name, value) }
  // A moment by the clocks here, and the places whose clocks there are.
  else if (name === 'moment') { el.dataset.at = value ?? ''; el.textContent = moment(+value); el.whole = true }
  else if (name === 'zones') { for (const zone of Intl.supportedValuesOf?.('timeZone') ?? []) el.append(Object.assign(document.createElement('option'), { value: zone })); el.whole = true }
  else if (name === 'class') el.className = [value ?? '', ...OURS.filter(c => el.classList.contains(c))].join(' ')
  else if (name === 'selected') el.selected = value !== null
  else if (value === null) el.removeAttribute(name)
  else el.setAttribute(name, value)
}

function moment(at) {
  const then = new Date(at), day = d => Math.round(new Date(d.getFullYear(), d.getMonth(), d.getDate(), 12) / 864e5), off = day(then) - day(new Date())
  const time = then.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })
  const name = off === 0 ? 'today' : off === 1 ? 'tomorrow' : off === -1 ? 'yesterday' : off > 1 && off < 7 ? then.toLocaleDateString('en', { weekday: 'long' }) : then.toLocaleDateString([], { day: 'numeric', month: 'short', ...then.getFullYear() !== new Date().getFullYear() && { year: 'numeric' } })
  return `${name}, ${time}`
}

// Words that have just been written come in one after the other.
function flow(el) {
  let n = 0
  const walk = at => {
    for (const kid of [...at.childNodes]) {
      if (kid.nodeType === 1) { if (kid.tagName !== 'PRE' && kid.tagName !== 'TABLE') walk(kid); continue }
      const parts = kid.data.split(/(\s+)/)
      if (n > 400 || parts.length < 2 && !kid.data.trim()) continue
      kid.replaceWith(...parts.map(p => p.trim() ? Object.assign(document.createElement('span'), { className: 'w', textContent: p, style: `--n:${n++}` }) : p))
    }
  }
  if (!move.calm()) walk(el)
}

export function apply(root, changes) {
  for (const [op, place, a, b] of changes) {
    const at = place.reduce((n, i) => n.childNodes[i], root)
    if (op === 't') at.data = a
    else if (op === 'a') set(at, a, b)
    else if (op === 'r') { const now = make(a); at.replaceWith(now); move.left(at) }
    else {
      const old = [...at.childNodes], now = a.map(k => typeof k === 'number' ? old[k] : make(k))
      const stay = new Set(now)
      for (const n of old) if (!stay.has(n)) { n.remove(); move.left(n) }
      now.forEach((n, i) => { if (at.childNodes[i] !== n) at.insertBefore(n, at.childNodes[i] ?? null) })
    }
  }
}

function place(root, node) {
  const out = []
  for (let n = node; n !== root; n = n.parentNode) {
    if (!n) return null
    if (n.whole) out.length = 0
    out.unshift([...n.parentNode.childNodes].indexOf(n))
  }
  return out
}

// ---- the app ------------------------------------------------------------------------------------

/// `out` gets what the app asks of a daemon; the other hooks are set on what this gives back.
export async function open(wasm, root, out) {
  const { instance: { exports: e } } = await WebAssembly.instantiate(wasm, {})
  e.__wasm_call_ctors?.()
  const app = e.page_open(), came = Date.now()
  const lend = (texts, use) => {
    const held = texts.map(t => { const b = enc.encode(t), p = e.blood_alloc(b.length || 1, 16) >>> 0; new Uint8Array(e.memory.buffer, p, b.length).set(b); return [p, b.length] })
    try { return use(...held.flat()) } finally { for (const [p, n] of held) e.blood_free(p, n || 1) }
  }
  const read = n => {
    if (!n) return ''
    const p = e.blood_alloc(n, 16) >>> 0
    try { e.page_read(app, p, n); return dec.decode(new Uint8Array(e.memory.buffer, p, n)) } finally { e.blood_free(p, n) }
  }
  let due = false, needs = 0, over = -1, kept
  const flush = () => {
    for (let n; (n = e.page_take(app));) out(JSON.parse(read(n)))
    const now = read(e.page_keep(app))
    if (now !== kept) page.keep?.(kept = now)
  }
  const draw = () => {
    due = false
    e.page_clock(app, Date.now())
    const changes = JSON.parse(read(e.page_change(app)))
    for (const t of root.querySelectorAll('time[data-at]')) { const now = moment(+t.dataset.at); if (t.textContent !== now) t.textContent = now }
    // What stands there for a moment only is looked at again when that is over.
    for (const n of root.querySelectorAll('[data-until]')) if (n.until !== n.dataset.until) { n.until = n.dataset.until; setTimeout(soon, 5100) }
    if (changes.length) { const after = page.before?.(); apply(root, changes); after?.() }
    flush()
    page.drawn?.()
    page.streams?.(read(e.page_streams(app)).split('\n').filter(Boolean))
    const now = e.page_needs(app)
    if (now !== needs) { page.needs?.(now, now > needs); needs = now }
    // What was over when the page came is no news.
    const done = e.page_over(app)
    if (over >= 0 && done > over && Date.now() - came > 5000) { const said = read(e.page_ended(app)); if (said) page.ended?.(JSON.parse(said)) }
    over = done
  }
  const soon = () => { if (!due) { due = true; requestAnimationFrame(draw) } }
  const tell = (name, ...texts) => { const said = !!lend(texts, (...a) => e['page_' + name](app, ...a)); soon(); return said }
  const clock = Intl.DateTimeFormat([], { hour: 'numeric' }).resolvedOptions()
  // How far the clocks are ahead, and each change of that in the next ten years.
  const ahead = ms => -60 * new Date(ms).getTimezoneOffset(), turns = []
  for (let d = -1, was; d < 3653; d++, was = turns.at(-1)[1]) { let b = Date.now() + d * 864e5, a = b - 864e5; const now = ahead(b); if (now === was) continue; while (d >= 0 && b - a > 1000) { const c = (a + b) / 2; if (ahead(c) === now) b = c; else a = c }; turns.push([Math.floor(b / 1000), now]) }
  tell('zone', clock.timeZone ?? '', clock.hour12 ? '12' : '24', turns.map(t => t.join(' ')).join())
  const page = {
    draw,
    clock: soon,
    feed: line => tell('feed', line),
    hear: (path, line) => tell('hear', path, line),
    polled: (path, text) => tell('polled', path, text),
    beside: text => tell('beside', text),
    kept: text => tell('kept', text),
    reply(id, ok, text) { lend([text], (p, n) => e.page_reply(app, id, ok, p, n)); soon() },
    called: link => read(lend([link], (p, n) => e.page_called(app, p, n))),
    spot: () => read(e.page_spot(app)),
    polls: () => read(e.page_polls(app)).split('\n').filter(Boolean),
    call: () => { const said = read(e.page_call(app)); return said ? JSON.parse(said) : null },
    event(name, target, value = '') {
      e.page_clock(app, Date.now())
      const at = target && place(root, target)
      if (target && !at) return false
      const took = !!lend([name, JSON.stringify(at ?? []), value], (...a) => e.page_event(app, ...a))
      if (took) { const words = read(e.page_copies(app)); if (words) page.copy?.(words); flush(); soon() }
      return took
    },
  }
  return page
}

// ---- hands on it --------------------------------------------------------------------------------

// Files that are pasted, dropped or picked, and very long text, are kept by the daemon; the field gets
// the words that speak of them.
const LONG = 6000
async function attach(field, files, tell) {
  const to = field.closest('.comp').querySelector('[data-attach]').dataset.attach
  for (const file of files) {
    const name = (file.name || 'file').replace(/[^\w.-]/g, '_')
    const res = await fetch(`${to}/files/${name}`, { method: 'POST', body: file }).catch(() => null)
    if (!res?.ok) { tell(!res ? 'toron does not answer. The file is not attached.' : res.status === 413 ? `${file.name} is too big: 20 MB is the most.` : await res.text()); continue }
    const word = await res.text(), at = field.selectionEnd ?? field.value.length, text = field.value
    const put = (at && text[at - 1] !== '\n' ? '\n' : '') + word + '\n'
    field.value = text.slice(0, at) + put + text.slice(at)
    field.selectionStart = field.selectionEnd = at + put.length
    field.dispatchEvent(new Event('input', { bubbles: true }))
  }
  field.focus()
}

// Writes words where the cursor is.
function put_in(field, words) {
  const at = field.selectionStart ?? field.value.length, to = field.selectionEnd ?? at
  field.value = field.value.slice(0, at) + words + field.value.slice(to)
  field.selectionStart = field.selectionEnd = at + words.length
  field.dispatchEvent(new Event('input', { bubbles: true }))
}

// A key as the app names it: `n`, `mod+k`, `shift+ArrowUp`.
const named = ev => (ev.metaKey || ev.ctrlKey ? 'mod+' : '') + (ev.altKey ? 'alt+' : '') + (ev.shiftKey && (ev.key.length > 1 || ev.metaKey || ev.ctrlKey) ? 'shift+' : '') + (ev.key.length === 1 && (ev.metaKey || ev.ctrlKey) ? ev.key.toLowerCase() : ev.key)

// The words an answer or a piece of code is made of go to the clipboard; the button says so for a moment.
async function copied(b) {
  const from = b.matches('.copy') ? b.parentNode.querySelector('code') ?? b.parentNode : b.closest('.msg').querySelector('.md')
  try { await navigator.clipboard.writeText(from.innerText ?? from.textContent) } catch { return }
  b.classList.add('done'); setTimeout(() => b.classList.remove('done'), 1200)
}

// What is marked in an answer, or all of it, goes into the field as a quote, above what stands there.
let marked = ''
document.addEventListener('selectionchange', () => { const s = document.getSelection(), at = s?.anchorNode?.parentElement?.closest('.msg'); if (at && String(s).trim()) marked = { at, text: String(s) } })
function quoted(b, root, app) {
  const at = b.closest('.msg'), said = marked.at === at ? marked.text : at.querySelector('.md').innerText ?? at.querySelector('.md').textContent, field = root.querySelector('.compose textarea')
  marked = ''
  if (!field) return
  field.value = said.trim().slice(0, 4000).split('\n').map(l => `> ${l}`.trimEnd()).join('\n') + '\n\n' + field.value
  app.event('input', field, field.value); field.focus(); field.selectionStart = field.selectionEnd = field.value.length
}

// Reads an answer with a voice of the device itself; a second press ends it.
function read_out(b) {
  const says = globalThis.speechSynthesis
  if (!says) return
  if (says.speaking) return says.cancel()
  const words = new SpeechSynthesisUtterance(b.closest('.msg').querySelector('.md').innerText), here = says.getVoices().filter(v => v.localService)
  words.voice = here.find(v => v.default) ?? here.find(v => v.lang.startsWith(navigator.language.slice(0, 2))) ?? here[0] ?? null
  if (words.voice) says.speak(words)
}

export function listen(root, app, tell = () => {}) {
  const near = el => el.closest?.('.comp')?.querySelector('textarea')
  root.addEventListener('paste', ev => {
    const field = near(ev.target), data = ev.clipboardData
    if (!field || !data) return
    const text = data.getData('text/plain'), files = [...data.files]
    // A link to a thread of this app says which one it is, in words that an agent understands.
    const known = !files.length && /^\S+#thread=\S+$/.test(text.trim()) && app.called(text.trim())
    if (known) { ev.preventDefault(); return put_in(field, known) }
    if (!files.length && text.length > LONG) files.push(new File([text], 'pasted.txt', { type: 'text/plain' }))
    if (!files.length) return
    ev.preventDefault(); attach(field, files, tell)
  })
  root.addEventListener('dragover', ev => { if (near(ev.target)) ev.preventDefault() })
  root.addEventListener('drop', ev => {
    const field = near(ev.target)
    if (field && ev.dataTransfer?.files.length) { ev.preventDefault(); attach(field, [...ev.dataTransfer.files], tell) }
  })
  root.addEventListener('click', ev => {
    const link = ev.target.closest('a[href]')
    if (link) { link.target = '_blank'; link.rel = 'noreferrer'; return }
    const field = ev.target.closest('[data-attach]') && near(ev.target)
    if (field) {
      const pick = Object.assign(document.createElement('input'), { type: 'file', multiple: true })
      pick.addEventListener('change', () => attach(field, [...pick.files], tell))
      return pick.click()
    }
    const copy = ev.target.closest('[data-copy], .copy'), aloud = ev.target.closest('[data-aloud]'), quote = ev.target.closest('[data-quote]')
    if (copy) return copied(copy)
    if (aloud) return read_out(aloud)
    if (quote) return quoted(quote, root, app)
    move.pressed(ev.target.closest('button'))
    const how = ev.metaKey || ev.ctrlKey ? 'mod+click' : ev.shiftKey ? 'shift+click' : ''
    if (how && app.event(how, ev.target) || app.event('click', ev.target)) ev.preventDefault()
  })
  // An `@` after a space names something: once that is picked, you go on typing where you were.
  root.addEventListener('input', ev => {
    const el = ev.target
    app.event('input', el, el.value)
    if (el.tagName === 'TEXTAREA' && ev.data === '@' && /(^|\s)@$/.test(el.value.slice(0, el.selectionStart))) app.event('mention', el)
    // A `/` alone asks what can be done from here.
    if (el.tagName === 'TEXTAREA' && ev.data === '/' && el.value === '/') app.event('slash', el)
  })
  // A field of the settings counts once you leave it.
  root.addEventListener('change', ev => { if (ev.target.matches('input, textarea')) app.event('change', ev.target, ev.target.value) })
  addEventListener('keydown', ev => {
    if (ev.isComposing) return
    // A key you are choosing for something is not pressed for anything else.
    if (root.querySelector('.keycap.on')) { if (!/^(Shift|Control|Alt|Meta)$/.test(ev.key)) { app.event('key', null, named(ev)); ev.preventDefault() }; return }
    const typing = /^(INPUT|TEXTAREA|SELECT)$/.test(ev.target.tagName)
    // On a touch keyboard Enter is a new line; there is a button to send with.
    const line = ev.key === 'Enter' && ev.target.tagName === 'TEXTAREA' && !move.keys()
    const mod = ev.metaKey || ev.ctrlKey
    if (typing && ev.key === 'Enter' && mod) { if (app.event('mod+Enter', ev.target)) ev.preventDefault(); return }
    if (typing && ev.key.length > 1 && !ev.shiftKey && !line && app.event(ev.key, ev.target)) return ev.preventDefault()
    if (typing && ev.key === 'Escape') { if (app.event('key', null, 'Escape')) ev.preventDefault(); else ev.target.blur(); return }
    const key = named(ev)
    if (ev.key === 'Enter' && ev.target.tagName === 'BUTTON') return
    if ((!typing || key.startsWith('mod+')) && app.event('key', null, key)) ev.preventDefault()
  })
  // The list of the last threads stays for as long as its key is held.
  addEventListener('keyup', ev => { if (/^(Control|Meta|Alt)$/.test(ev.key)) app.event('key', null, 'lift') })
}

// ---- the daemons --------------------------------------------------------------------------------

// Reads whole lines from `path` until it ends.
async function read(path, signal, each) {
  const res = await fetch(path, { signal })
  if (!res.ok) return res.status
  const lines = res.body.pipeThrough(new TextDecoderStream()).getReader()
  for (let rest = ''; ;) {
    const { value, done } = await lines.read()
    if (done) return 200
    const parts = (rest + value).split('\n')
    rest = parts.pop()
    parts.forEach(each)
  }
}

const pause = ms => new Promise(go => setTimeout(go, ms))

// What a device calls itself when it asks to be let in.
const device = () => /iPhone|iPad|Android|Mac|Windows|Linux/.exec(navigator.userAgent)?.[0] ?? 'A device'

const enter = async code => { const res = await fetch('enter', { method: 'POST', body: JSON.stringify({ code, name: device() }) }).catch(() => null); return res?.ok ? '' : res ? await res.text() : 'toron does not answer.' }

// A page that was not let in asks for the code; one that was scanned brings it along.
async function let_in() {
  const brought = /^#pair=(\w+)$/.exec(location.hash)?.[1]
  if (brought) history.replaceState(null, '', location.pathname)
  let why = brought ? await enter(brought) : ''
  if (brought && !why) return
  const at = document.body.appendChild(make(['div', { class: 'veil lock' }, [['form', { class: 'dlg g thick', 'aria-label': 'Let this device in' }, [
    ['div', { class: 'bd mid' }, [['b', {}, ['Let this device in']], ['p', { class: 'mute' }, ['On the machine that runs toron, open Settings, Phone, and add a phone. Type the code it shows.']],
      ['input', { class: 'inp', 'aria-label': 'Code', autocomplete: 'one-time-code', autocapitalize: 'characters', spellcheck: 'false', placeholder: 'XXXX XXXX' }, []], ['p', { class: 'why', role: 'alert' }, [why]]]],
    ['div', { class: 'ft' }, [['button', { class: 'btn main' }, ['Let me in']]]]]]]]))
  const field = at.querySelector('input'), said = at.querySelector('.why')
  field.focus()
  await new Promise(done => at.addEventListener('submit', async ev => { ev.preventDefault(); why = await enter(field.value); said.textContent = why; if (!why) done(); else field.select() }))
  at.remove()
}

// Follows every log there is through the one feed, and goes on where it stopped when it is cut off.
async function follow(app, tell, there) {
  for (let tries = 0, lost; ; await pause(Math.min(5000, 300 * ++tries))) {
    const status = await read('feed?at=' + encodeURIComponent(app.spot()), null, line => {
      if (tries) { tries = 0; tell('') }
      there?.(); there = null
      // A line this page cannot follow is of another build: then there is another page too.
      if (!app.feed(line)) lost ??= setTimeout(() => location.reload(), 1500)
    }).catch(() => 0)
    if (status === 401) { tell(''); await let_in(); tries = 0; continue }
    if (tries > 2) tell('toron does not answer. Work goes on without this page; it looks again by itself.')
  }
}

// Follows what the agents on screen do, for as long as they are.
function follows(app) {
  const all = new Map()
  return paths => {
    for (const [path, stop] of all) if (!paths.includes(path)) { stop.abort(); all.delete(path) }
    for (const path of paths) {
      if (all.has(path)) continue
      const stop = new AbortController(), { signal } = stop
      all.set(path, stop)
      ;(async () => {
        for (let next = 0; !signal.aborted; await pause(1000)) {
          await read(`${path}?from=${next}`, signal, line => {
            if (signal.aborted) return
            next += enc.encode(line).length + 1
            app.hear(path, line)
          }).catch(() => {})
        }
      })()
    }
  }
}

// Asks a daemon and brings its answer back. A word may have arrived although the link broke on it, so
// it goes again under the same name, which counts once.
async function ask(app, { id, path, body }) {
  const said = path.endsWith('/tell'), url = said ? `${path}?once=${[...crypto.getRandomValues(new Uint32Array(3))].join('-')}` : path
  let res
  // A project that is just coming up answers 503 until it is there.
  for (let k = 0; (!res || res.status === 503) && k < (said || body === null ? 8 : 1); k++) {
    if (k) await pause(250 * k)
    res = await fetch(url, body === null ? {} : { method: 'POST', body }).catch(() => null)
  }
  app.reply(id, !!res?.ok, (await res?.text().catch(() => ''))?.trim() ?? '')
}

// ---- together -----------------------------------------------------------------------------------

if (typeof document !== 'undefined' && document.body?.dataset.toron !== 'off') {
  const root = document.body.appendChild(document.createElement('div'))
  const down = document.body.appendChild(document.createElement('div'))
  down.className = 'off-line'; down.setAttribute('role', 'status')
  const tell = why => { if (down.textContent !== why) down.textContent = why }
  let app
  app = await open(await (await fetch('app.wasm')).arrayBuffer(), root, x => ask(app, x))
  // Drafts and how you like it stay in this browser, if it lets them.
  const store = use => { try { return use(localStorage) } catch { return null } }
  const was = store(s => s.getItem('toron'))
  if (was) app.kept(was)
  app.keep = text => store(s => s.setItem('toron', text))
  app.copy = text => navigator.clipboard?.writeText(text[0] === '#' ? location.origin + location.pathname + text : text).catch(() => {})
  // An address of this app can lead to one of its threads.
  const lead = () => { if (/^#thread=/.test(location.hash)) { const to = location.hash; history.replaceState(history.state, '', location.pathname); app.event('open', null, to) } }
  addEventListener('hashchange', lead); lead()
  // Another window of this browser wrote there: this one goes on from that, so that neither undoes the other's.
  addEventListener('storage', ev => { if (ev.key === 'toron' && ev.newValue) app.beside(ev.newValue) })
  // A question for you shows on the tab, and as a notice when you look elsewhere.
  app.needs = (n, more) => {
    document.title = n ? `(${n}) toron` : 'toron'
    navigator.setAppBadge?.(n).catch(() => {})
    const said = more && !rung && document.hidden && globalThis.Notification?.permission === 'granted' && app.call()
    if (said) { shown = [new Notification(said[0], { body: said[1], tag: 'needs' }), said.join()]; shown[0].onclick = () => focus() }
    // One that you answered elsewhere asks for nothing any more, here and on a phone.
    else if (shown && app.call()?.join() !== shown[1]) { shown[0].close(); shown = null }
    if (!n) navigator.serviceWorker?.getRegistration().then(r => r?.getNotifications({ tag: 'needs' })).then(all => all?.forEach(x => x.close())).catch(() => {})
  }
  let shown = null
  // The browser is asked for that once you have sent something, when it is clear what for, or on the switch.
  addEventListener('click', ev => {
    const wants = ev.target.closest?.('.go') && app.call() || ev.target.closest?.('[aria-label="Tell me"] .tab')
    if (wants) setTimeout(async () => { if (globalThis.Notification?.permission === 'default' && wish()) await Notification.requestPermission(); rings() }, 0)
  })
  const wish = () => root.dataset.tell !== 'off'
  app.ended = said => { if (document.hidden && globalThis.Notification?.permission === 'granted') new Notification(said[0], { body: said[1], tag: 'done' }).onclick = () => focus() }
  // A phone is rung through its maker, also when no page is open there: `sw.js` then says what for.
  let rung = false
  const rings = async () => {
    if (!navigator.serviceWorker || !globalThis.PushManager) return
    const key = await fetch('alerts').then(r => r.ok ? r.text() : '').catch(() => '')
    if (!key) return
    const on = Notification.permission === 'granted' && wish(), at = (await navigator.serviceWorker.register('sw.js'), await navigator.serviceWorker.ready).pushManager
    let to = await at.getSubscription()
    if (on && !to) to = await at.subscribe({ userVisibleOnly: true, applicationServerKey: key })
    if (!on && to) { await to.unsubscribe(); to = null }
    rung = !!to
    await fetch('alerts', { method: 'POST', body: JSON.stringify({ at: to?.endpoint ?? '', all: root.dataset.tell === 'all' }) })
  }
  app.streams = follows(app)
  moves(root, app)
  listen(root, app, why => { tell(why); setTimeout(() => tell(''), 6000) })
  app.draw()
  follow(app, tell, () => rings().catch(() => {}))
  setInterval(app.clock, 10000)
  ;(async () => {
    const under = new Set()
    for (; ; await pause(2000)) {
      // Out of sight only what tells whether something needs you is asked for.
      for (const path of app.polls()) if (!under.has(path) && (!document.hidden || path.endsWith('/world?at'))) { under.add(path); fetch(path, { signal: AbortSignal.timeout(15000) }).then(async res => { if (res.ok) app.polled(path, await res.text()) }).catch(() => {}).finally(() => under.delete(path)) }
    }
  })()
}
