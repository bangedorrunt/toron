// How you like it, as far as the browser has to do something for it: pictures that you choose, themes that you bring,
// sounds, and the way through the page without a mouse.

// Made here, so that nothing has to be fetched: how high, how long, and which wave.
const SOUNDS = { soft: [[660, .16], [880, .3]], bell: [[1320, .7], [1980, .5]], wood: [[420, .06], [560, .09]] }
let air
function sound(name) {
  const notes = SOUNDS[name], Air = globalThis.AudioContext
  if (!notes || !Air) return
  air ??= new Air()
  air.resume?.()
  notes.forEach(([high, long], i) => {
    const tone = air.createOscillator(), loud = air.createGain(), from = air.currentTime + (name === 'bell' ? 0 : i * .13)
    tone.type = name === 'wood' ? 'triangle' : 'sine'; tone.frequency.value = high
    loud.gain.setValueAtTime(0.0001, from); loud.gain.exponentialRampToValueAtTime(.18, from + .012); loud.gain.exponentialRampToValueAtTime(0.0001, from + long)
    tone.connect(loud).connect(air.destination); tone.start(from); tone.stop(from + long + .02)
  })
}

// A picture as small as it is needed: cut to a square of `most`, or no longer than that.
async function fitted(file, most, square) {
  const from = await createImageBitmap(file), k = square ? most / Math.min(from.width, from.height) : Math.min(1, most / Math.max(from.width, from.height))
  const to = document.createElement('canvas'), w = from.width * k, h = from.height * k
  to.width = square ? most : Math.round(w); to.height = square ? most : Math.round(h)
  to.getContext('2d').drawImage(from, (to.width - w) / 2, (to.height - h) / 2, w, h)
  return square ? to.toDataURL('image/png') : to.toDataURL('image/jpeg', .82)
}

const chooses = (kinds, then) => { const f = Object.assign(document.createElement('input'), { type: 'file', accept: kinds }); f.addEventListener('change', () => f.files[0] && then(f.files[0])); f.click() }
// The parts of the page, as one goes through them.
const PARTS = ['.side .find button', '.page .chat, .page .scroll', '.page .comp textarea', '.beside .tab.on']

export function should_forget(moving, ok) { return moving !== null && !ok }
export function still_pending(moving, pending) { return moving !== null && moving === pending }

