// ---- dev only: joined into the served app.js by tools/dev.sh, never part of web/ -----------------
// Everything the DOM holds that the model does not: scroll places, open details, focus and caret.
const swap_places = () => {
  const holds = []
  for (const n of root.querySelectorAll('*')) if (n.scrollTop || n.scrollLeft || n.tagName === 'DETAILS' && n.open) holds.push([n, n.scrollTop, n.scrollLeft, n.open])
  const here = document.activeElement
  return { holds, focus: root.contains(here) && here?.matches?.('textarea, input') ? { label: here.getAttribute('aria-label'), start: here.selectionStart, end: here.selectionEnd, dir: here.selectionDirection ?? 'none' } : null }
}
const swap_give = (state, into) => {
  const all = [...into.querySelectorAll('*')]
  for (const [was, top, left, open] of state.holds) {
    const n = all.find(x => x.tagName === was.tagName && x.className === was.className && x.getAttribute('aria-label') === was.getAttribute('aria-label'))
    if (n) { n.scrollTop = top; n.scrollLeft = left; if (open) n.open = true }
  }
  const f = state.focus, n = f && [...into.querySelectorAll('textarea, input')].find(x => x.getAttribute('aria-label') === f.label)
  if (n) { n.focus({ preventScroll: true }); try { n.setSelectionRange(f.start, f.end, f.dir) } catch {} }
}
// The local events that made the open page what it is, so the new wasm takes the same steps.
const swap_events = []
const swap_record = (p, r) => {
  const event = p.event
  p.event = (name, target, value = '', caret = 0) => {
    const out = []
    for (let n = target; target && n?.parentNode && n !== r; n = n.parentNode) { if (n.whole) out.length = 0; out.unshift([...n.parentNode.childNodes].indexOf(n)) }
    const took = event(name, target, value, caret)
    if (took) { swap_events.push([name, target ? out : null, value, caret]); if (swap_events.length > 2000) swap_events.shift() }
    return took
  }
}
let swap_busy = false, swap_wasm = null, swap_css = null, swap_js = null, swap_silent = false
const swap_send = x => { if (!swap_silent) ask(app, x) }
async function swap(bytes) {
  if (swap_busy) return
  swap_busy = true
  const old = app, state = swap_places(), into = document.createElement('div')
  root.after(into)
  let next = null
  try {
    next = await open(bytes, into, swap_send, broke)
    next.kept(localStorage.getItem('toron') ?? '[]'); next.made(build)
    if (!/^(localhost|127(\.\d+){3}|\[::1\]|.+\.localhost)$/.test(location.hostname)) next.from(location.hostname.replace(/^\[|\]$/g, ''))
    if (!next.recall(old.saved())) throw new Error('it refused the old state')
    swap_silent = true; next.draw()
    for (const [name, at, value, caret] of swap_events) {
      next.draw()
      const hit = (at ?? []).reduce((n, i) => n?.childNodes?.[i], into)
      if ((name === 'input' || name === 'change') && hit && hit.value !== value) hit.value = value
      next.event(name, hit, value, caret)
    }
    next.draw(); swap_silent = false
  } catch (why) {
    swap_silent = false; into.remove(); next?.close?.()
    tell(`The new build did not take: ${why?.message ?? why}`); setTimeout(() => tell(''), 6000)
    swap_busy = false; return
  }
  for (const k of ['feed', 'hear', 'polled', 'beside', 'kept', 'event', 'draw', 'reply', 'known', 'written', 'table', 'called', 'writes']) old[k] = () => false
  old.saved = () => ''; old.spot = () => ''; old.polls = () => []; old.call = () => null; old.close()
  for (const k of ['heard', 'up', 'keep', 'copy', 'needs', 'ended', 'streams']) next[k] = old[k]
  root.remove(); app = next
  moves(into, app); says(into, app); reads(into, app, move); writes(into, app, says_so); likes(into, app, says_so); listen(into, app)
  swap_give(state, into); swap_record(app, into); swap_busy = false
}
if (typeof document !== 'undefined' && app) {
  swap_record(app, root)
  globalThis.toronSwap = swap // dev only: the browser test swaps without rebuilding
  const text = name => fetch(name, { cache: 'no-store' }).then(r => r.text()).catch(() => '')
  setInterval(async () => {
    if (swap_busy) return
    const res = await fetch('app.wasm', { cache: 'no-store' }).catch(() => null)
    const now = res && (res.headers.get('etag') ?? res.headers.get('last-modified') ?? String((await res.arrayBuffer()).byteLength))
    if (now && now !== swap_wasm) { if (swap_wasm !== null && res.ok) await swap(await res.arrayBuffer()); swap_wasm = now }
    const css = await text('app.css'), js = await text('app.js')
    if (css && swap_css !== null && css !== swap_css) document.querySelector('link[href*="app.css"]')?.setAttribute('href', `app.css?${Date.now()}`)
    if (js && swap_js !== null && js !== swap_js) location.reload()
    swap_css = css; swap_js = js
  }, 600)
}
