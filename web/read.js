// How a thread is read: what you go to comes into sight, you come back to the place you left, what you mark
// can be quoted or read aloud from there on, and what counts the time goes on by itself. What the app wants
// of the page that no picture of it can say stands in `data-hand`, with a number so that each is done once.

import { ICONS } from './icons.js'
import { chosen } from './said.js'

const lasted = ms => { const s = Math.max(0, Math.floor(ms / 1000)); return s < 60 ? `${s} s` : s < 3600 ? `${Math.floor(s / 60)} min` : s < 86400 ? `${Math.floor(s / 3600)} h ${Math.floor(s / 60) % 60} min` : `${Math.floor(s / 86400)} days` }

// A safe Markdown file name from a plan's first words, folding Latin accents and keeping every script.
const LATIN_FOLDS = { đ: 'd', Đ: 'D', ø: 'o', Ø: 'O', ß: 'ss', ł: 'l', Ł: 'L', ŋ: 'n', Ŋ: 'N', ŧ: 't', Ŧ: 'T', æ: 'ae', Æ: 'AE', œ: 'oe', Œ: 'OE', ð: 'd', Ð: 'D', þ: 'th', Þ: 'TH' }
const foldLatin = s => s.toLowerCase().normalize('NFC').replace(/\p{Script=Latin}\p{M}*/gu, l => l.replace(/[^\x00-\x7f]/g, c => LATIN_FOLDS[c] ?? c).normalize('NFKD').replace(/[\u0300-\u036f]/g, ''))
export const plan_name = title => {
  const slug = foldLatin(title || 'plan')
    .replace(/[`'".,!?()[\]{}\p{Cf}\p{Me}\p{Variation_Selector}]+/gu, '')
    .replace(/[^\p{L}\p{M}\p{N}]+/gu, '-')
    .replace(/^-+/, '')
  let bytes = 0, end = 0
  for (const ch of slug) { const n = new TextEncoder().encode(ch).length; if (bytes + n > 240) break; bytes += n; end += ch.length }
  const clean = slug.slice(0, end).replace(/-+$/, '')
  const safe = /^(?:con|prn|aux|nul|(?:com|lpt)[1-9¹²³])$/.test(clean) ? clean + '-plan' : clean || 'plan'
  return safe + '.md'
}

// Pure key reckoning for PageUp/PageDown, so the order of taps and holds can be tested without a browser.
export function paging_keys(state, ev, env) {
  const s = state ?? { key: null, holding: false, slide: null }
  if (ev.type === 'blur') return { state: null, take: false, stop: true }
  if (ev.type === 'end') return { state: s.slide && s.key === ev.key ? { ...s, slide: null } : s, take: false, stop: false }
  if (ev.type === 'hold') return !state || state.stopped ? { state, take: false, stop: false } : { state: { ...state, holding: true, slide: null }, take: false, stop: false }
  if (ev.type === 'up') {
    if (s.key !== ev.key) return { state, take: false, stop: false }
    return { state: { ...s, holding: false }, take: false, stop: s.holding }
  }
  if (ev.key !== 'PageUp' && ev.key !== 'PageDown' || ev.repeat || s.key === ev.key && s.holding) return { state, take: false, stop: false }
  const by = ev.key === 'PageDown' ? 1 : -1
  if (!(by > 0 ? env.top < env.max - 1 : env.top > 1)) return { state, take: false, stop: false }
  const start = s.slide && s.slide.key === ev.key ? s.slide.to : env.top
  const dist = Math.max(0, env.dist)
  const to = Math.max(0, Math.min(Math.max(0, env.max), start + by * dist))
  return { state: { key: ev.key, by, start, dist, holding: false, stopped: false, slide: { key: ev.key, to } }, take: true, stop: true }
}

export function reads(root, app, move) {
  const $ = s => root.querySelector(s), $$ = s => root.querySelectorAll(s)
  // The edge map of your messages takes arrow keys, Home, End and Escape.
  root.addEventListener('keydown', ev => {
    if (!ev.target.closest?.('.strokes')) return
    const all = [...$$('.strokes .stroke')], at = all.indexOf(document.activeElement)
    const go = ev.key === 'ArrowDown' ? all[Math.min(at + 1, all.length - 1)] : ev.key === 'ArrowUp' ? all[Math.max(at - 1, 0)] : ev.key === 'Home' ? all[0] : ev.key === 'End' ? all[all.length - 1] : null
    if (go) { go.focus({ preventScroll: true }); ev.preventDefault() }
    else if (ev.key === 'Escape') { document.activeElement?.blur?.(); ev.preventDefault() }
  }, true)
  // PageUp/PageDown take one eased page of 150 ms, then hold evenly after a pause of their own.
  let paging = null
  const paging_env = () => {
    const chat = $('.chat')
    return { top: chat.scrollTop, max: chat.scrollHeight - chat.clientHeight, dist: Math.max(0, chat.getBoundingClientRect().height - 36 - ($('.comp')?.getBoundingClientRect().height ?? 0)) }
  }
  const easeInOut = p => {
    const ax = 3 * 0.42 - 3 * 0.58 + 1, bx = 3 * (0.58 - 2 * 0.42), cx = 3 * 0.42
    let v = p
    for (let i = 0; i < 5; i++) {
      const d = ((ax * v + bx) * v + cx) * v - p, deriv = (3 * ax * v + 2 * bx) * v + cx
      if (Math.abs(d) < 1e-4 || deriv === 0) break
      v = Math.min(1, Math.max(0, v - d / deriv))
    }
    return (-2 * v + 3) * v * v
  }
  const paging_apply = r => {
    const old = paging
    if (r.stop && old) { old.stopped = true; if (old.raf) cancelAnimationFrame(old.raf); if (old.timer) clearTimeout(old.timer) }
    if (r.take) {
      const state = Object.assign(r.state, { raf: 0, timer: 0, began: performance.now(), calm: move.calm() }), chat = $('.chat')
      paging = state
      const animate = now => {
        if (state.stopped) return
        const p = Math.min(1, (now - state.began) / 150)
        chat.scrollTop = state.start + state.by * state.dist * (state.calm ? 1 : easeInOut(p))
        if (p < 1) state.raf = requestAnimationFrame(animate)
        else paging_apply(paging_keys(state, { type: 'end', key: state.key }, paging_env()))
      }
      state.raf = requestAnimationFrame(animate)
      state.timer = setTimeout(() => {
        if (paging !== state || state.stopped) return
        paging_apply(paging_keys(state, { type: 'hold' }, paging_env()))
        let last = performance.now(), holdBegan = last
        const hold = now => {
          if (state.stopped) return
          const mult = 1 + Math.min(1, (now - holdBegan) / 400)
          chat.scrollTop += state.by * (state.dist / 150) * mult * Math.min(16, now - last)
          last = now
          if (chat.scrollTop > 0 && chat.scrollTop < chat.scrollHeight - chat.clientHeight) state.raf = requestAnimationFrame(hold)
          else paging_apply(paging_keys(state, { type: 'end', key: state.key }, paging_env()))
        }
        state.raf = requestAnimationFrame(hold)
      }, 300)
    } else {
      // One object for one press: every frame and timer looks at the same state.
      if (r.state && old && old.key === r.state.key) { old.holding = r.state.holding; old.slide = r.state.slide }
      else paging = r.state
    }
    return r
  }
  addEventListener('keydown', ev => {
    if (ev.key !== 'PageUp' && ev.key !== 'PageDown' || ev.isComposing || ev.defaultPrevented || ev.metaKey || ev.ctrlKey || ev.altKey || ev.shiftKey) return
    const chat = $('.chat'), box = $('.comp textarea')
    if (!chat || $('.dlg, .veil, .menu')) return
    const active = document.activeElement
    if (active && active !== document.body && !active.closest?.('.chat') && !(active === box && box.value === '')) return
    if (box && box.value !== '' && box.scrollHeight > box.clientHeight) return
    const r = paging_keys(paging, { type: 'down', key: ev.key, repeat: ev.repeat }, paging_env())
    if (!r.take) return
    ev.preventDefault()
    // A hand on the keys lets go of the end at once: what is drawn before the first scroll is heard must not take the page back.
    app.let_go?.()
    paging_apply(r)
  })
  addEventListener('keyup', ev => {
    if (paging && paging.key === ev.key) { if (paging.timer) clearTimeout(paging.timer); paging_apply(paging_keys(paging, { type: 'up', key: ev.key }, paging_env())) }
  })
  addEventListener('blur', () => paging_apply(paging_keys(paging, { type: 'blur' }, paging_env())))
  const smooth = () => move.calm() ? 'auto' : 'smooth'
  const named = name => root.querySelector(`[data-name="${CSS.escape(name)}"]`)
  const OVER = 84 // What the bar over the page hides.

  let page_bar = null // The small page the bar is for, and where its top stood when the bar was put.

  // ---- what the app asks for
  let did = root.dataset.hand ?? '', want = null
  const does = {
    see(name) { want = { name, until: Date.now() + 4000 }; look() },
    into(name) { want = { name, until: Date.now() + 4000, into: true }; look() },
    // What changed comes up beside a thread only where there is room for both.
    side() { if (innerWidth > 1000) app.event('side', null) },
    oldest() { const chat = $('.chat'); if (chat) chat.scrollTop = 0 },
    download(text) {
      const title = (text.split(/\r?\n/)[0] || '').replace(/^Plan:\s*/, '') || 'plan'
      const url = URL.createObjectURL(new Blob([text], { type: 'text/markdown;charset=utf-8' }))
      const a = Object.assign(document.createElement('a'), { href: url, download: plan_name(title) })
      document.body.append(a); a.click(); a.remove(); setTimeout(() => URL.revokeObjectURL(url), 60_000)
    },
    turn(by) {
      const chat = $('.chat')
      if (!chat) return
      const top = chat.getBoundingClientRect().top + OVER, all = [...chat.querySelectorAll('[data-name^="ask "]')]
      const next = by < 0 ? all.filter(n => n.getBoundingClientRect().top < top - 8).pop() : all.find(n => n.getBoundingClientRect().top > top + 8)
      if (!next && by < 0 && $('.earlier') && !again) { again = true; earlier(); return }
      again = false
      if (next) { chat.scrollBy({ top: next.getBoundingClientRect().top - top, behavior: smooth() }); app.paged?.() }
      else if (by > 0) does.end()
    },
    end() { app.follow?.(); const chat = $('.chat'); chat?.scrollTo({ top: chat.scrollHeight, behavior: smooth() }); app.paged?.() },
    place() { const bar = $('.within input'), at = first(); if (bar && at) app.event('place', bar, at.dataset.name) },
    marked() { if (said && bar.isConnected && !quote.hidden) quote.click(); else { marks(); if (said && bar.isConnected && !quote.hidden) quote.click() } },
    quoted() { if (move.keys()) [...$$('.cite input')].pop()?.focus(); getSelection()?.removeAllRanges() },
    aloud(how) { voice[how.split(' ')[0]]?.(how.slice(how.indexOf(' ') + 1)) },
  }
  function look() {
    if (!want) return
    const n = want.name === 'mark' ? $('mark.on') : named(want.name)
    if (!n) { if (Date.now() > want.until) want = null; return }
    if (want.into) { want = null; n.focus(); n.select?.(); return }
    if (want.name !== 'mark') { n.classList.remove('here'); void n.offsetWidth; n.classList.add('here'); setTimeout(() => n.classList.remove('here'), 1600) }
    want = null
    if (n.tagName === 'DETAILS') n.open = true
    n.closest('details')?.setAttribute('open', '')
    const tall = n.offsetHeight > innerHeight / 2
    n.scrollIntoView({ block: tall ? 'start' : 'center', behavior: smooth() })
  }
  // Those before the first that is drawn come when you near the top, and what you look at stays where it is.
  let hold = null, again = false
  function earlier() {
    const chat = $('.chat'), n = first()
    if (hold || !n) return
    hold = { name: n.dataset.name, top: chat.querySelector('[data-name]').dataset.name, off: n.getBoundingClientRect().top, until: Date.now() + 2000 }
    chat.querySelector('.earlier')?.click()
  }
  function held() {
    if (!hold) return
    const n = named(hold.name), chat = $('.chat')
    if (n && chat && chat.querySelector('[data-name]').dataset.name !== hold.top) {
      chat.scrollTop += n.getBoundingClientRect().top - hold.off; app.paged?.()
      hold = null
      if (again) does.turn(-1)
    } else if (Date.now() > hold.until) hold = null
  }
  const was = app.drawn
  app.drawn = () => {
    was?.()
    held()
    const now = root.dataset.hand ?? ''
    if (now !== did) { did = now; const [, what, ...rest] = now.split(' '); does[what]?.(rest.join(' ')) }
    // Keep the edge map's arrows honest without measuring every message on every draw.
    const chat = $('.chat')
    if (chat) {
      const prev = chat.scrollTop > 8 || !!$('.earlier')
      const next = chat.scrollTop + chat.clientHeight < chat.scrollHeight - 8
      for (const b of $$('.starrow')) {
        if (b.getAttribute('aria-label') === 'Previous turn') prev ? b.removeAttribute('disabled') : b.setAttribute('disabled', '')
        else next ? b.removeAttribute('disabled') : b.setAttribute('disabled', '')
      }
    }
    look(); ends()
  }

  // ---- the place you left, and the way to the end
  const places = new Map()
  // The first message that can be seen.
  function first() {
    const chat = $('.chat')
    if (!chat) return null
    const top = chat.getBoundingClientRect().top + OVER
    return [...chat.querySelectorAll('[data-name]')].find(n => n.getBoundingClientRect().bottom > top) ?? null
  }
  const below = chat => chat.scrollHeight - chat.scrollTop - chat.clientHeight
  function ends() {
    const chat = $('.chat'), tail = $('.tail')
    if (!chat) return
    tail?.classList.toggle('up', below(chat) > 260)
    const top = chat.getBoundingClientRect().top + innerHeight / 3
    let at = null
    for (const s of $$('.stroke')) { const n = named(s.dataset.to); if (n && n.getBoundingClientRect().top < top) at = s }
    for (const s of $$('.stroke')) s.classList.toggle('near', s === at)
  }
  let due = 0
  root.addEventListener('scroll', ev => {
    const chat = ev.target
    if (!chat.matches?.('.chat')) return
    if (page_bar) {
      const box = page_bar.frame?.getBoundingClientRect()
      if (!box || box.bottom < 0 || box.top > innerHeight) hide()
      else bar.style.top = Math.max(10, Math.min(bar.put + box.top - page_bar.top, innerHeight - bar.offsetHeight - 10)) + 'px'
    } else hide()
    if (chat.scrollTop < 300 && $('.earlier')) earlier()
    const n = first()
    if (below(chat) < 90 || !n) places.delete(chat.dataset.of)
    else places.set(chat.dataset.of, { name: n.dataset.name, off: n.getBoundingClientRect().top - chat.getBoundingClientRect().top })
    due ||= requestAnimationFrame(() => { due = 0; ends() })
  }, true)
  // Puts a thread that comes back where you were in it, if you had left its end.
  app.back = chat => {
    const at = places.get(chat.dataset.of), n = at && named(at.name)
    if (!n) return false
    chat.scrollTop += n.getBoundingClientRect().top - chat.getBoundingClientRect().top - at.off
    return true
  }

  // ---- what you mark
  const bar = document.createElement('div')
  bar.className = 'marks g thick'; bar.setAttribute('role', 'toolbar'); bar.setAttribute('aria-label', 'What to do with what you marked')
  const button = (name, what, go) => { const b = bar.appendChild(document.createElement('button')); b.className = 'pk'; b.append(Object.assign(document.createElement('span'), { className: 'i', innerHTML: `<svg viewBox="0 0 24 24">${ICONS[name]}</svg>` }), what); b.addEventListener('click', go); return b }
  let said = null, pressing = false
  // Lines of a change that are marked are taken like those you press.
  const about = button('message-square-plus', 'Say something about it', () => { const [a, z] = said?.lines ?? []; hide(); getSelection()?.removeAllRanges(); if (a) { app.event('click', a); if (z !== a) app.event('shift+click', z) } })
  const quote = button('text-quote', 'Quote', () => { const s = said, over = document.querySelector('.big.whole [aria-label=Close]'); hide(); over?.click(); if (s) app.event('quote', s.at, s.text) })
  button('copy', 'Copy', () => { navigator.clipboard?.writeText(chosen(app)?.text ?? said?.text ?? '').catch(() => {}); hide() })
  const from = button('volume-2', 'Read from here', () => { const s = said; hide(); if (s) { start = s.range; app.event('aloud', s.at) } })
  bar.addEventListener('pointerdown', ev => { ev.preventDefault(); pressing = true })
  bar.addEventListener('click', () => { pressing = false })
  addEventListener('pointerup', () => { setTimeout(() => { pressing = false }, 120) }, true)
  function hide() { page_bar = null; if (bar.isConnected) bar.remove() }
  function show(text, at, r, lines, change, page, range = null, frame = null) {
    page_bar = page ? { frame, top: frame?.getBoundingClientRect().top ?? 0 } : null
    said = { at, text, range, lines }
    about.hidden = !lines.length; quote.hidden = change
    from.hidden = change || page || root.dataset.aloud !== 'yes' || !globalThis.speechSynthesis
    document.body.append(bar)
    bar.classList.toggle('over', !!document.querySelector('.big.whole'))
    const under = r.top < 70 || matchMedia('(hover: none)').matches
    bar.style.left = Math.max(10, Math.min(r.left + r.width / 2 - bar.offsetWidth / 2, innerWidth - bar.offsetWidth - 10)) + 'px'
    bar.put = Math.max(10, Math.min(under ? r.bottom + 12 : r.top - bar.offsetHeight - 8, innerHeight - bar.offsetHeight - 10))
    bar.style.top = bar.put + 'px'
  }
  function marks() {
    if (pressing || page_bar && !String(getSelection() ?? '').trim()) return
    const s = getSelection(), text = String(s ?? '').trim(), node = s?.anchorNode
    const near = q => (node?.nodeType === 1 ? node : node?.parentElement)?.closest?.(q), at = near('[data-quotes]') ?? near('.beside .diff')
    if (!text || !at || !root.contains(at) || !at.contains(s.focusNode)) return hide()
    const change = at.matches('.diff'), range = s.getRangeAt(0).cloneRange()
    let lines = change ? [...at.querySelectorAll('.l[data-row]')].filter(l => range.intersectsNode(l)) : []
    if (change) lines = lines.length ? [lines[0], lines.at(-1)] : []
    show(text, at, range.getBoundingClientRect(), lines, change, false, range)
  }
  app.marked = (frame, data) => {
    const text = data.marked.trim()
    // Losing focus does not unmark the words: the bar may still be pressed.
    if (!text) { if (data.why !== 'blur' && !pressing && !bar.contains(document.activeElement)) hide(); return }
    // The frame in the large view is a copy: what is quoted belongs to the one in the thread.
    const f = frame.closest('.big') ? [...document.querySelectorAll('iframe[data-page]')].find(f => !f.closest('.big') && f.dataset.page === frame.dataset.page) : frame
    const at = f?.closest('[data-quotes]')
    if (!at || !root.contains(at)) return
    const num = k => typeof data[k] === 'number' && Number.isFinite(data[k]) ? data[k] : 0
    const box = frame.getBoundingClientRect()
    const left = box.left + num('left'), right = box.left + num('right'), top = box.top + num('top'), bottom = box.top + num('bottom')
    show(text, at, { left, right, top, bottom, width: right - left }, [], false, true, null, frame)
  }
  let soon = 0
  document.addEventListener('selectionchange', () => { clearTimeout(soon); if (!String(getSelection() ?? '').trim()) { if (!page_bar) hide(); return }; soon = setTimeout(() => { if (!down) marks() }, 250) })
  let down = false
  addEventListener('pointerdown', ev => { down = true; if (!bar.contains(ev.target)) hide() }, true)
  addEventListener('pointerup', () => { down = false; clearTimeout(soon); soon = setTimeout(marks, 30) }, true)
  addEventListener('keydown', ev => { if (ev.key === 'Escape') hide() }, true)

  // ---- a voice of the device itself, sentence by sentence, so that it can stop, go on and go back
  const says = globalThis.speechSynthesis
  let start = null, parts = [], at = 0, turn = 0, goes = false
  const light = globalThis.CSS?.highlights && globalThis.Highlight ? range => { CSS.highlights.delete('aloud'); if (range) CSS.highlights.set('aloud', new Highlight(range)) } : () => {}
  // The sentences of a message, each with where it stands; code is not read.
  function sentences(msg) {
    const out = []
    const drawn = root.dataset.math === 'yes' || document.documentElement?.dataset?.math === 'yes'
    for (const block of msg.querySelectorAll('.md :is(p, li, h1, h2, h3, h4, h5, h6, td, th)')) {
      if (block.closest('pre, .rolls.rendered') || block.querySelector('p, li')) continue
      // A drawn formula's words stand in the text where it is, so the sentence cutter sees one sentence.
      const nodes = [], walk = document.createTreeWalker(block, 5)
      let text = ''
      for (let n; (n = walk.nextNode());) {
        if (n.nodeType === 3) {
          if (!n.parentElement.closest('math, svg') && (drawn ? !n.parentElement.closest('.tex .raw') : true)) { nodes.push([text.length, n]); text += n.data }
        } else if (drawn && n.tagName?.toLowerCase() === 'math' && n.getAttribute('aria-label')) {
          const label = n.getAttribute('aria-label').trim() + (n.getAttribute('display') === 'block' ? '.' : '')
          nodes.push([text.length, n])
          text += label
        }
      }
      const spot = (i, end) => {
        let k = nodes.length - 1
        while (k > 0 && (end ? nodes[k][0] >= i : nodes[k][0] > i)) k--
        return nodes[k]?.[1]?.nodeType === 3 ? [nodes[k][1], i - nodes[k][0]] : [nodes[k]?.[1], end ? 'after' : 'before']
      }
      const cut = globalThis.Intl?.Segmenter ? [...new Intl.Segmenter(undefined, { granularity: 'sentence' }).segment(text)].map(s => [s.index, s.segment]) : [[0, text]]
      for (const [i, words] of cut) {
        if (!words.trim()) continue
        const range = document.createRange()
        const from = spot(i), to = spot(i + words.trimEnd().length, true)
        if (typeof from[1] === 'string') range.setStartBefore(from[0]); else range.setStart(...from)
        if (typeof to[1] === 'string') range.setEndAfter(to[0]); else range.setEnd(...to)
        out.push({ words: words.trim(), range })
      }
    }
    return out
  }
  function say() {
    const mine = ++turn
    says.cancel()
    const p = parts[at]
    if (!p) { light(null); goes = false; return app.event('spoken', null) }
    light(p.range)
    const box = p.range.getBoundingClientRect()
    if (box.top < 90 || box.bottom > innerHeight - 190) p.range.startContainer.parentElement?.scrollIntoView({ block: 'center', behavior: smooth() })
    const words = new SpeechSynthesisUtterance(p.words), here = says.getVoices().filter(v => v.localService)
    words.voice = here.find(v => v.default) ?? here.find(v => v.lang.startsWith(navigator.language.slice(0, 2))) ?? here[0] ?? null
    // Only a voice of this device: what an agent wrote goes to nobody.
    if (!words.voice) { light(null); return app.event('spoken', null) }
    words.rate = Number(root.dataset.speed) || 1
    words.onend = () => { if (mine === turn && goes) { at++; say() } }
    words.onerror = () => { if (mine === turn && goes) { light(null); goes = false; app.event('spoken', null) } }
    says.speak(words)
  }
  const voice = {
    read(name) {
      const msg = named(name)
      if (!says || !msg) return app.event('spoken', null)
      parts = sentences(msg); at = 0
      if (start) { const i = parts.findIndex(p => p.range.compareBoundaryPoints(Range.END_TO_START, start) > 0); if (i > 0) at = i }
      start = null; goes = true; say()
    },
    pause() { goes = false; turn++; says?.cancel() },
    go() { goes = true; say() },
    next() { if (at + 1 < parts.length) { at++; if (goes) say(); else light(parts[at].range) } },
    before() { if (at > 0) at--; if (goes) say(); else light(parts[at]?.range) },
    speed() { if (goes) say() },
    stop() { goes = false; turn++; says?.cancel(); light(null) },
  }
  addEventListener('pagehide', () => says?.cancel())

  // ---- times that go on
  setInterval(() => { for (const t of $$('time[data-from]')) { const now = lasted(Date.now() + ahead() - t.dataset.from); if (t.textContent !== now) t.textContent = now } }, 1000)
  const ahead = () => Number(root.dataset.ahead) || 0
}
