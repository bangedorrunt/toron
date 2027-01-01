// ---- dev only: joined into the served app.js by tools/dev.sh, never part of web/ -----------------

// Everything the DOM holds that the model does not: scroll places, open details, focus and caret.
const swap_path = (r, node) => {
  const out = []
  for (let n = node; n && n?.parentNode && n !== r; n = n.parentNode) {
    if (n.whole) out.length = 0
    out.unshift([...n.parentNode.childNodes].indexOf(n))
  }
  return out
}
const swap_at = (r, at) => (at ?? []).reduce((n, i) => n?.childNodes?.[i], r)
const swap_fields = r => [...r.querySelectorAll('textarea, input')]
const swap_nth = (all, n) => all.slice(0, all.indexOf(n))
  .filter(x => x.getAttribute('aria-label') === n.getAttribute('aria-label')).length
const swap_places = () => {
  const all = swap_fields(root), here = document.activeElement
  return {
    holds: [...root.querySelectorAll('*')]
      .filter(n => n.scrollTop || n.scrollLeft || n.tagName === 'DETAILS' && n.open)
      .map(n => [swap_path(root, n), n.scrollTop, n.scrollLeft, n.open]),
    focus: root.contains(here) && here?.matches?.('textarea, input') ? {
      label: here.getAttribute('aria-label'), nth: swap_nth(all, here),
      start: here.selectionStart, end: here.selectionEnd, dir: here.selectionDirection ?? 'none',
    } : null,
    words: all.map(n => [n.getAttribute('aria-label'), swap_nth(all, n), n.value ?? '']),
    chat: root.querySelector('.chat')?.scrollTop ?? 0,
  }
}
const swap_give = (state, into) => {
  for (const [at, top, left, open] of state.holds) {
    const n = swap_at(into, at)
    if (n) { n.scrollTop = top; n.scrollLeft = left; if (open) n.open = true }
  }
  const f = state.focus
  const n = f && swap_fields(into).filter(x => x.getAttribute('aria-label') === f.label)[f.nth]
  if (n) { n.focus({ preventScroll: true }); try { n.setSelectionRange(f.start, f.end, f.dir) } catch {} }
}
const swap_put = (state, into, next) => {
  for (const [label, nth, value] of state.words) {
    const n = swap_fields(into).filter(x => x.getAttribute('aria-label') === label)[nth]
    if (n && n.value !== value) { n.value = value; next.event('input', n, value) }
  }
}
// Only the short tail of local events since the last clean drawing, up to the first one that asked toron anything.
const swap_tail = [], swap_overlay = r => r.querySelector('.veil, .menu, .dlg, .finder')
let swap_busy = false, swap_wasm = null, swap_css = null, swap_js = null
let swap_silent = false, swap_sent = false, swap_place = ''
const swap_send = x => { swap_sent = true; if (!swap_silent) ask(app, x) }
const swap_record = (p, r) => {
  const event = p.event, draw = p.draw
  p.draw = (...a) => {
    const got = draw(...a)
    if (swap_sent || !swap_overlay(r)) swap_tail.length = 0
    swap_sent = false
    return got
  }
  p.event = (name, target, value = '', caret = 0) => {
    const took = event(name, target, value, caret)
    if (swap_sent) { swap_tail.length = 0; swap_sent = false }
    else if (took) {
      if (name === 'open' && !target) swap_place = value
      swap_tail.push([name, target ? swap_path(r, target) : null, value, caret])
      if (swap_tail.length > 8) swap_tail.shift()
    }
    return took
  }
}
// The new page draws beside the old one, hidden in its box, until its chat has caught up. Only then does the old go.
async function swap(bytes) {
  if (swap_busy) return
  swap_busy = true
  const old = app, state = swap_places(), into = document.createElement('div')
  into.style.cssText = 'position:absolute;inset:0;visibility:hidden;pointer-events:none'
  root.after(into)
  let next = null, warm = false, restore = () => {}
  try {
    swap_silent = true
    next = await open(bytes, into, swap_send, () => {})
    next.kept(localStorage.getItem('toron') ?? JSON.stringify(
      Object.keys(localStorage).filter(k => k.startsWith('toron '))
        .map(k => ({ name: k.slice(6), value: localStorage[k] }))))
    next.made(build)
    if (!/^(localhost|127(\.\d+){3}|\[::1\]|.+\.localhost)$/.test(location.hostname)) {
      next.from(location.hostname.replace(/^\[|\]$/g, ''))
    }
    if (!next.recall(old.saved())) throw new Error('it refused the old state')
    const feed = old.feed, hear = old.hear
    old.feed = line => { const ok = feed(line); if (warm) next.feed(line); return ok }
    old.hear = (path, line) => { const ok = hear(path, line); if (warm) next.hear(path, line); return ok }
    restore = () => { old.feed = feed; old.hear = hear }
    moves(into, next); says(into, next); reads(into, next, move)
    writes(into, next, says_so); likes(into, next, says_so); listen(into, next)
    warm = true
    next.draw()
    const last = n => [...(n?.querySelectorAll('.msg') ?? [])].pop()?.textContent?.trim() ?? ''
    const goal = root.querySelector('.chat'), end = last(goal)
    const ready = () => {
      if (!goal) return true
      const now = into.querySelector('.chat')
      return now && now.scrollHeight >= goal.scrollHeight - 4 && last(now) === end
    }
    for (let until = Date.now() + 3000; !ready() && Date.now() < until;) {
      await new Promise(go => setTimeout(go, 60))
    }
    if (!ready()) throw new Error('the new page did not catch up with the old one')
    warm = false; restore()
    for (const k of ['feed', 'hear', 'polled', 'beside', 'kept', 'event', 'draw', 'reply', 'known',
      'written', 'table', 'called', 'writes']) old[k] = () => false
    old.saved = () => ''; old.spot = () => ''; old.polls = () => []; old.call = () => null; old.close()
    for (const k of ['heard', 'up', 'keep', 'copy', 'needs', 'ended', 'streams']) next[k] = old[k]
    root.remove(); app = next; into.style.cssText = ''
    // touch.js's app.back door: take the saved place once, and let go of following there.
    const back = app.back, top = state.chat
    let once = true
    app.back = now => {
      if (!once || !now.className?.includes('chat')) return back?.(now) ?? false
      once = false
      now.scrollTop = now.scrollHeight; now.dispatchEvent(new Event('scroll'))
      now.scrollTop = top; now.dispatchEvent(new Event('scroll'))
      return true
    }
    const chat = into.querySelector('.chat')
    if (chat) app.back(chat)
    if (swap_place && into.querySelector('.page')) next.event('open', null, swap_place)
    if (swap_tail.length && swap_overlay(root)) for (const [name, at, value, caret] of swap_tail) {
      next.draw()
      const hit = swap_at(into, at)
      if ((name === 'input' || name === 'change') && hit && hit.value !== value) hit.value = value
      next.event(name, hit, value, caret)
    }
    next.draw(); swap_put(state, into, next); next.draw(); swap_give(state, into)
    swap_silent = false; swap_sent = false; swap_record(app, into); swap_busy = false; return
  } catch (why) {
    warm = false; restore(); into.remove(); next?.close?.()
    globalThis.drawn = old.draw
    tell(`The new build did not take: ${why?.message ?? why}`)
    setTimeout(() => tell(''), 6000)
    swap_busy = false
  }
}
const swap_watch = () => {
  swap_record(app, root)
  globalThis.toronSwap = swap // dev only: the browser test swaps without rebuilding
  setInterval(async () => {
    if (swap_busy) return
    const stamp = (await fetch('app.webmanifest', { cache: 'no-store' })
      .then(r => r.json()).catch(() => null))?.dev_stamp
    if (!stamp) return
    const [w, j, c] = stamp.split(' ')
    if (w && w !== swap_wasm && swap_wasm !== null) {
      await swap(await (await fetch('app.wasm', { cache: 'no-store' })).arrayBuffer())
    }
    if (j && j !== swap_js && swap_js !== null) location.reload()
    if (c && c !== swap_css && swap_css !== null) {
      document.querySelector('link[href*="app.css"]')?.setAttribute('href', `app.css?${c}`)
    }
    swap_wasm = w; swap_js = j; swap_css = c
  }, 600)
}
if (typeof document !== 'undefined' && app) swap_watch()
