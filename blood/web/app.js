// The page's half of toron: it keeps the browser's nodes in step with the tree the app draws, says
// what happened where, and carries lines between the app and the daemon. It holds no rules.

const enc = new TextEncoder(), dec = new TextDecoder()

export function make(node) {
  if (typeof node === 'string') return document.createTextNode(node)
  const [tag, attrs, kids] = node
  const el = document.createElement(tag)
  for (const kid of kids) el.append(make(kid))
  for (const name in attrs) set(el, name, attrs[name])
  return el
}

function set(el, name, value) {
  if (name === 'value') { if (el.value !== value) el.value = value ?? '' }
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
  const draw = () => { due = false; apply(root, JSON.parse(read(e.page_change(app)))) }
  const soon = () => { if (!due) { due = true; requestAnimationFrame(draw) } }
  const said = () => { for (let n; (n = e.page_take(app));) send(read(n)); soon() }
  return {
    draw,
    feed(line) { const ok = !!lend([line], (p, n) => e.page_feed(app, p, n)); soon(); return ok },
    event(name, target, value = '') {
      const at = target && place(root, target)
      const took = !!lend([name, JSON.stringify(at ?? []), value], (...a) => e.page_event(app, ...a))
      if (took) said()
      return took
    },
  }
}

export function listen(root, app) {
  root.addEventListener('click', ev => { if (app.event('click', ev.target)) ev.preventDefault() })
  root.addEventListener('input', ev => { app.event('input', ev.target, ev.target.value) })
  addEventListener('keydown', ev => {
    if (ev.isComposing) return
    const typing = /^(INPUT|TEXTAREA)$/.test(ev.target.tagName)
    if (typing && ev.key === 'Enter' && !ev.shiftKey && app.event('enter', ev.target)) return ev.preventDefault()
    if (typing && ev.key === 'Escape') return ev.target.blur()
    const key = (ev.metaKey || ev.ctrlKey ? 'mod+' : '') + ev.key
    if ((!typing || key.startsWith('mod+')) && app.event('key', null, key)) ev.preventDefault()
  })
}

// Follows the daemon's log, a line at a time, and starts over where it stopped when it is cut off.
async function follow(app) {
  let lost
  for (let next = 0; ;) {
    try {
      const res = await fetch(`log?from=${next}`)
      if (res.status === 401) return
      const lines = res.body.pipeThrough(new TextDecoderStream()).getReader()
      for (let rest = ''; ;) {
        const { value, done } = await lines.read()
        if (done) break
        const parts = (rest + value).split('\n')
        rest = parts.pop()
        for (const line of parts) {
          next++
          // A line this page cannot follow is an older build's, and then the whole world comes
          // soon after it, or a newer one's, and then there is a newer page.
          if (!app.feed(line)) lost ??= setTimeout(() => location.reload(), 5000)
          else if (line.startsWith('{"by":')) lost = clearTimeout(lost)
        }
      }
    } catch {}
    await new Promise(go => setTimeout(go, 1000))
  }
}

if (typeof document !== 'undefined' && document.currentScript === null && document.body?.dataset.toron !== 'off') {
  const root = document.body.appendChild(document.createElement('div'))
  const tell = line => fetch('tell', { method: 'POST', body: line })
  const app = await open(await (await fetch('app.wasm')).arrayBuffer(), root, tell)
  app.draw()
  listen(root, app)
  follow(app)
}
