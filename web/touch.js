// How the page moves under a hand: presses give way at once and spring back, lists glide to where
// they belong, sheets and pages follow the finger, and what leaves gets the time to do so. Nothing
// here knows what a press means; a drag that ends in one presses the button that is there for it.

const calm = globalThis.matchMedia?.('(prefers-reduced-motion: reduce)'), touch = globalThis.matchMedia?.('(hover: none)')
const phone = () => innerWidth <= 720

let last // The box of the button that was pressed last: menus grow out of it.
export const move = {
  calm: () => !calm || calm.matches || document.documentElement.dataset.motion === 'less',
  keys: () => !touch?.matches,
  pressed(el) { if (el && !el.closest('.menu')) last = el.getBoundingClientRect() },
  // What lay over the page goes back the way it came, out of the tree but still in sight.
  left(n) {
    if (move.calm() || !n.matches?.('.veil, .float, .word, .undone')) return
    n.inert = true; n.classList.add('out')
    for (const m of n.querySelectorAll('.menu')) m.classList.add('out')
    document.body.append(n)
    setTimeout(() => n.remove(), 450)
  },
}

let spring
function glide(el, from, ms = 500) {
  if (move.calm() || !el.animate) return
  spring ??= getComputedStyle(document.documentElement).getPropertyValue('--spring').trim()
  const go = easing => el.animate([{ transform: from }, { transform: 'none' }], { duration: ms, easing })
  try { go(spring) } catch { go('cubic-bezier(.32,.72,0,1)') }
}

