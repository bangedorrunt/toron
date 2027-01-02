// The page's half of toron: it keeps the browser's nodes in step with the tree the app draws, says
// what happened where, and carries lines between the app and the daemons. What anything means is
// not decided here; how it moves is in `touch.js`, how a thread is read in `read.js`,
// what can be done with what was said in `said.js`, how you write in `write.js`, how you like it in `like.js`,
// and what is still here when toron is away in `had.js`.
import { ICONS } from './icons.js'
import { move, moves } from './touch.js'
import { reads } from './read.js'
import { edge, edits, writes } from './write.js'
import { laid, says } from './said.js'
import { likes } from './like.js'
import { had, keeps } from './had.js'

const enc = new TextEncoder(), dec = new TextDecoder()

// ---- the tree -----------------------------------------------------------------------------------

/// Where a selection stands after the model changed a field's words.
export function caret(was, now, start, end, dir = 'none') {
  if (was === now) return [start, end, dir]
  if (start === 0 && end === 0 && was === '') return [now.length, now.length, dir]
  if (start >= was.length && end >= was.length) return [now.length, now.length, dir]
  if (now.startsWith(was.slice(0, start))) return [start, Math.min(now.length, end), dir]
  if (now.endsWith(was.slice(end))) {
    return [Math.max(0, now.length - (was.length - start)), Math.max(0, now.length - (was.length - end)), dir]
  }
  return [now.length, now.length, dir]
}

export function make(node) {
  if (typeof node === 'string') return document.createTextNode(node)
  const [tag, attrs, kids] = node
  const el = document.createElement(tag)
  for (const kid of kids) el.append(make(kid))
  // Set `html` last: its entry animation needs every other attribute, notably `flow`, already there.
  for (const name in attrs) if (name !== 'html') set(el, name, attrs[name])
  if ('html' in attrs) set(el, 'html', attrs.html)
  return el
}

// Classes that say how something moves right now; the app knows nothing of them.
const OURS = ['down', 'held', 'snap', 'out', 'slid', 'here', 'up', 'near', 'drop']

function set(el, name, value) {
  if (name === 'value' && el.tagName !== 'OPTION') { if (el.value !== value) el.value = value ?? '' }
  else if (name === 'html') { const more = laid(el, value ?? ''); el.whole = true; if (more.length && el.hasAttribute('flow')) flow({ childNodes: more }) }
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
      if (kid.nodeType === 1) { if (!kid.matches('pre, table, svg, math, .cap')) walk(kid); continue }
      if (n > 400 || !kid.data.trim()) continue
      kid.replaceWith(...kid.data.split(/(\s+)/).map(p => p.trim() ? Object.assign(document.createElement('span'), { className: 'w', textContent: p, style: `--n:${n++}` }) : p))
    }
  }
  if (!move.calm()) walk(el)
}

/// This window's id, kept by this window alone across a reload.
export const screen_id = tab => {
  const had = tab(s => s.getItem('toron screen'))
  if (had) return had
  const made = [...crypto.getRandomValues(new Uint32Array(3))].join('-')
  tab(s => s.setItem('toron screen', made))
  return made
}

/// What holds the focus before a drawing changes the nodes.
export function focus_held(root, at) {
  if (!at || !root.contains(at)) return null
  if (at.matches?.('textarea, input')) {
    let start = null, end = null
    try { start = at.selectionStart; end = at.selectionEnd } catch {}
    return { at, value: at.value, start, end, dir: at.selectionDirection ?? 'none', label: at.getAttribute('aria-label') }
  }
  if (at.matches?.('[data-row-chip]')) return { at, chip: at.getAttribute('data-row-chip') }
  return null
}

/// Brings the focus to the same field or row part after the nodes were changed.
export function focus_restored(root, held) {
  if (!held) return
  if (held.chip != null) {
    const now = root.querySelector(`[data-row-chip="${held.chip}"]`)
    // A node that stayed in the tree may now stand for another part.
    if (now && now !== held.at && (!held.at.isConnected || held.at.getAttribute('data-row-chip') !== held.chip)) now.focus({ preventScroll: true })
    return
  }
  const now = held.at.isConnected ? held.at : [...root.querySelectorAll('textarea, input')].find(n => n.getAttribute('aria-label') === held.label)
  const replaced = now !== held.at
  if (now && (!document.activeElement || document.activeElement === document.body)) now.focus({ preventScroll: true })
  if (now && held.start != null && (replaced || now.value !== held.value)) {
    const [start, end, dir] = caret(held.value, now.value, held.start, held.end ?? held.start, held.dir)
    try { now.setSelectionRange(start, end, dir) } catch {}
  }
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
    // It was taken off the page by what the same press did.
    if (!n?.parentNode) return null
    if (n.whole) out.length = 0
    out.unshift([...n.parentNode.childNodes].indexOf(n))
  }
  return out
}