export function likes(root, app, tell) {
  const $ = s => root.querySelector(s), page = document.documentElement, KEPT = 'toron-behind'
  let focus_was = null, focus_part = ''
  const popup = () => root.querySelector('.veil, .dlg, .menu, .float')
  addEventListener('pointerdown', () => { focus_was = null })
  addEventListener('focusin', () => { if (document.activeElement !== focus_was) focus_was = null })
  const store = globalThis.localStorage

  // ---- what you choose from your files
  async function took(b, file) {
    try {
      if (b.dataset.pick === 'theme') return app.event('change', b, await file.text())
      const square = b.dataset.pick === 'square', url = await fitted(file, square ? 64 : 2000, square)
      if (square) return app.event('change', b, url)
      store.setItem(KEPT, url)
      app.event('change', b, String(Date.now()))
    } catch { tell(b.dataset.pick === 'theme' ? 'This file cannot be read.' : 'This picture cannot be used here. One in PNG or JPEG can.') }
  }
  root.addEventListener('click', ev => { const b = ev.target.closest?.('[data-pick]'); if (b?.tagName === 'BUTTON') chooses(b.dataset.pick === 'theme' ? '.json,.jsonc' : 'image/*', f => took(b, f)) })
  root.addEventListener('dragover', ev => { if (ev.target.closest?.('[data-pick]')) ev.preventDefault() })
  root.addEventListener('drop', ev => { const b = ev.target.closest?.('[data-pick]'), f = ev.dataTransfer?.files[0]; if (b && f) { ev.preventDefault(); ev.stopImmediatePropagation(); took(b, f) } }, true)

  // ---- the picture behind it all stays in this browser
  let behind = ''
  function lies() {
    const now = root.dataset.behind ?? ''
    if (now === behind && page.style.getPropertyValue('--behind')) return
    behind = now
    const url = now && store.getItem(KEPT)
    if (url) page.style.setProperty('--behind', `url("${url}")`)
    if (!now) store.removeItem(KEPT)
    page.toggleAttribute('data-pictured', !!url)
  }

  // ---- what happens elsewhere is heard
  let rung = root.dataset.ring ?? ''
  function rings() {
    const now = root.dataset.ring ?? ''
    if (now === rung) return
    rung = now
    // What you look at says it itself.
    if (now && !(now.endsWith(' here') && document.hasFocus())) sound(root.dataset.sound)
  }
  root.addEventListener('click', ev => { const b = ev.target.closest?.('[data-tries]'); if (b) sound(b.dataset.tries) })

  const was = app.drawn
  app.drawn = () => { was?.(); if (root.dataset.behind !== undefined) lies(); rings() }

  // ---- without a mouse
  const does = {
    part(by) {
      if (popup()) app.event('key', null, 'Escape')
      const all = PARTS.map(s => [s, $(s)]).filter(([, n]) => n?.offsetWidth || n?.getClientRects().length), here = document.activeElement
      if (!all.length) return
      const at = all.findIndex(([, n]) => n === here || n.contains(here) || n.closest('.side, .beside')?.contains(here))
      const [part, to] = all[(at < 0 ? (by > 0 ? 0 : all.length - 1) : at + by + all.length) % all.length]
      if (to.matches('.chat, .scroll')) to.tabIndex = -1
      focus_was = to
      focus_part = part
      to.focus({ preventScroll: true })
    },
    'see row chip'() {
      const row = document.querySelector('.chip.lifted [data-row-chip]') ?? document.querySelector('.chip.on [data-row-chip]')
      const to = row
      if (!to) return
      to.scrollIntoView({ block: 'nearest' })
      to.focus({ preventScroll: true })
    },
    'see settings search'() { const f = document.querySelector('.seek input'); f?.focus(); f?.select() },
    'see settings search mark'() { document.querySelector('.sift .sift-on')?.scrollIntoView({ block: 'nearest' }) },
    'see setting'(target) {
      const to = [...document.querySelectorAll('[data-target]')].find(n => n.dataset.target === target)
      if (!to) return
      to.scrollIntoView({ block: 'center', behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth' })
      to.classList.remove('sift-pulse')
      void to.offsetWidth
      to.classList.add('sift-pulse')
      setTimeout(() => to.classList.remove('sift-pulse'), 1400)
    },
    closed(what) {
      if (what !== 'panel' || !panelFocus?.isConnected) return
      panelFocus.focus({ preventScroll: true })
      panelFocus = null
    },
    window(to) { open(location.pathname + to, '_blank') },
    go(to) { location.href = to },
  }
  // A move swaps the words between rows: keep the same button at the place the words had to come to.
  let moving = null
  const forget = () => { moving = null }
  if (app.reply) {
    const was_reply = app.reply.bind(app)
    app.reply = (...a) => { if (should_forget(moving, a[1])) forget(); return was_reply(...a) }
  }
  root.addEventListener('click', ev => {
    const b = ev.target.closest?.('button')
    const label = b?.getAttribute('aria-label')
    if (b && (label === 'Move up' || label === 'Move down')) {
      const row = b.closest('[data-name]')
      const pos = Number(row?.getAttribute('aria-posinset'))
      const pending = { label, to: label === 'Move up' ? pos - 1 : pos + 1 }
      moving = pending
      setTimeout(() => { if (still_pending(moving, pending)) forget() }, 4000)
    }
  }, true)
  function follow_words() {
    if (!moving) return
    const here = document.activeElement
    if (here?.matches?.('input, textarea, select, [contenteditable]')) { forget(); return }
    const target = [...root.querySelectorAll('.msg[data-name]')].find(n => n.getAttribute('aria-posinset') === String(moving.to))
    if (!target) { forget(); return }
    const other = moving.label === 'Move up' ? 'Move down' : 'Move up'
    const next = [...target.querySelectorAll('button')].find(n => n.getAttribute('aria-label') === moving.label)
      ?? [...target.querySelectorAll('button')].find(n => n.getAttribute('aria-label') === other)
    forget()
    if (!here || here === document.body || here.getAttribute?.('aria-label') === 'Move up' || here.getAttribute?.('aria-label') === 'Move down') next?.focus({ preventScroll: true })
  }
  let did = root.dataset.hand ?? ''
  let panelFocus = null
  const then = app.drawn
  app.drawn = () => {
    const before = document.activeElement
    then()
    if (focus_was && before === focus_was && document.activeElement === document.body && !popup()) {
      const back = focus_was.isConnected ? focus_was : $(focus_part)
      focus_was = null
      if (back?.isConnected) back.focus({ preventScroll: true })
    }
    if (root.classList.contains('panel')) {
      const here = document.activeElement
      if (here && here !== document.body && !here.closest('.beside')) panelFocus = here
    }
    follow_words()
    const now = root.dataset.hand ?? ''
    if (now === did) return
    did = now
    const words = now.split(' ').slice(1)
    let what = words[0] ?? '', rest = words.slice(1).join(' ')
    for (let n = Math.min(4, words.length); n > 1; n--) {
      const key = words.slice(0, n).join(' ')
      if (key in does) { what = key; rest = words.slice(n).join(' '); break }
    }
    does[what]?.(what === 'part' ? Number(rest) : rest)
  }
  // Up and down through what stands in a list, once you are in it.
  root.addEventListener('keydown', ev => {
    if (ev.key === 'Enter' && ev.target.matches?.('.found .hit-line')) { ev.target.click(); ev.preventDefault(); return }
    // From the field itself: down and up go into what was found, and Enter opens the first of it.
    if (ev.target.matches?.('.hunt input') && ['ArrowDown', 'ArrowUp', 'Enter'].includes(ev.key) && !ev.isComposing) {
      const lines = [...root.querySelectorAll('.found .hit-line')].filter(b => b.offsetParent !== null)
      const to = lines[ev.key === 'ArrowUp' ? lines.length - 1 : 0]
      // While the words are still looked for, what stands there is for other words.
      if (to && !(ev.key === 'Enter' && root.querySelector('h4 .spin'))) { ev.key === 'Enter' ? to.click() : to.focus(); ev.preventDefault() }
      return
    }
    const step = { ArrowDown: 1, ArrowUp: -1 }[ev.key]
    const inList = ev.target.matches?.('.side button, .setnav button, .tree button, .menu button, .found .hit-line')
    if (!step || ev.metaKey || ev.ctrlKey || ev.altKey || ev.shiftKey || !inList) return
    const scope = ev.target.closest('.side, .setnav, .tree, .menu, .found')
    const all = [...scope.querySelectorAll('button')].filter(b => b.offsetParent !== null && !b.matches('.card .tool'))
    const to = all[all.indexOf(ev.target) + step]
    if (to) { to.focus(); ev.preventDefault(); ev.stopPropagation() }
  })
}