export function moves(root, app) {
  const $ = s => root.querySelector(s), $$ = s => root.querySelectorAll(s)

  // ---- around a change of the page
  let field // Where you were typing before something was laid over it.
  let came = 0 // When this thread came up: what still loads then moves nothing, it just is there.
  let following = true // Whether the thread follows its live end; only a hand scrolling away lets go.
  let chat_top = 0 // Where .chat stood at the last move or scroll, so the first hand move is seen.
  const tops = new WeakMap() // The same for a running output's own box, without relying on its attributes.
  const at_end = n => Math.abs(n.scrollTop - (n.scrollHeight - n.clientHeight)) <= 8
  app.follow = () => { following = true }
  app.let_go = () => { following = false }
  app.paged = () => { const chat = $('.chat'); if (chat) chat_top = chat.scrollTop }
  let aim_el = null, aim_timer = 0, finger = false // A button inside the thread held by a resting hand.
  const aims = () => !!aim_el?.isConnected
  const loosen = () => {
    clearTimeout(aim_timer); aim_timer = 0
    if (!aims()) return
    aim_el = null
    const chat = $('.chat')
    if (chat && following) chat.scrollTo({ top: chat.scrollHeight, behavior: move.calm() ? 'auto' : 'smooth' })
  }
  const hold = (el, chat) => {
    if (aim_el === el) return
    if (!el) { loosen(); return }
    if (chat) chat.scrollTo({ top: chat.scrollTop, behavior: 'instant' })
    aim_el = el; aim_timer = 0
    if (chat && !at_end(chat)) aim_timer = setTimeout(loosen, 1000)
  }
  app.aim_before = () => aims() ? aim_el.getBoundingClientRect().top : null
  app.aim_after = top => {
    if (top === null || !aims()) return
    const d = aim_el.getBoundingClientRect().top - top
    const chat = $('.chat')
    if (d && chat) { chat.scrollTop += d; chat_top = chat.scrollTop }
    if (chat && following && !at_end(chat) && !aim_timer) aim_timer = setTimeout(loosen, 1000)
  }
  app.before = () => {
    const rows = new Map([...$$('.swipe')].map(n => [n, n.getBoundingClientRect().top]))
    const comp = $('.page .comp')?.getBoundingClientRect()
    const chat = $('.chat'), high = chat?.scrollHeight, aim_top = app.aim_before()
    const veil = $('.veil'), at = document.activeElement
    return () => {
      for (const [n, top] of rows) { if (!n.isConnected) continue; const d = top - n.getBoundingClientRect().top; if (d) glide(n, `translateY(${d}px)`) }
      const box = $('.page .comp')
      if (comp?.width && box) { const r = box.getBoundingClientRect(), dy = comp.top - r.top; if (Math.abs(dy) > 60) glide(box, `translate(${comp.left - r.left}px,${dy}px)`, 560) }
      const now = $('.chat')
      if (now !== chat) { came = performance.now(); following = true }
      if (now && now !== chat && app.back?.(now)) { following = at_end(now); chat_top = now.scrollTop }
      else if (now && now !== chat && root.dataset.land === 'mine') { const say = [...now.querySelectorAll('.say')].pop(); if (say) now.scrollTop = say.offsetTop - 80; chat_top = now.scrollTop }
      else if (now && now !== chat) { now.scrollTop = now.scrollHeight; chat_top = now.scrollTop }
      // One who follows the end goes along with what comes. What lies under a resting hand
      // does not move: the shift after this draw cancels just the lines put above that button.
      else if (now && !aims() && following && now.scrollHeight !== high) {
        { now.scrollTo({ top: now.scrollHeight, behavior: performance.now() - came > 1500 && !move.calm() ? 'smooth' : 'auto' }); chat_top = now.scrollTop }
      }
      app.aim_after(aim_top)
      const over = $('.veil')
      if (over && !veil) { field = at; if (!move.keys()) at?.blur?.() }
      for (const kid of root.children) kid.inert = !!over && kid !== over
      // On a phone a field that takes the focus by itself throws the keyboard up; there you tap it.
      const fresh = [...$$('[autofocus]')].filter(n => !n.met)
      for (const n of fresh) n.met = true
      if (fresh.length && move.keys()) fresh[fresh.length - 1].focus({ preventScroll: true })
      else if (over && !over.contains(document.activeElement)) { over.firstChild.tabIndex = -1; over.firstChild.focus({ preventScroll: true }) }
      if (!over && veil && field?.isConnected) { field.focus({ preventScroll: true }); field = null }
    }
  }
  // One measured height for the box at the bottom, so the arrow, "aloud", the fade and the room at
  // the end all stay clear of it whether there is a line above the field or a long one in it.
  const box_h = () => {
    const box = document.querySelector?.('.compose')
    if (box) document.documentElement.style.setProperty('--compose-h', Math.round(box.getBoundingClientRect().height) + 'px')
  }
  let box_seen = null, box_watch = null
  const watch_box = () => {
    const box = document.querySelector?.('.compose')
    if (box === box_seen) return
    box_seen = box
    box_watch?.disconnect()
    if (box && globalThis.ResizeObserver) { box_watch = new ResizeObserver(box_h); box_watch.observe(box) }
    box_h()
  }
  app.drawn = () => {
    watch_box()
    // How you like it is said on the page itself, where also what lies outside the app takes it from.
    const page = document.documentElement
    for (const k in root.dataset) if (page.dataset[k] !== root.dataset[k]) { page.dataset[k] = root.dataset[k]; if (k === 'vars') page.style.cssText = root.dataset.vars }
    for (const m of $$('.menu')) if (!m.put) grow(m); else if (m.offsetWidth !== m.wide) stay(m)
    for (const n of $$('.rests')) lay(n)
    for (const f of $$('.comp textarea')) tall(f)
    slides()
    trail()
    fades()
    for (const pre of $$('.gave')) {
      const end = pre.scrollHeight - pre.clientHeight, drawnEnd = +(pre.dataset.end ?? end)
      const atEnd = Math.abs(pre.scrollTop - end) <= 8 || Math.abs(pre.scrollTop - drawnEnd) <= 8
      pre.dataset.end = String(end)
      if (pre.dataset.follow !== 'no' || atEnd) { pre.scrollTop = pre.scrollHeight; pre.dataset.follow = '' }
      tops.set(pre, pre.scrollTop)
    }
    for (const e of $$('.gave-edge')) { const most = Math.min(640, Math.floor(innerHeight * 0.6)); e.dataset.vmax = most; e.setAttribute('aria-valuemax', String(most)) }
  }
  // Only a hand going up lets go of the end: new output makes scrollHeight grow, not scrollTop shrink.
  root.addEventListener('scroll', ev => {
    const p = ev.target
    if (p === $('.chat')) {
      const now = p.scrollTop, was = chat_top
      chat_top = now
      if (at_end(p)) following = true
      else if (now < was - 1) following = false
      return
    }
    const gave = p.closest?.('.gave'); if (!gave) return
    const now = gave.scrollTop, was = tops.get(gave) ?? now
    tops.set(gave, now)
    const end = gave.scrollHeight - gave.clientHeight, drawnEnd = +(gave.dataset.end ?? end)
    if (at_end(gave) || Math.abs(now - drawnEnd) <= 8) gave.dataset.follow = ''
    else if (now < was - 1) gave.dataset.follow = 'no'
  }, true)
  // A step opened inside the region makes it that much taller, so its output does not scroll in a slot.
  const grown = n => {
    const more = [...n.querySelectorAll('details[open]')].reduce((h, d) => h + d.offsetHeight - d.firstElementChild.offsetHeight, 0)
    n.style.maxHeight = more ? 'calc(min(18rem, 50dvh) + ' + more + 'px)' : ''
  }
  const fades = () => { for (const n of $$('.tool-calls, .list')) { if (n.matches?.('.tool-calls')) grown(n); n.classList.toggle('fade-top', n.scrollTop > 1); n.classList.toggle('fade-bottom', n.scrollHeight - n.clientHeight - n.scrollTop > 1) } }
  root.addEventListener('scroll', ev => { if (ev.target.closest?.('.tool-calls, .list')) fades() }, true)
  addEventListener('resize', () => { slides(); fades() })
  root.addEventListener('toggle', fades, true)

  // ---- the row under the mouse says more about itself after a moment
  let over = null, soon = 0
  root.addEventListener('pointerover', ev => {
    const c = ev.pointerType === 'mouse' && ev.target.closest?.('.swipe[data-row] .card') || null
    if (c === over) return
    clearTimeout(soon); over = c
    if ($('.rests')) app.event('unrest', null)
    if (c && !drag) soon = setTimeout(() => { if (over === c && !drag && !$('.menu, .veil')) app.event('rest', c) }, 550)
  })
  function lay(n) {
    if (!over?.isConnected) return
    const r = over.getBoundingClientRect()
    n.style.left = r.right + 14 + 'px'; n.style.top = Math.max(10, Math.min(r.top, innerHeight - n.offsetHeight - 10)) + 'px'
  }
  // Once you press, you know what it is.
  root.addEventListener('pointerdown', () => { clearTimeout(soon); if ($('.rests')) app.event('unrest', null) }, true)
  // ---- its menu comes with the other button of the mouse, or when a finger stays on it
  const menu = (c, x, y) => { last = { left: x, top: y, bottom: y, width: 0 }; clearTimeout(soon); app.event('menu', c) }
  root.addEventListener('contextmenu', ev => {
    const c = ev.target.closest?.('.swipe[data-row] .card')
    if (!c) return
    ev.preventDefault()
    if (ev.pointerType !== 'touch') menu(c, ev.clientX, ev.clientY)
  })

  // ---- where you do something: in the thread, or in what stands beside it
  let beside = false
  for (const e of ['pointerdown', 'focusin']) root.addEventListener(e, ev => { const now = !!ev.target.closest?.('.beside'); if (now !== beside) app.event('aside', null, (beside = now) ? 'yes' : 'no') }, true)

  // ---- lines of a change are taken by drawing along their numbers
  root.addEventListener('pointerdown', ev => {
    const a = ev.pointerType === 'mouse' && !ev.button && !ev.shiftKey && ev.target.matches?.('.l[data-row]>span') && ev.target.closest('.l')
    if (!a) return
    ev.preventDefault()
    let z = a
    const all = [...a.closest('.diff').querySelectorAll('.l[data-row]')], from = all.indexOf(a)
    const go = m => {
      const l = document.elementFromPoint(m.clientX, m.clientY)?.closest?.('.l[data-row]'), to = all.indexOf(l)
      if (to < 0 || l === z) return
      z = l; all.forEach((x, i) => x.classList.toggle('draws', i >= Math.min(from, to) && i <= Math.max(from, to)))
    }
    const end = () => {
      removeEventListener('pointermove', go); all.forEach(x => x.classList.remove('draws'))
      if (z !== a) { app.event('click', a); app.event('shift+click', z); addEventListener('click', stop, { capture: true, once: true }); setTimeout(() => removeEventListener('click', stop, true)) }
    }
    const stop = c => { c.stopPropagation(); c.preventDefault() }
    addEventListener('pointermove', go); addEventListener('pointerup', end, { once: true })
  })

  // ---- the edge of the list, and that of what stands beside a thread
  root.addEventListener('pointerdown', ev => {
    const e = ev.target.closest?.('.edge')
    if (!e || ev.button) return
    ev.preventDefault(); e.setPointerCapture(ev.pointerId); root.classList.add('sizing')
    const left = e.matches('.left'), box = (left ? e.closest('.beside') : $('.side')).getBoundingClientRect(), name = left ? '--wide' : '--side'
    const from = left ? box.right + (ev.clientX - box.left) : box.right - ev.clientX, least = left ? 340 : 220, most = left ? Math.max(340, innerWidth - 700) : 520
    let wide = 0
    const go = m => { wide = Math.round(Math.max(least, Math.min(most, left ? from - m.clientX : from + m.clientX))); root.style.setProperty(name, wide + 'px') }
    const end = () => { e.removeEventListener('pointermove', go); root.classList.remove('sizing'); if (wide) app.event('wide', e, String(wide)); requestAnimationFrame(() => root.style.removeProperty(name)) }
    e.addEventListener('pointermove', go); e.addEventListener('lostpointercapture', end, { once: true })
  })
  root.addEventListener('dblclick', ev => { const e = ev.target.closest?.('.edge'); if (e) app.event('wide', e, e.matches('.left') ? '' : '288'); else if (ev.target.closest?.('.gave-edge')) app.event('wide', ev.target, '') })
  // ---- the separator under a step's output
  root.addEventListener('pointerdown', ev => {
    const e = ev.target.closest?.('.gave-edge'), box = e?.previousElementSibling
    if (!e || ev.button || !box) return
    ev.preventDefault(); e.setPointerCapture(ev.pointerId)
    const offset = ev.clientY - box.offsetHeight, most = Math.min(640, Math.floor(innerHeight * 0.6))
    let h = 0
    const go = m => { h = Math.round(Math.max(16, Math.min(most, m.clientY - offset))); box.style.height = h + 'px'; box.style.maxHeight = 'none'; e.setAttribute('aria-valuenow', String(h)) }
    const end = () => { e.removeEventListener('pointermove', go); if (h) app.event('wide', e, String(h)) }
    e.addEventListener('pointermove', go); e.addEventListener('lostpointercapture', end, { once: true })
  })
  // Keys count from how tall the box is now, which short output leaves far under what the app assumes.
  root.addEventListener('keydown', ev => {
    const e = ev.target.closest?.('.gave-edge'), box = e?.previousElementSibling
    if (!box || !['ArrowUp', 'ArrowDown', 'Home', 'End', 'Enter'].includes(ev.key)) return
    const most = Math.min(640, Math.floor(innerHeight * 0.6))
    const to = { Home: 16, End: most, ArrowUp: box.offsetHeight - 16, ArrowDown: box.offsetHeight + 16 }[ev.key]
    ev.preventDefault(); ev.stopPropagation(); app.event('wide', e, ev.key === 'Enter' ? '' : String(Math.max(16, Math.min(most, to))))
  }, true)
  globalThis.visualViewport?.addEventListener('resize', () => { document.body.style.setProperty('--high', visualViewport.height + 'px'); const c = $('.chat'); if (c) c.scrollTop = c.scrollHeight })

  function grow(m) {
    m.put = true
    const field = m.querySelector('input')
    if (move.keys()) (field ?? m.querySelector('.pick'))?.focus({ preventScroll: true })
    if (m.matches('.runs')) { m.querySelector('.pick .i[icon=check]')?.scrollIntoView?.({ block: 'center' }); if (phone()) return }
    const r = last ?? { left: 20, top: 60, bottom: 90, width: 40 }, up = r.top > innerHeight / 2
    if (up) m.style.bottom = innerHeight - r.top + 6 + 'px'; else m.style.top = r.bottom + 6 + 'px'
    m.from = r; m.style.setProperty('--oy', up ? '100%' : '0'); stay(m)
  }
  // It lies under what was pressed, and all of it on the page.
  function stay(m) {
    if (!m.from) return
    const x = Math.max(10, Math.min(m.from.left, innerWidth - m.offsetWidth - 10))
    // What doesn't fit under or over it is scrolled to.
    m.most ??= parseFloat(getComputedStyle(m).maxHeight) || innerHeight
    m.style.maxHeight = Math.min(m.most, (m.style.bottom ? m.from.top : innerHeight - m.from.bottom) - 16) + 'px'
    m.wide = m.offsetWidth; m.style.left = x + 'px'; m.style.setProperty('--ox', m.from.left + m.from.width / 2 - x + 'px')
  }
  function tall(f) {
    if (f.was === f.value + f.offsetWidth) return
    f.was = f.value + f.offsetWidth
    f.style.height = 'auto'; f.style.height = Math.min(200, f.scrollHeight) + 'px'
    box_h()
  }
  root.addEventListener('input', ev => { if (ev.target.matches('.comp textarea')) tall(ev.target) })
  // The mark behind the chosen one of a few slides over to the next.
  function slides() {
    for (const el of $$('.slide')) {
      const on = el.querySelector(':scope > .on')
      // One that is chosen and lies outside of what can be seen of the row comes into it.
      if (on && el.at !== on) { el.at = on; if (on.offsetLeft < el.scrollLeft || on.offsetLeft + on.offsetWidth > el.scrollLeft + el.clientWidth) el.scrollLeft = on.offsetLeft - 20 }
      for (const [k, v] of on ? [['x', on.offsetLeft], ['y', on.offsetTop], ['w', on.offsetWidth], ['h', on.offsetHeight]] : [['w', 0]]) el.style.setProperty('--s' + k, v + 'px')
    }
  }
  // The arrow keys go through a menu.
  root.addEventListener('keydown', ev => {
    const all = [...$$('.menu .pick')], i = all.indexOf(document.activeElement), by = { ArrowDown: 1, ArrowUp: -1 }[ev.key]
    if (i < 0 && by === 1 && document.activeElement?.closest?.('.menu') && all.length) { ev.preventDefault(); return all[0].focus() }
    if (i >= 0 && by) { ev.preventDefault(); all[(i + by + all.length) % all.length].focus() }
  })

  // The way back of the phone itself, by its button or from the edge of the screen, leads back here too.
  const back = () => root.classList.contains('panel') ? $('.beside .phoneonly .tool') : $('.page .back .tool')
  let deep = 0, far = 0
  function trail() {
    // On a computer the browser's own way back goes through what you looked at.
    if (!phone()) {
      const n = +(root.dataset.deep ?? 0)
      try {
        if (n > far) while (far < n) history.pushState({ far: ++far }, '')
        else if (n !== far) { const by = n - far; far = n; quiet = true; history.go(by) }
      } catch {}
      return
    }
    const now = !phone() || root.classList.contains('bare') ? 0 : (root.classList.contains('in') ? 1 : 0) + (root.classList.contains('panel') ? 1 : 0)
    // A page inside another page may not be let near the history; then there are the buttons.
    try {
      if (now > deep) history.pushState({ deep: now }, '')
      else if (now < deep && history.state?.deep === deep) { quiet = true; history.go(now - deep) }
    } catch {}
    deep = now
  }
  let quiet = false
  addEventListener('popstate', ev => { if (quiet) { quiet = false; return } if (!phone()) { const to = ev.state?.far ?? 0, way = to < far ? 'back' : 'forth'; far = to; return void app.event('walk', null, way) } deep = Math.max(0, deep - 1); const b = $('.veil') ? null : back(); if (b) press(b); else if ($('.veil')) press($('.veil')) })

  const press = el => el && el.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true }))

  // ---- press: the part gives way at once, and light gathers where it is touched
  root.addEventListener('pointerdown', ev => {
    const b = ev.target.closest?.('button'), g = ev.target.closest?.('.lit')
    if (b && !b.disabled) b.classList.add('down')
    if (g) { const r = g.getBoundingClientRect(); g.style.setProperty('--x', ev.clientX - r.left + 'px'); g.style.setProperty('--y', ev.clientY - r.top + 'px'); g.classList.add('down') }
  }, { passive: true })
  const lift = () => setTimeout(() => $$('.down').forEach(n => n.classList.remove('down')), 60)
  for (const e of ['pointerup', 'pointercancel', 'blur']) addEventListener(e, lift)

  // Native dragging of text or buttons cancels the pointer stream our own drags follow.
  root.addEventListener('dragstart', ev => ev.preventDefault())

  // ---- drag: pages go back to the right, sheets go down, a thread slides aside to show what can be
  // done with it. Each can be caught while it still moves, and speed counts as much as distance.
  let drag = null, moved = false, stays = 0, held = false
  // Only a button inside the thread is held: a mouse on one in the middle is let go after a second,
  // and a finger holds only while it is down. Elsewhere, the thread follows as if no hand were there.
  root.addEventListener('pointermove', ev => {
    const btn = ev.target.closest?.('button')
    const over = !!(btn && btn.closest('.chat') && (ev.pointerType === 'mouse' || finger))
    hold(over ? btn : null, $('.chat'))
    if (over && aim_timer) { clearTimeout(aim_timer); aim_timer = setTimeout(loosen, 1000) }
  }, { passive: true })
  const unaim = () => { finger = false; loosen() }
  for (const e of ['pointerup', 'pointercancel', 'blur']) addEventListener(e, unaim)
  root.addEventListener('pointerdown', ev => {
    if (ev.pointerType === 'mouse') return
    finger = true
    const btn = ev.target.closest?.('button')
    if (btn?.closest('.chat')) { hold(btn, $('.chat')); aim_timer = 0 }
  }, { passive: true })
  root.addEventListener('touchmove', ev => { if (held && ev.cancelable) ev.preventDefault() }, { passive: false })
  const shift = el => (getComputedStyle(el).translate || '0').split(' ').map(parseFloat).map(n => n || 0)
  const soft = (over, room) => over / (1 + Math.abs(over) / room)
  const open = (row, wide) => { row.classList.toggle('slid', wide > 0); row.classList.add('snap'); row.querySelector('.card').style.translate = -wide + 'px 0'; row.style.setProperty('--shown', wide ? 1 : 0) }
  const shut = but => $$('.swipe.slid').forEach(r => r !== but && open(r, 0))
  const KINDS = {
    // A row that goes to another place among the others, in an order of your own.
    order: {
      y: true,
      start(d) {
        d.all = [...$$('.thrs > *')]
        const end = d.all.findIndex((n, i) => i && n.matches('.sec:not(.head-of)'))
        d.all = d.all.slice(0, end < 0 ? undefined : end).filter(n => n.dataset.row !== undefined)
        d.at = d.to = d.all.indexOf(d.row); d.tops = d.all.map(n => n.offsetTop); d.high = d.row.offsetHeight + 2; d.from = 0
        d.row.classList.add('lifted')
      },
      move(d, n) {
        const mid = d.tops[d.at] + n + d.high / 2
        d.row.style.translate = `0 ${n}px`; d.to = d.at
        d.all.forEach((e, i) => {
          if (i === d.at) return
          const half = d.tops[i] + e.offsetHeight / 2, by = i < d.at && mid < half ? 1 : i > d.at && mid > half ? -1 : 0
          d.to -= by; e.style.translate = by ? `0 ${by * d.high}px` : ''
        })
      },
      end(d) { for (const e of d.all) e.style.translate = ''; d.row.classList.remove('lifted'); if (d.to !== d.at) app.event('drop', d.row.querySelector('.card'), String(d.to - d.at)) },
    },
    sheet: {
      y: true,
      start: d => { d.el.classList.add('held'); d.from = shift(d.el)[1] || 0 },
      move: (d, n) => d.el.style.setProperty('--drag', (n < 0 ? soft(n, 60) : n) + 'px'),
      end(d, n, speed) { d.el.classList.remove('held'); if (n > 130 || speed > .5) press($('.veil')); else d.el.style.setProperty('--drag', '0px') },
    },
    page: {
      start: d => { d.from = Math.max(0, shift(d.el)[0]); root.classList.add('held') },
      move: (d, n) => root.style.setProperty('--pull', Math.max(0, n) + 'px'),
      end(d, n, speed) { root.classList.remove('held'); root.style.setProperty('--pull', '0px'); if (n > innerWidth * .4 || speed > .45) press(back()) },
    },
    row: {
      start: d => { shut(d.row); d.wide = d.row.querySelectorAll('.acts button').length * 60 + 6; d.from = shift(d.el)[0] || 0; d.row.classList.remove('snap') },
      move(d, n) { const x = n > 0 ? soft(n, 40) : n < -d.wide ? -d.wide + soft(n + d.wide, 50) : n; d.el.style.translate = x + 'px 0'; d.row.style.setProperty('--shown', Math.min(1, Math.max(0, -x / d.wide))) },
      end(d, n, speed) {
        const full = d.row.querySelector('.acts button')
        if (full && n < -(d.wide + 44)) { open(d.row, 0); return press(full) }
        open(d.row, speed < -.3 || (n < -d.wide / 2 && speed < .3) ? d.wide : 0)
      },
    },
  }
  root.addEventListener('pointerdown', ev => {
    moved = false
    if (!ev.isPrimary || ev.button || !ev.target.closest) return
    const at = ev.target, row = at.closest('.swipe'), sheet = phone() && at.closest('.grab, .dlg .q') && at.closest('.dlg')
    const page = phone() && !root.classList.contains('bare') && !at.closest('.diff, .slide, input, textarea, select, pre, .veil, .float, .md table') && at.closest('.beside, .page')
    if (!row) shut()
    const own = root.dataset.order === 'mine' && row?.dataset.row !== undefined
    clearTimeout(stays); held = false
    // A finger that stays on a row opens its menu; in an order of your own it lifts the row first.
    if (row?.dataset.row !== undefined && ev.pointerType !== 'mouse') stays = setTimeout(() => {
      if (!drag || drag.on || !row.isConnected) return
      held = moved = true; navigator.vibrate?.(10); lift()
      if (own) { drag = { ...drag, kind: 'order' }; row.classList.add('lifted') } else { drag = null; menu(row.querySelector('.card'), ev.clientX, ev.clientY) }
    }, 480)
    drag = own && ev.pointerType === 'mouse' ? { kind: 'order', row, el: row } : sheet ? { kind: 'sheet', el: sheet } : row && ev.pointerType !== 'mouse' ? { kind: 'row', row, el: row.querySelector('.card') } : page ? { kind: 'page', el: page } : null
    if (drag) Object.assign(drag, { id: ev.pointerId, x: ev.clientX, y: ev.clientY, on: false, last: [] })
  }, { passive: true })
  addEventListener('pointermove', ev => {
    const d = drag
    if (!d || ev.pointerId !== d.id) return
    const k = KINDS[d.kind], dx = ev.clientX - d.x, dy = ev.clientY - d.y, along = k.y ? dy : dx, across = k.y ? dx : dy
    if (Math.abs(dx) + Math.abs(dy) > 12) clearTimeout(stays)
    if (!d.on) {
      if (d.kind !== 'order' && Math.abs(across) > 12 && Math.abs(across) > Math.abs(along)) return drag = null
      if (Math.abs(along) < 9) return
      if (d.kind === 'page' && along < 0) return drag = null
      d.on = moved = true; d.zero = k.y ? ev.clientY : ev.clientX; k.start(d); lift()
    }
    const at = k.y ? ev.clientY : ev.clientX
    d.last.push([at, ev.timeStamp]); if (d.last.length > 5) d.last.shift()
    d.now = d.from + at - d.zero; k.move(d, d.now)
  }, { passive: true })
  const drop = ev => {
    const d = drag; drag = null
    clearTimeout(stays)
    if (d?.kind === 'order' && !d.on) { d.row.classList.remove('lifted'); if (held) { held = false; menu(d.row.querySelector('.card'), d.x, d.y); setTimeout(() => moved = false, 50) } }
    held = false
    if (!d?.on) return
    const [a, t] = d.last[0], [b, u] = d.last[d.last.length - 1], still = ev.timeStamp - u > 80
    KINDS[d.kind].end(d, d.now, still || u === t ? 0 : (b - a) / (u - t))
    setTimeout(() => moved = false, 50)
  }
  addEventListener('pointerup', drop); addEventListener('pointercancel', drop)
  // A drag is no press, and beside an open row a press only closes it.
  addEventListener('click', ev => { if (ev.isTrusted && (moved || ev.target.closest?.('.swipe.slid .card'))) { ev.stopPropagation(); ev.preventDefault(); shut() } }, true)

  // Ordinary presses are left to the browser. Only when the page moved the button away under a still
  // pointer do we send the press to the button it went down on; a drag or a hand that moved still wins.
  let went = null
  const stop = ev => { ev.stopPropagation(); ev.preventDefault() }
  addEventListener('pointerdown', ev => {
    if (!ev.isPrimary || ev.button) return
    const b = ev.target.closest?.('button')
    went = b && !b.disabled ? { b, id: ev.pointerId, x: ev.clientX, y: ev.clientY } : null
  }, true)
  for (const e of ['pointercancel', 'blur']) addEventListener(e, () => { went = null })
  addEventListener('pointerup', ev => {
    const w = went
    went = null
    if (!w || w.id !== ev.pointerId || moved || !w.b.isConnected || w.b.disabled) return
    if (Math.abs(ev.clientX - w.x) + Math.abs(ev.clientY - w.y) > 12) return
    const over = document.elementFromPoint?.(ev.clientX, ev.clientY)
    if (over && w.b.contains(over)) return
    w.b.click()
    addEventListener('click', stop, { capture: true, once: true })
    setTimeout(() => removeEventListener('click', stop, true), 100)
  }, true)

  // ---- the parts of a thread row in settings move by dragging
  root.addEventListener('pointerdown', ev => {
    const chip = ev.target.closest?.('[data-row-chip]')
    if (!chip || ev.button || ev.target.closest?.('[data-row-form], .chip-move')) return
    ev.preventDefault()
    const holder = chip.closest?.('.chip') ?? chip
    chip.setPointerCapture?.(ev.pointerId)
    const mark = document.createElement('span')
    mark.className = 'row-insert'
    const over = new AbortController(), signal = over.signal
    let lane = null, at = 0
    holder.classList.add('dragging')
    const move = m => {
      const to = document.elementFromPoint(m.clientX, m.clientY)?.closest?.('[data-row-lane]')
      mark.remove()
      if (!to) { lane = null; return }
      lane = to.dataset.rowLane
      const chips = [...to.querySelectorAll('[data-row-chip]')].filter(n => n !== chip)
      at = 0
      for (const c of chips) {
        const b = c.getBoundingClientRect()
        if (m.clientY < b.top || (m.clientY <= b.bottom && m.clientX < (b.left + b.right) / 2)) break
        at++
      }
      to.querySelector('.row-lane-chips')?.insertBefore(mark, chips[at] ?? null)
    }
    const end = (cancelled = false) => {
      over.abort()
      holder.classList.remove('dragging')
      mark.remove()
      if (!cancelled && lane) app.event('rowdrop', chip, lane + ':' + at)
    }
    const escape = ev => { if (ev.key === 'Escape') { ev.preventDefault(); ev.stopPropagation(); end(true) } }
    addEventListener('pointermove', move, { signal })
    addEventListener('pointerup', () => end(false), { signal })
    addEventListener('pointercancel', () => end(true), { signal })
    addEventListener('keydown', escape, { capture: true, signal })
    addEventListener('dragstart', ev => ev.preventDefault(), { signal })
    addEventListener('selectstart', ev => ev.preventDefault(), { signal })
  })

  // The first page stands there; only what comes later moves in.
  document.body.classList.add('still')
  setTimeout(() => document.body.classList.remove('still'), 700)
}
