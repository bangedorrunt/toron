// The page's half of toron: it keeps the browser's nodes in step with the tree the app draws, says
// what happened where, and carries lines between the app and the daemon. It holds no rules.

const enc = new TextEncoder(), dec = new TextDecoder()

export function make(node) {
  if (typeof node === 'string') return document.createTextNode(node)
  const [tag, attrs, kids] = node
  const el = document.createElement(tag)
  for (const kid of kids) el.append(make(kid))
  for (const name in attrs) set(el, name, attrs[name])
  if ('autofocus' in attrs) setTimeout(() => el.focus())
  return el
}

function set(el, name, value) {
  if (name === 'value') { if (el.value !== value) el.value = value ?? '' }
  else if (name === 'html') { el.innerHTML = value ?? ''; el.whole = true }
  else if (value === null) el.removeAttribute(name)
  else el.setAttribute(name, value)
}

export function apply(root, changes) {
  for (const [op, place, a, b] of changes) {
    const at = place.reduce((n, i) => n.childNodes[i], root)
    if (op === 't') at.data = a
    else if (op === 'a') set(at, a, b)
    else if (op === 'r') at.replaceWith(make(a))
    else {
      const old = [...at.childNodes], now = a.map(k => typeof k === 'number' ? old[k] : make(k))
      const stay = new Set(now)
      for (const n of old) if (!stay.has(n)) n.remove()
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

export async function open(wasm, root, send) {
  const { instance: { exports: e } } = await WebAssembly.instantiate(wasm, {})
  e.__wasm_call_ctors?.()
  const app = e.page_open()
  const lend = (texts, use) => {
    const held = texts.map(t => { const b = enc.encode(t), p = e.blood_alloc(b.length || 1, 16) >>> 0; new Uint8Array(e.memory.buffer, p, b.length).set(b); return [p, b.length] })
    try { return use(...held.flat()) } finally { for (const [p, n] of held) e.blood_free(p, n || 1) }
  }
  const read = n => {
    const p = e.blood_alloc(n, 16) >>> 0
    try { e.page_read(app, p, n); return dec.decode(new Uint8Array(e.memory.buffer, p, n)) } finally { e.blood_free(p, n) }
  }
  let due = false
  let needs = 0
  const draw = () => {
    due = false
    apply(root, JSON.parse(read(e.page_change(app))))
    const now = e.page_needs(app)
    if (now !== needs) { page.needs?.(now, now > needs); needs = now }
  }
  const soon = () => { if (!due) { due = true; requestAnimationFrame(draw) } }
  let seat = -1
  const flush = () => {
    for (let n; (n = e.page_take(app));) send(read(n))
    if (e.page_watch(app) !== seat) page.moved?.(seat = e.page_watch(app))
    soon()
  }
  const page = {
    draw,
    clock: () => { e.page_clock(app, Date.now()); soon() },
    hear(seat, line) { lend([line], (p, n) => e.page_hear(app, seat, p, n)); soon() },
    feed(line) { const ok = !!lend([line], (p, n) => e.page_feed(app, p, n)); soon(); return ok },
    event(name, target, value = '') {
      const at = target && place(root, target)
      const took = !!lend([name, JSON.stringify(at ?? []), value], (...a) => e.page_event(app, ...a))
      if (took) flush()
      return took
    },
  }
  return page
}

export function listen(root, app) {
  root.addEventListener('click', ev => {
    const link = ev.target.closest('a[href]')
    if (link) { link.target = '_blank'; link.rel = 'noreferrer'; return }
    if (app.event('click', ev.target)) ev.preventDefault() })
  root.addEventListener('input', ev => { app.event('input', ev.target, ev.target.value) })
  addEventListener('keydown', ev => {
    if (ev.isComposing) return
    const typing = /^(INPUT|TEXTAREA)$/.test(ev.target.tagName)
    if (typing && ev.key.length > 1 && !ev.shiftKey && app.event(ev.key, ev.target)) return ev.preventDefault()
    if (typing && ev.key === 'Escape') return ev.target.blur()
    const key = (ev.metaKey || ev.ctrlKey ? 'mod+' : '') + ev.key
    if ((!typing || key.startsWith('mod+')) && app.event('key', null, key)) ev.preventDefault()
  })
}

// Reads whole lines from `path` until it ends.
async function read(path, signal, each, start) {
  const res = await fetch(path, { signal })
  if (!res.ok) return res.status
  start?.(+res.headers.get('toron-from'))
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

// Follows the daemon's log and starts over where it stopped when it is cut off.
async function follow(app) {
  let lost
  for (let next = ''; ; await pause(1000)) {
    const status = await read(`log?from=${next}`, null, line => {
      next++
      // A line this page cannot follow is an older build's, and then the whole world comes
      // soon after it, or a newer one's, and then there is a newer page.
      if (!app.feed(line)) lost ??= setTimeout(() => location.reload(), 5000)
      else if (line.startsWith('{"by":')) lost = clearTimeout(lost)
    }, from => { next = from }).catch(() => 0)
    if (status === 401) return
  }
}

// Follows what the agent on screen does, for as long as it is on screen.
async function watch(app, seat, signal) {
  for (let next = 0; !signal.aborted && seat >= 0; await pause(1000)) {
    await read(`said/${seat}?from=${next}`, signal, line => {
      if (signal.aborted) return
      next += enc.encode(line).length + 1
      app.hear(seat, line)
    }).catch(() => {})
  }
}

if (typeof document !== 'undefined' && document.currentScript === null && document.body?.dataset.toron !== 'off') {
  const root = document.body.appendChild(document.createElement('div'))
  // What toron does not take, or does not hear, is said and not swallowed.
  const refused = document.body.appendChild(document.createElement('div'))
  refused.className = 'refused'; refused.setAttribute('role', 'alert')
  const tell = async line => {
    const res = await fetch('tell', { method: 'POST', body: line }).catch(() => null)
    refused.textContent = !res ? 'toron does not answer. It is down, or restarting: try again.' : res.ok ? '' : await res.text() || "toron could not write that down: is the disk full?"
  }
  const app = await open(await (await fetch('app.wasm')).arrayBuffer(), root, tell)
  // A question for you shows on the tab, and as a notice when you look elsewhere.
  app.needs = (n, more) => {
    document.title = n ? `(${n}) toron` : 'toron'
    if (more && document.hidden && globalThis.Notification?.permission === 'granted') new Notification('toron needs you', { body: root.querySelector('.need .question')?.textContent ?? '', tag: 'needs' })
  }
  if (globalThis.Notification?.permission === 'default') addEventListener('click', () => Notification.requestPermission(), { once: true })
  app.clock()
  listen(root, app)
  follow(app)
  let stop = new AbortController()
  app.moved = seat => { stop.abort(); stop = new AbortController(); watch(app, seat, stop.signal) }
  setInterval(app.clock, 10000)
  // What everything took, now and then.
  const spent = () => read('said/0', null, line => app.hear(0, line)).catch(() => {})
  spent(); setInterval(spent, 60000)
}