// ---- the app ------------------------------------------------------------------------------------

/// `out` gets what the app asks of a daemon; the other hooks are set on what this gives back. `broke` hears why the app
/// ended, if it does: what it says after that is worth nothing, so it is asked for nothing more.
export async function open(wasm, root, out, broke) {
  const { instance: { exports } } = await WebAssembly.instantiate(wasm, {}), e = {}
  let ended = null
  for (const [name, x] of Object.entries(exports)) e[name] = typeof x !== 'function' ? x : (...a) => {
    if (ended) throw ended
    try { return x(...a) } catch (why) { broke?.(ended = why, true); throw why }
  }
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
  let due = false, needs = 0, over = -1
  const flush = () => {
    for (let n; (n = e.page_take(app));) out(JSON.parse(read(n)))
    const mine = read(e.page_keep(app))
    if (mine) page.keep?.(JSON.parse(mine))
  }
  let set_menu = false
  const draw = () => {
    due = false
    e.page_clock(app, Date.now())
    const changes = JSON.parse(read(e.page_change(app)))
    for (const t of root.querySelectorAll('time[data-at]')) { const now = moment(+t.dataset.at); if (t.textContent !== now) t.textContent = now }
    // What stands there for a moment only is looked at again when that is over.
    for (const n of root.querySelectorAll('[data-until]')) if (n.until !== n.dataset.until) { n.until = n.dataset.until; setTimeout(soon, 5100) }
    // A drawing never takes the focus, the cursor or a letter from the field you are in. When a
    // field or a row part has to be put in another one's place, the focus and the cursor go there in this step.
    const held = changes.length ? focus_held(root, document.activeElement) : null
    if (changes.length) { const after = page.before?.(); apply(root, changes); after?.() }
    // On a phone the settings menu is an overlay over the page; choosing a tab must bring its words back to the top.
    const menu = !!root.querySelector('.sets.menu-of')
    if (set_menu && !menu) root.querySelector('.sets .scroll')?.scrollTo?.(0, 0)
    set_menu = menu
    focus_restored(root, held)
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
  globalThis.drawn = draw
  // A page that nobody sees gets no frames, and has to call you all the same.
  const soon = () => { if (!due) { due = true; document.hidden ? setTimeout(draw, 100) : requestAnimationFrame(draw) } }
  // A key or paste must never write into a field that still shows what the model replaced a moment ago.
  let composing = false
  root.addEventListener('compositionstart', () => { composing = true }, true)
  root.addEventListener('compositionend', () => { composing = false }, true)
  root.addEventListener('beforeinput', ev => { if (composing || ev.isComposing) return; if (due) draw() }, true)
  root.addEventListener('paste', () => { if (!composing && due) draw() }, true)
  document.addEventListener('visibilitychange', () => { e.page_sight(app, !document.hidden); if (due) draw(); else soon() })
  e.page_sight(app, !document.hidden)
  const tell = (name, ...texts) => { const said = !!lend(texts, (...a) => e['page_' + name](app, ...a)); soon(); return said }
  const clock = Intl.DateTimeFormat([], { hour: 'numeric' }).resolvedOptions()
  // How far the clocks are ahead, and each change of that in the next ten years.
  const ahead = ms => -60 * new Date(ms).getTimezoneOffset(), turns = []
  for (let d = -1, was; d < 3653; d++, was = turns.at(-1)[1]) { let b = Date.now() + d * 864e5, a = b - 864e5; const now = ahead(b); if (now === was) continue; while (d >= 0 && b - a > 1000) { const c = (a + b) / 2; if (ahead(c) === now) b = c; else a = c }; turns.push([Math.floor(b / 1000), now]) }
  tell('zone', clock.timeZone ?? '', (clock.hour12 ? '12' : '24') + (/Mac|iP(hone|ad)/.test(navigator.platform) ? ' apple' : ''), turns.map(t => t.join(' ')).join())
  const page = {
    draw,
    clock: soon,
    feed: line => tell('feed', line),
    hear: (path, line) => tell('hear', path, line),
    polled: (path, text) => tell('polled', path, text),
    beside: text => tell('beside', text),
    kept: text => tell('kept', text),
    made: build => tell('made', build),
    from: host => tell('from', host),
    recall: text => tell('recall', text),
    saved: () => read(e.page_saved(app)),
    reply(id, ok, status, text) { lend([text], (p, n) => e.page_reply(app, id, ok, p, n, status)); soon() },
    known: link => JSON.parse(read(lend([link], (p, n) => e.page_known(app, p, n)))),
    written: html => read(lend([html], (p, n) => e.page_written(app, p, n))),
    table: (html, how) => read(lend([html, how], (p, n, q, m) => e.page_table(app, p, n, q, m))),
    called: link => read(lend([link], (p, n) => e.page_called(app, p, n))),
    writes: (text, from, to, how) => { const said = read(lend([text, how], (p, n, q, m) => e.page_writes(app, p, n, from, to, q, m))); return said ? JSON.parse(said) : null },
    spot: () => read(e.page_spot(app)),
    polls: () => read(e.page_polls(app)).split('\n').filter(Boolean),
    call: () => { const said = read(e.page_call(app)); return said ? JSON.parse(said) : null },
    event(name, target, value = '', caret = 0) {
      e.page_clock(app, Date.now())
      const at = target && place(root, target)
      if (target && !at) return false
      const took = !!lend([name, JSON.stringify(at ?? []), value], (...a) => e.page_event(app, ...a, caret))
      if (took) { const words = read(e.page_copies(app)); if (words) page.copy?.(words); flush(); soon() }
      return took
    },
  }
  return page
}

// ---- hands on it --------------------------------------------------------------------------------

// A key as the app names it: `n`, `mod+k`, `shift+ArrowUp`.
// With Shift or Alt a number is another sign on many keyboards.
// US Mac Option+Shift types a glyph while holding the letter's own key (t3code keybindingMatching).
const MAC_OPTION = {
  'å': 'a', '´': 'e', 'ˆ': 'i', '˜': 'n', '¨': 'u',
  '∫': 'b', 'ç': 'c', '∂': 'd', 'ƒ': 'f', '©': 'g', '˙': 'h', '∆': 'j', '˚': 'k', '¬': 'l', 'µ': 'm',
  'ø': 'o', 'π': 'p', 'œ': 'q', '®': 'r', 'ß': 's', '†': 't', '√': 'v', '∑': 'w', '≈': 'x', '¥': 'y', 'Ω': 'z',
  'Å': 'a', 'ı': 'b', 'Ç': 'c', 'Î': 'd', 'Ï': 'f', '˝': 'g', 'Ó': 'h', 'Ô': 'j', '\uf8ff': 'k', 'Ò': 'l',
  'Â': 'm', 'Ø': 'o', '∏': 'p', 'Œ': 'q', '‰': 'r', 'Í': 's', 'ˇ': 't', '◊': 'v', '„': 'w', '˛': 'x', 'Á': 'y', '¸': 'z'
}
const DVORAK_SYMBOL = { KeyQ: "'", KeyW: ',', KeyE: '.', KeyZ: ';', KeyM: ',' }
const PUNCT = new Set(["'", ',', '.', ';', '[', ']', '\\', '`', '-', '=', '/'])
export const named = ev => {
  const mod = ev.metaKey || ev.ctrlKey
  const option = ev.altKey ? MAC_OPTION[ev.key] : undefined
  if (option && ev.code === 'Key' + option.toUpperCase()) {
    return (mod ? 'mod+' : '') + 'alt+' + (ev.shiftKey ? 'shift+' : '') + option
  }
  // A punctuation symbol on a letter key of another layout still reaches that letter.
  if (mod && !ev.altKey && /^Key[A-Z]$/.test(ev.code) && PUNCT.has(ev.key) && DVORAK_SYMBOL[ev.code] !== ev.key) return 'mod+' + ev.code[3].toLowerCase()
  return /^Digit\d$/.test(ev.code) && mod && (ev.shiftKey || ev.altKey) ? 'mod+' + (ev.altKey ? 'alt+' : '') + (ev.shiftKey ? 'shift+' : '') + ev.code[5] : (mod ? 'mod+' : '') + (ev.altKey ? 'alt+' : '') + (ev.shiftKey && (ev.key.length > 1 || mod) ? 'shift+' : '') + (ev.key.length === 1 && mod ? ev.key.toLowerCase() : ev.key)
}

export function listen(root, app) {
  root.addEventListener('click', ev => {
    // A server of a project is on the machine that this page comes from.
    const port = ev.target.closest('a[data-port]')
    if (port) port.href = `http://${location.hostname}:${port.dataset.port}/`
    const link = ev.target.closest('a[href]')
    if (link) { if (link.hasAttribute('download')) return; link.target = '_blank'; link.rel = 'noreferrer'; return }
    if (ev.target.closest('[data-halt], [data-attach]')) return
    move.pressed(ev.target.closest('button'))
    const how = ev.metaKey || ev.ctrlKey ? 'mod+click' : ev.shiftKey ? 'shift+click' : ''
    if (how && app.event(how, ev.target) || app.event('click', ev.target)) ev.preventDefault()
  })
  // An `@` after a space names something: once that is picked, you go on typing where you were.
  root.addEventListener('input', ev => {
    const el = ev.target
    app.event('input', el, el.value)
    const before = el.value.slice(0, el.selectionStart), caret = new TextEncoder().encode(before).length
    if (el.tagName === 'TEXTAREA' && ev.data === '@' && /(^|\s)@$/.test(before)) app.event('mention', el, '', caret)
    // A `/` alone asks what can be done from here.
    if (el.tagName === 'TEXTAREA' && ev.data === '/' && el.value === '/') app.event('slash', el)
    // A letter after `$` offers skills; money like `$5` stays words.
    // Punctuation of CJK, full-width or Arabic writing stands against a name with no space, as a space would.
    const opens = '(?:^|\\s|(?=[\\u3000-\\u303f\\uff00-\\uffef،؛؟۔])[\\p{P}\\p{S}])'
    const dollar = el.tagName === 'TEXTAREA' && /^\p{L}$/u.test(ev.data ?? '') && new RegExp(opens + '\\$\\p{L}$', 'u').test(before)
    if (dollar) app.event('dollar', el, ev.data, caret)
    // Typing `:` and a letter asks for the skills, so `:name ` works even with no finder opened.
    if (el.tagName === 'TEXTAREA' && new RegExp(opens + ':[\\w-]$', 'u').test(before)) app.event('files', el, '')
    const skill = el.tagName === 'TEXTAREA' && ev.data === ' ' && new RegExp(opens + ':([\\w-]+)$', 'u').exec(before.slice(0, -1))
    if (skill) app.event('skill', el, skill[1], caret - 1)
  })
  // A field of the settings counts once you leave it.
  root.addEventListener('change', ev => { if (ev.target.matches('input, textarea')) app.event('change', ev.target, ev.target.value) })
  // Enter ends a waiting picture while painting, whatever holds the focus.
  addEventListener('keydown', ev => {
    if (ev.key !== 'Enter' || ev.target?.closest?.('input')) return
    const top = [...document.querySelectorAll('.big.drawing')].pop()
    if (!top || !top.contains(ev.target)) return
    const go = top.querySelector('.painting [data-paint=done]')
    if (go) { go.click(); ev.preventDefault(); ev.stopPropagation() }
  }, true)
  addEventListener('keydown', ev => {
    if (ev.isComposing) return
    // A key you are choosing for something is not pressed for anything else.
    if (root.querySelector('.keycap.on')) { if (!/^(Shift|Control|Alt|Meta)$/.test(ev.key)) { app.event('key', null, named(ev)); ev.preventDefault() }; return }
    // While the recent threads stand in a list, Tab steps and Enter commits.
    if (document.querySelector('.switcher') && ['Tab', 'Enter'].includes(ev.key) && app.event('key', null, ev.key === 'Tab' && ev.shiftKey ? 'shift+Tab' : ev.key)) return ev.preventDefault()
    // A held key that took a line from Put by does nothing more until it is let go.
    if (ev.repeat && held === ev.key) return ev.preventDefault()
    // With the Put by list open, only Escape, arrows, Enter and mod+Backspace belong to it.
    const aside = document.querySelector('.menu.aside')
    const k = aside && named(ev)
    if (['Escape', 'ArrowUp', 'ArrowDown', 'Enter', 'mod+Backspace'].includes(k) && app.event('key', null, k)) {
      if (k === 'Enter' || k === 'mod+Backspace') held = ev.key
      ev.preventDefault()
      if (k === 'Escape') document.querySelector('.comp textarea')?.focus({ preventScroll: true })
      return
    }
    // Space on a focused part of a thread row lifts or drops it, whether or not it was clicked first.
    if (ev.key === ' ' && ev.target.closest?.('[data-row-chip]') && app.event('rowspace', ev.target)) return ev.preventDefault()
    const typing = /^(INPUT|TEXTAREA|SELECT)$/.test(ev.target.tagName)
    // On a touch keyboard Enter is a new line; there is a button to send with.
    const line = ev.key === 'Enter' && ev.target.tagName === 'TEXTAREA' && !move.keys()
    const mod = ev.metaKey || ev.ctrlKey
    const box = ev.target.matches?.('.comp textarea'), key = named(ev)
    // The numbers of the threads show while that key is held.
    clearTimeout(holds)
    if (/^(Control|Meta)$/.test(ev.key)) holds = setTimeout(() => app.event('key', null, 'hold'), 200)
    if (typing && ev.key === 'Enter' && ev.shiftKey && !mod && app.event('shift+Enter', ev.target)) return ev.preventDefault()
    if (typing && ev.key === 'Enter' && mod) { if (app.event(key, ev.target) || app.event('key', null, key)) ev.preventDefault(); return }
    // Up and down go through the words first.
    const stays = box && /^Arrow(Up|Down)$/.test(ev.key) && !edge(ev.target, ev.key === 'ArrowUp')
    if (typing && ev.key.length > 1 && !ev.shiftKey && !ev.altKey && !line && !stays && app.event(ev.key, ev.target)) return ev.preventDefault()
    if (box && !mod && !ev.altKey && (ev.key === 'Enter' && edits(ev.target, app, 'on') || ev.key === 'Tab' && edits(ev.target, app, ev.shiftKey ? 'out' : 'in'))) return ev.preventDefault()
    const mark = box && ev.target.selectionStart !== ev.target.selectionEnd && { 'mod+b': '**', 'mod+i': '*', 'mod+e': '`' }[key]
    if (mark && edits(ev.target, app, mark)) return ev.preventDefault()
    if (typing && ev.key === 'Escape') { if (app.event('key', null, 'Escape')) ev.preventDefault(); else ev.target.blur(); return }
    if (ev.key === 'Enter' && ev.target.tagName === 'BUTTON') return
    // Page keys and Home reach the timeline when the composer is empty, not the caret in a field.
    if (ev.key === 'Home' && !mod && !ev.altKey && !ev.shiftKey && (!typing || box && box.value === '') && app.event('key', null, 'Home')) return ev.preventDefault()
    // Selected words in a message start find with those words; without them the key is recent threads.
    if (key === 'mod+e' && !typing && !ev.shiftKey && !ev.altKey) {
      const s = getSelection(), picked = s?.toString().replace(/[\r\n]+/g, ' ').trim().slice(0, 200)
      const a = s?.anchorNode?.parentElement?.closest?.('.chat [data-quotes]'), z = s?.focusNode?.parentElement?.closest?.('.chat [data-quotes]')
      if (picked && a && a === z && root.contains(a) && app.event('marked', null, picked)) return ev.preventDefault()
    }
    const free = !typing || /^((mod|alt)\+.|(shift\+)?F\d)/.test(key) && !(key.startsWith('alt+') && ev.key.length === 1)
    // The bound recent shortcut chooses at once; its list shows only if a modifier stays held.
    if (free && app.event('recent', null, key)) {
      ev.preventDefault()
      const mod = ev.ctrlKey ? 'Control' : ev.metaKey ? 'Meta' : ''
      if (!mod) { app.event('key', null, 'recent_commit'); return }
      recent_hold = mod
      recent_pending = true
      clearTimeout(recent_show)
      recent_show = setTimeout(() => { if (recent_pending) app.event('key', null, 'recent_show') }, 200)
      return
    }
    if (free && app.event('key', null, key)) ev.preventDefault()
  })
  // The list of the last threads stays for as long as its key is held.
  let holds = 0, held = '', recent_hold = '', recent_pending = false, recent_show = 0
  const lift = () => { clearTimeout(holds); app.event('key', null, 'lift') }
  const recent_done = () => { recent_pending = false; recent_hold = ''; clearTimeout(recent_show) }
  addEventListener('keyup', ev => {
    if (ev.key === held) held = ''
    if (recent_pending && recent_hold === ev.key) { recent_done(); app.event('key', null, 'recent_commit') }
    if (/^(Control|Meta|Alt)$/.test(ev.key)) lift()
  })
  addEventListener('blur', () => { if (recent_pending) { recent_done(); app.event('key', null, 'recent_cancel') }; lift() })
  addEventListener('pointerdown', () => { if (recent_pending && !document.querySelector('.switcher')) { recent_done(); app.event('key', null, 'recent_cancel') } })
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

// Follows every log there is through the one feed, and goes on where it stopped when it is cut off. `app.heard` is when
// toron last said something, to this page or to the one before it, and `app.up` whether it does now.
async function follow(app, tell, there, gone) {
  let fresh = true
  // toron says something every eight seconds. A line that is quiet for three of those is dead, although it may look open:
  // the machine at its end sleeps, or the net there is another one by now.
  // The first word comes at once.
  let line = null, heard = 0, wake = null, began = false, dead = false
  const quiet = () => { if (line && Date.now() - heard > (began ? 25000 : 10000)) { dead = true; line.abort() } }
  setInterval(quiet, 2000)
  // A device that wakes up looks at once, and does not wait for its turn.
  const now = () => { if (line && Date.now() - heard > 9000) line.abort(); wake?.() }
  addEventListener('online', now); addEventListener('pageshow', now)
  document.addEventListener('visibilitychange', () => { if (!document.hidden) now() })
  const rest = ms => new Promise(go => { const t = setTimeout(go, ms); wake = () => { clearTimeout(t); go() } }).then(() => { wake = null })
  let idle = Date.now()
  const busy = () => { idle = Date.now() }
  addEventListener('keydown', busy, true); addEventListener('pointerdown', busy, true)
  // What was typed in the composer is kept by `app.keep` on every input and put back by `app.kept` on load,
  // so a page that cannot follow the log gives way even while the cursor stands there. Another field
  // with words in it is left until it is left or empty.
  const give_way = () => {
    const at = document.activeElement
    if (!document.hidden && (Date.now() - idle < 1500 || at?.matches?.('textarea, input') && !at.closest('.comp') && at.value !== '')) return setTimeout(give_way, 500)
    location.reload()
  }
  for (let tries = 0, lost; ; await rest(Math.min(5000, 300 * ++tries))) {
    line = new AbortController(); heard = Date.now(); began = dead = false
    const status = await read('feed?at=' + encodeURIComponent(app.spot()), line.signal, said => {
      app.heard = heard = Date.now(); app.up = began = true
      if (tries || fresh) { tries = 0; tell(''); anew(); app.event('sends', null) }
      if (fresh) { fresh = false; there() }
      // A line this page cannot follow is of another build: then there is another page too.
      if (!app.feed(afresh_line(said))) lost ??= setTimeout(give_way, 1500)
    }).catch(() => 0)
    line = null; app.up = false
    // Let in anew it is a device anew, also for whoever rings it.
    if (status === 401) { tell(''); gone(); await let_in(); tries = 0; fresh = true; continue }
    if (dead || tries > 2 || fresh && app.heard) tell(`toron does not answer. ${app.heard ? `This is how it stood ${moment(app.heard)}` : 'Work goes on without this page'}; it looks again by itself.`)
  }
}

// Follows what the agents on screen do, for as long as they are.
function follows(app) {
  const all = new Map()
  let idle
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
            // Half a paragraph that nothing follows shows after a moment.
            if (line.includes('"kind":"more"')) { clearTimeout(idle); idle = setTimeout(app.clock, 850) }
          }).catch(() => {})
        }
      })()
    }
  }
}

// Asks a daemon and brings its answer back. A word may have arrived although the link broke on it, so
// it goes again under the same name, which counts once. What was asked over a line that is dead goes again as soon as there
// is another one.
const under = new Set()
const anew = () => { for (const x of under) x.abort() }
export function tell_url(path, once) {
  const [base, query] = path.split('?')
  return base.endsWith('/tell') ? `${base}?once=${once}${query ? '&' + query : ''}` : path
}

export async function ask(app, { id, path, body, once }) {
  const is_tell = path.split('?')[0].endsWith('/tell')
  const url = tell_url(path, once || [...crypto.getRandomValues(new Uint32Array(3))].join('-'))
  // Words that take longer than a moment are seen on their way.
  if (once) setTimeout(app.clock, 700)
  let res
  // A project that is just coming up answers 503 until it is there. Words of yours are not held on to here: the app
  // keeps them, says that they wait, and has them go again.
  for (let k = 0; (!res || res.status === 503) && k < (once ? res ? 8 : app.up ? 3 : 1 : is_tell || body === null ? 8 : 1); k++) {
    if (k) await pause(250 * k)
    const stop = new AbortController(), late = once && setTimeout(() => stop.abort(), 8000)
    if (once) under.add(stop)
    res = await fetch(url, { signal: stop.signal, ...body === null ? {} : { method: 'POST', body, keepalive: path === 'draft' && body.length < 60_000 } }).catch(() => null)
    clearTimeout(late); under.delete(stop)
  }
  const away = once && (!res || res.status === 503 || res.status === 401)
  app.reply(id, !!res?.ok, res?.status ?? 0, away ? '' : (await res?.text().catch(() => ''))?.trim() ?? '')
  if (away && app.up) setTimeout(() => app.event('sends', null), 1500)
}

// What this browser keeps, each piece under a name of its own: two windows write there, and neither over what the other did.
const MINE = 'toron '
const pieces = s => Object.keys(s).filter(k => k.startsWith(MINE)).map(k => ({ name: k.slice(MINE.length), value: s.getItem(k) }))

// Something here broke. toron writes down what, since nobody looks into the browser of a phone; and where the page cannot
// go on it says so, and opens again at a press with all that this browser keeps.
let told = 0
function broken(why, ends) {
  if (told++ < 5) fetch('broke', { method: 'POST', body: `${ends ? 'it ended' : 'it goes on'}. ${why?.stack ?? why} (${navigator.userAgent})`.slice(0, 2000) }).catch(() => {})
  if (!ends || document.querySelector('.broke')) return
  // What it had may be why.
  had.drop()
  const store = use => { try { return use() } catch { return null } }
  const twice = Date.now() - (store(() => sessionStorage.broke) ?? 0) < 60000
  store(() => sessionStorage.broke = Date.now())
  const at = document.body.appendChild(make(['div', { class: 'veil lock broke' }, [['div', { class: 'dlg g thick', role: 'alertdialog', 'aria-label': 'This page broke' }, [
    ['div', { class: 'bd mid' }, [['b', {}, ['This page broke']], ['p', { class: 'mute' }, ['Your agents work on without it, and what you wrote is kept.' + (twice ? ' It broke twice now. If it does so again, open it without the words you did not send on any of your screens.' : '')]],
      ['details', {}, [['summary', { class: 'faint' }, ['What went wrong']], ['pre', { class: 'pane' }, [String(why?.stack ?? why)]]]]]],
    ['div', { class: 'ft' }, [...twice ? [['button', { class: 'btn', 'data-afresh': '' }, ['Open without my words']]] : [], ['button', { class: 'btn main' }, ['Open it again']]]]]]]]))
  at.addEventListener('click', ev => {
    const b = ev.target.closest('button')
    if (!b) return
    if ('afresh' in b.dataset) {
      store(() => pieces(localStorage).forEach(p => localStorage.removeItem(MINE + p.name)))
      // A new screen id, and a mark for the first state line: what broke the page must not come back from the hub.
      store(() => sessionStorage.removeItem('toron screen'))
      store(() => sessionStorage.setItem('toron afresh', 'yes'))
    }
    location.reload()
  })
  at.querySelector('.main').focus()
}

// On the first state after opening afresh, tell the hub to drop its drafts and take none of them back.
export function afresh_line(said) {
  const store = use => { try { return use(sessionStorage) } catch { return null } }
  if (!store(s => s.getItem('toron afresh'))) return said
  if (said.includes('\n')) return said
  const at = said.indexOf('0 ')
  if (at < 0) return said
  let state
  try { state = JSON.parse(said.slice(at + 2)) } catch { return said }
  if (!state || !Array.isArray(state.drafts)) return said
  const screen = store(s => s.getItem('toron screen')) ?? ''
  for (const d of state.drafts) {
    fetch('draft', { method: 'POST', keepalive: true, body: JSON.stringify({ to: d.to, screen, seq: Date.now(), gone: d.words }) }).catch(() => {})
  }
  store(s => s.removeItem('toron afresh'))
  state.drafts = []
  state.last = null
  return said.slice(0, at + 2) + JSON.stringify(state)
}

// ---- together -----------------------------------------------------------------------------------

if (typeof document !== 'undefined' && document.body?.dataset.toron !== 'off') {
  const root = document.body.appendChild(document.createElement('div'))
  const down = document.body.appendChild(document.createElement('div'))
  down.className = 'off-line'; down.setAttribute('role', 'status')
  const tell = why => { if (down.textContent !== why) down.textContent = why }
  let app
  addEventListener('error', ev => { if (ev.error) broken(ev.error) })
  addEventListener('unhandledrejection', ev => broken(ev.reason))
  app = await open(await (await fetch('app.wasm')).arrayBuffer(), root, x => ask(app, x), broken).catch(why => { broken(why, true); throw why })
  // Drafts and how you like it stay in this browser, if it lets them.
  const store = use => { try { return use(localStorage) } catch { return null } }
  // Each window is one screen of yours, also when this one is opened again; a window's own id is not shared here.
  const tab = use => { try { return use(sessionStorage) } catch { return null } }
  const screen = screen_id(tab)
  app.kept(store(s => s.getItem('toron') ?? JSON.stringify(pieces(s).filter(p => p.name !== 'screen').concat({ name: 'screen', value: screen }))) ?? '[]')
  app.event('screen', null, screen)
  // It opens with what it had, unless that is of another build.
  const build = document.body.dataset.build ?? '', before = build && await had.get()
  app.made(build)
  if (!/^(localhost|127(\.\d+){3}|\[::1\]|.+\.localhost)$/.test(location.hostname)) app.from(location.hostname.replace(/^\[|\]$/g, ''))
  app.heard = before?.build === build && app.recall(before.text) ? before.at : 0
  let spot = null
  const save = () => { if (build && app.heard && spot !== app.spot()) { spot = app.spot(); had.put({ build, at: app.heard, text: app.saved() }) } }
  setInterval(save, 60000)
  document.addEventListener('visibilitychange', () => { if (document.hidden) save() })
  addEventListener('pagehide', save)
  app.keep = all => { for (const p of all) store(s => p.value == null ? s.removeItem(MINE + p.name) : s.setItem(MINE + p.name, p.value)); store(s => s.removeItem('toron')) }
  // Words of a draft go to your other screens a moment after you pause.
  let typed
  root.addEventListener('input', () => { clearTimeout(typed); typed = setTimeout(() => app.event('sends', null), 1600) })
  app.copy = text => navigator.clipboard?.writeText(text[0] === '#' ? location.origin + location.pathname + text : text).catch(() => {})
  // An address of this app can lead to one of its threads, or bring words along for a new one.
  const lead = () => {
    const to = location.hash
    if (!/^#(thread|ask)=/.test(to)) return
    history.replaceState(history.state, '', location.pathname)
    if (to.startsWith('#thread=')) return app.event('open', null, to)
    const said = new URLSearchParams(to.slice(1))
    app.event('linked', null, `${(said.get('in') ?? '').replace(/\s+/g, ' ')}\n${said.get('ask')}`)
  }
  addEventListener('hashchange', lead); lead()
  addEventListener('storage', ev => { if (ev.key?.startsWith(MINE)) app.beside(JSON.stringify({ name: ev.key.slice(MINE.length), value: ev.newValue })) })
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
    const on = Notification.permission === 'granted' && wish(), at = (await navigator.serviceWorker.ready).pushManager
    let to = await at.getSubscription()
    if (on && !to) to = await at.subscribe({ userVisibleOnly: true, applicationServerKey: key })
    if (!on && to) { await to.unsubscribe(); to = null }
    rung = !!to
    await fetch('alerts', { method: 'POST', body: JSON.stringify({ at: to?.endpoint ?? '', all: root.dataset.tell === 'all' }) })
  }
  app.streams = follows(app)
  moves(root, app)
  says(root, app)
  reads(root, app, move)
  const says_so = why => { tell(why); setTimeout(() => tell(''), 6000) }
  writes(root, app, says_so)
  likes(root, app, says_so)
  listen(root, app)
  app.draw()
  follow(app, tell, () => keeps(build).catch(() => {}).then(rings).catch(() => {}), () => { app.heard = 0; rung = false; had.drop() })
  // While the line is down nothing is tried in vain: it goes when the first word comes.
  setInterval(() => { app.clock(); if (app.up) app.event('sends', null) }, 10000)
  ;(async () => {
    const under = new Set()
    for (; ; await pause(2000)) {
      // Out of sight only what tells whether something needs you is asked for.
      for (const path of app.polls()) if (!under.has(path) && (!document.hidden || path.endsWith('/world?at'))) { under.add(path); fetch(path, { signal: AbortSignal.timeout(15000) }).then(async res => { if (res.ok) app.polled(path, await res.text()) }).catch(() => {}).finally(() => under.delete(path)) }
    }
  })()
}
