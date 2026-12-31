// What can be done with what somebody said. Its parts say it themselves in `data-do`, `data-file` and `data-thread`;
// what they are made of, and how it is written as Markdown, the app knows.

import { ICONS } from './icons.js'
import { move } from './touch.js'
import { painter } from './paint.js'

const drawn = name => `<svg viewBox="0 0 24 24">${ICONS[name] ?? ''}</svg>`

// The small pages in answers are as tall as they say, and as dark as this one.
const tall = new Map(), dark = () => { const l = document.querySelector('.app')?.dataset.look; return l === 'dark' || l !== 'light' && matchMedia('(prefers-color-scheme: dark)').matches }
function shows(f) {
  const at = `${f.dataset.page}?look=${dark() ? 'dark' : 'light'}`
  f.style.height = (tall.get(f.dataset.page) ?? 220) + 'px'
  if (typeof framed === 'function') f.srcdoc = framed(at); else f.src = at
}
/// Fills what was laid out as words: pictures on buttons, and what you turned before stays turned. An answer that is still
/// being written grows at its end: what stands above that stays, with what you marked in it. Says what came in new.
export function laid(el, html) {
  const box = document.createElement('div')
  box.innerHTML = html
  const now = [...box.childNodes].map(n => n.outerHTML ?? n.data), was = el.childNodes.length === el.laid?.length ? el.laid : []
  const turned = [...el.querySelectorAll('.code')].map(c => ['other-way', 'raw-too'].filter(k => c.classList.contains(k)))
  let same = 0
  while (same < was.length && was[same] === now[same]) same++
  el.laid = now
  const fresh = [...box.childNodes].slice(same)
  while (el.childNodes.length > same) el.lastChild.remove()
  el.append(...fresh)
  const all = what => fresh.flatMap(n => n.querySelectorAll ? [...n.matches(what) ? [n] : [], ...n.querySelectorAll(what)] : [])
  for (const i of all('i[icon]')) i.innerHTML = drawn(i.getAttribute('icon'))
  all('iframe[data-page]').forEach(shows)
  // The example has its files with it.
  if (typeof framed === 'function') for (const x of all('[src^="p/"]')) x.src = 'data:image/svg+xml,' + encodeURIComponent(framed(x.getAttribute('src')))
  el.querySelectorAll('.code').forEach((c, i) => turned[i]?.length && c.classList.add(...turned[i]))
  return same ? fresh : []
}

/// What of it is marked, as it was written, and as what other programs take with its looks; nothing when none of it is.
export function chosen(app, s = getSelection()) {
  if (!s?.rangeCount || s.isCollapsed) return null
  const all = s.getRangeAt(0), top = all.commonAncestorContainer, near = top.nodeType === 1 ? top : top.parentElement
  if (near.closest('pre, input, textarea')) return null
  const said = near.closest('.md') ? [near.closest('.md')] : [...near.querySelectorAll('.md')].filter(n => all.intersectsNode(n))
  if (!said.length) return null
  const parts = said.map(n => {
    const r = document.createRange()
    r.selectNodeContents(n)
    if (all.compareBoundaryPoints(Range.START_TO_START, r) > 0) r.setStart(all.startContainer, all.startOffset)
    if (all.compareBoundaryPoints(Range.END_TO_END, r) < 0) r.setEnd(all.endContainer, all.endOffset)
    const box = document.createElement('div')
    box.append(r.cloneContents())
    // A part of a list, a table or a piece of code is still one.
    for (let up = r.commonAncestorContainer; up && up !== n; up = up.parentNode) if (/^(UL|OL|LI|TABLE|TBODY|THEAD|TR|BLOCKQUOTE|H[1-6]|PRE|STRONG|EM|CODE|A)$/.test(up.nodeName)) { const c = up.cloneNode(false); c.append(...box.childNodes); box.append(c) }
    for (const x of box.querySelectorAll('.cap, .tool, .raw, video, audio')) x.remove()
    return box
  })
  const text = parts.map(p => app.written(p.innerHTML)).filter(Boolean).join('\n\n')
  for (const p of parts) for (const x of p.querySelectorAll('*')) { if (x.matches('button, span')) x.replaceWith(...x.childNodes); else for (const a of [...x.attributes]) if (!/^(href|src|alt|start|checked|type|align|colspan)$/.test(a.name)) x.removeAttribute(a.name) }
  return { text, html: parts.map(p => p.innerHTML).join('') }
}

const puts = ({ text, html }) => html ? navigator.clipboard.write([new ClipboardItem({ 'text/plain': new Blob([text], { type: 'text/plain' }), 'text/html': new Blob([html], { type: 'text/html' }) })]) : navigator.clipboard.writeText(text)

// A table as it stands here, drawn word by word where the browser has put them.
function pictured(table) {
  const all = table.getBoundingClientRect(), near = 16, big = 2, sheet = document.createElement('canvas'), to = sheet.getContext('2d')
  sheet.width = (all.width + 2 * near) * big; sheet.height = (all.height + 2 * near) * big
  to.scale(big, big); to.fillStyle = getComputedStyle(document.documentElement).getPropertyValue('--bg') || '#fff'; to.fillRect(0, 0, sheet.width, sheet.height)
  to.translate(near - all.left, near - all.top); to.textBaseline = 'middle'
  for (const row of table.rows) { const b = row.getBoundingClientRect(); to.fillStyle = getComputedStyle(row).color; to.globalAlpha = .15; to.fillRect(b.left, b.bottom - .5, b.width, 1); to.globalAlpha = 1 }
  const walk = document.createTreeWalker(table, NodeFilter.SHOW_TEXT), r = document.createRange()
  for (let n; (n = walk.nextNode());) {
    const like = getComputedStyle(n.parentElement)
    to.font = like.font; to.fillStyle = like.color
    for (const word of n.data.matchAll(/\S+/g)) { r.setStart(n, word.index); r.setEnd(n, word.index + word[0].length); const b = r.getBoundingClientRect(); to.fillText(word[0], b.left, b.top + b.height / 2) }
  }
  return new Promise(go => sheet.toBlob(go, 'image/png'))
}

/// The file chip's own menu, by right click, ContextMenu or Shift+F10.
export function says(root, app) {
  const done = b => { b.classList.add('done'); setTimeout(() => b.classList.remove('done'), 1200) }
  const does = {
    copy(b) { puts({ text: b.closest('.code').querySelector('pre').textContent }).then(() => done(b), () => {}) },
    wrap(b) { b.setAttribute('aria-pressed', b.closest('.code').classList.toggle('other-way')) },
    source(b) { b.setAttribute('aria-pressed', b.closest('.code').classList.toggle('raw-too')) },
    preview(b) {
      const on = b.closest('.code').classList.toggle('previewing'), label = on ? 'Show markdown source' : 'Show rendered markdown'
      b.setAttribute('aria-pressed', String(on)); b.setAttribute('aria-label', label); b.title = label
    },
    run(b) { app.event('run', null, b.closest('.code').querySelector('pre').textContent.trim()) },
    table(b) { forms(b) },
    large(b) { large(b) },
    whole(b) { whole(b) },
  }
  // Before the app: what stands inside of an answer it knows nothing of.
  root.addEventListener('click', ev => {
    const b = ev.target.closest?.('[data-do], [data-file], [data-thread]')
    if (!b?.closest('.md') && !(b?.dataset.do === 'large' && b.closest('.clip'))) return
    ev.preventDefault(); ev.stopImmediatePropagation()
    if (b.dataset.do) does[b.dataset.do]?.(b)
    else if (b.dataset.file) app.event('ref', null, b.dataset.file)
    else app.event('open', null, '#thread=' + b.dataset.thread)
  }, true)
  const file_menu = b => { move.pressed(b); menu_was = b; app.event('menu', b, b.dataset.file) }
  root.addEventListener('contextmenu', ev => {
    const b = ev.target.closest?.('.md .ref[data-file]')
    if (!b) return
    ev.preventDefault(); ev.stopImmediatePropagation()
    file_menu(b)
  }, true)
  root.addEventListener('keydown', ev => {
    if (ev.key === 'ContextMenu' || ev.shiftKey && ev.key === 'F10') {
      const b = ev.target.closest?.('.md .ref[data-file]')
      if (b) { ev.preventDefault(); ev.stopImmediatePropagation(); file_menu(b); return }
    }
    if (ev.key === 'Enter' && ev.target.matches?.('[role=link][data-file], [role=link][data-thread]')) { ev.target.click(); ev.preventDefault(); ev.stopPropagation() }
  }, true)

  document.addEventListener('copy', ev => {
    const s = chosen(app)
    if (!s?.text || ev.target.matches?.('input, textarea')) return
    ev.clipboardData.setData('text/plain', s.text)
    ev.clipboardData.setData('text/html', s.html)
    ev.preventDefault()
  })

  // A thread that is named shows what it is called and how it stands, as long as it is there.
  const was = app.drawn
  let look = dark(), hand_did = root.dataset.hand ?? '', menu_was = null, had_menu = false
  app.drawn = () => {
    was?.()
    const menu = root.querySelector('.float')
    if (menu && !had_menu && !menu_was) menu_was = document.activeElement
    else if (!menu && had_menu) {
      if (menu_was?.isConnected && !root.contains(document.activeElement)) menu_was.focus({ preventScroll: true })
      menu_was = null
    }
    had_menu = !!menu
    const hand = root.dataset.hand ?? ''
    if (hand !== hand_did) {
      hand_did = hand
      const [, what, ...rest] = hand.split(' '), at = rest.join(' ')
      if (what === 'copyfile') fetch(at).then(r => r.blob()).then(blob => navigator.clipboard?.write?.([new ClipboardItem({ [blob.type || 'application/octet-stream']: blob })])).catch(() => app.event('word', null, 'That file cannot be copied here.'))
      else if (what === 'keep') { const a = Object.assign(document.createElement('a'), { href: at, download: at.split('/').pop().split('?')[0] }); document.body.append(a); a.click(); a.remove() }
    }
    if (look !== dark()) { look = dark(); for (const f of document.querySelectorAll('iframe[data-page]')) f.contentWindow?.postMessage({ look: look ? 'dark' : 'light' }, '*') }
    for (const a of root.querySelectorAll('.md a[data-thread]')) {
      const [name, stands] = app.known('#thread=' + a.dataset.thread)
      if (!name || a.said === name + stands) continue
      a.said = name + stands
      a.innerHTML = drawn('messages-square')
      a.append(Object.assign(document.createElement('span'), { textContent: name }))
      if (stands) a.append(Object.assign(document.createElement('span'), { className: 'mute', textContent: stands }))
    }
  }

  addEventListener('message', ev => {
    const data = ev.data
    if (!data || typeof data !== 'object') return
    const f = [...document.querySelectorAll('iframe[data-page]')].find(f => f.contentWindow === ev.source)
    if (!f) return
    const n = data.tall
    if (typeof n === 'number' && n > 0 && !f.closest('.big')) { const h = Math.max(60, Math.min(n, 760)); tall.set(f.dataset.page, h); f.style.height = h + 'px' }
    if (typeof data.marked === 'string' && data.marked.length <= 8000) app.marked?.(f, data)
  })
  function whole(b) {
    const f = b.closest('.code').querySelector('iframe'), now = f.cloneNode(), veil = document.createElement('div')
    veil.className = 'big whole'; veil.setAttribute('role', 'dialog'); veil.setAttribute('aria-modal', 'true'); veil.setAttribute('aria-label', f.title)
    const x = Object.assign(document.createElement('button'), { className: 'tool g shut', title: 'Close', ariaLabel: 'Close', innerHTML: drawn('x'), onclick: () => { veil.remove(); b.focus({ focusVisible: false }) } })
    veil.onclick = ev => { if (ev.target === veil) x.onclick() }
    veil.onkeydown = ev => { if (ev.key === 'Escape') { x.onclick(); ev.stopPropagation() } }
    veil.append(x, now); shows(now); now.style.height = ''
    document.body.append(veil); x.focus({ focusVisible: false })
  }

  // ---- a table in the form you want it
  let list = null
  const shut = () => { list?.remove(); list = null }
  function forms(b) {
    if (list) return shut()
    const it = b.closest('.tbl').querySelector('table'), html = it.outerHTML, at = b.getBoundingClientRect()
    list = document.createElement('div')
    list.className = 'menu g thick'; list.setAttribute('role', 'menu'); list.setAttribute('aria-label', 'Copy this table')
    for (const [how, name] of [['markdown', 'As Markdown'], ['csv', 'As CSV'], ['html', 'For a document or a sheet'], ['chat', 'For a chat'], ['picture', 'As a picture']]) {
      const one = Object.assign(document.createElement('button'), { className: 'pick', textContent: name })
      one.setAttribute('role', 'menuitem')
      one.onclick = () => {
        shut()
        if (how === 'picture') return void navigator.clipboard.write([new ClipboardItem({ 'image/png': pictured(it) })]).then(() => done(b), () => {})
        const text = app.table(html, how)
        puts(how === 'html' ? { text: app.table(html, 'csv'), html: text } : { text }).then(() => done(b), () => {})
      }
      list.append(one)
    }
    root.append(list)
    const h = list.offsetHeight, w = list.offsetWidth
    // It is put here, and not where the app puts its own menus.
    list.put = true; list.wide = w
    list.style.left = Math.max(10, Math.min(innerWidth - w - 10, at.right - w)) + 'px'
    list.style.top = (at.bottom + h + 10 < innerHeight ? at.bottom + 4 : Math.max(10, at.top - h - 4)) + 'px'
    list.firstChild.focus({ focusVisible: false })
    list.onkeydown = ev => {
      const n = [...list.children], i = n.indexOf(document.activeElement)
      if (ev.key === 'Escape') { shut(); b.focus() } else if (ev.key === 'ArrowDown') n[(i + 1) % n.length].focus(); else if (ev.key === 'ArrowUp') n[(i + n.length - 1) % n.length].focus(); else return
      ev.preventDefault(); ev.stopPropagation()
    }
  }
  addEventListener('pointerdown', ev => { if (list && !list.contains(ev.target) && !ev.target.closest?.('[data-do=table]')) shut() }, true)

  // ---- a picture as large as it goes
  function large(from) {
    const all = [...(from.closest('.scroll, .comp, .clips') ?? root).querySelectorAll('.pic img, .plays:is(video), svg.dia, .clip-pic img')], veil = document.createElement('div')
    let at = Math.max(0, all.indexOf(from.querySelector('img') ?? from.closest('.drawn')?.querySelector('.dia') ?? from)), zoom = 1, x = 0, y = 0, pic
    veil.className = 'big'; veil.setAttribute('role', 'dialog'); veil.setAttribute('aria-modal', 'true')
    const tool = (icon, name, go) => { const b = Object.assign(document.createElement('button'), { className: 'tool g', title: name, ariaLabel: name, innerHTML: drawn(icon), onclick: go }); return b }
    const place = () => { pic.style.transform = zoom === 1 ? '' : `translate(${x}px, ${y}px) scale(${zoom})`; veil.classList.toggle('near', zoom > 1) }
    const near = (to, cx = innerWidth / 2, cy = innerHeight / 2) => {
      to = Math.max(1, Math.min(8, to))
      const mx = cx - innerWidth / 2, my = cy - innerHeight / 2
      x = to === 1 ? 0 : mx - (mx - x) * to / zoom; y = to === 1 ? 0 : my - (my - y) * to / zoom; zoom = to
      place()
    }
    const show = by => {
      at = (at + by + all.length) % all.length; zoom = 1; x = y = 0
      const now = all[at].cloneNode(true)
      for (const k of now.matches('img') ? ['width', 'height'] : []) now.removeAttribute(k)
      if (pic) pic.replaceWith(now); else veil.append(now)
      pic = now; pic.draggable = false
      pic.onerror = () => { name.textContent = 'This picture does not open.' }
      name.textContent = [all[at].alt || all[at].title || all[at].getAttribute('aria-label'), all.length > 1 && `${at + 1} of ${all.length}`].filter(Boolean).join(', ')
      veil.setAttribute('aria-label', name.textContent || 'Picture')
      stop_paint(); draw_.hidden = pic.tagName !== 'IMG'; place()
    }
    let paint = null
    const arrows = () => [...veil.querySelectorAll('.before, .after')]
    const stop_paint = () => { paint?.shut(); paint = null; draw_.hidden = false; for (const b of arrows()) b.hidden = false }
    const start_paint = () => {
      if (pic.tagName !== 'IMG' || paint) return
      near(1)
      draw_.hidden = true
      draw_.blur?.()
      veil.tabIndex = -1
      veil.focus({ preventScroll: true })
      for (const b of arrows()) b.hidden = true
      // Take the clip of the picture that is shown now, not the one first pressed.
      const showing = all[at]
      const clip = showing.closest?.('.clip-pic') ?? from
      const waiting = !!clip.dataset.clip
      const label = clip.getAttribute?.('aria-label') ?? ''
      const oldName = waiting ? label.replace(/^Large:\s*/, '') : showing.alt || showing.getAttribute?.('aria-label') || 'picture.png'
      paint = painter(veil, pic, app, () => { paint = null; draw_.hidden = false; for (const b of arrows()) b.hidden = false }, { waiting, name: oldName, done: () => { if (waiting) close() }, replace: blob => app.replace?.(clip, blob, oldName) })
    }
    const close = () => { stop_paint(); document.removeEventListener('keydown', enter_to_done, true); veil.classList.add('out'); setTimeout(() => veil.remove(), 260); from.isConnected && from.focus({ preventScroll: true, focusVisible: false }) }
    const name = Object.assign(document.createElement('div'), { className: 'name' })
    const x_ = tool('x', 'Close', close)
    x_.classList.add('shut')
    const draw_ = tool('pencil', 'Draw', start_paint)
    veil.append(name, x_, draw_)
    if (all.length > 1) veil.append(Object.assign(tool('chevron-left', 'The one before', () => show(-1)), { className: 'tool g before' }), Object.assign(tool('chevron-right', 'The next one', () => show(1)), { className: 'tool g after' }))
    show(0)
    document.body.append(veil)
    x_.focus({ focusVisible: false })
    // Enter while painting ends the waiting picture, whatever holds the focus.
    const enter_to_done = ev => {
      if (ev.key !== 'Enter' || ev.target?.closest?.('input')) return
      const top = [...document.querySelectorAll('.big')].pop()
      if (!top || !top.contains(ev.target)) return
      const go = top.querySelector('.painting [data-paint=done]')
      if (go) { go.click(); ev.preventDefault(); ev.stopPropagation() }
    }
    document.addEventListener('keydown', enter_to_done, true)
    veil.onkeydown = ev => {
      ev.stopPropagation()
      if (ev.key === 'Tab') { const n = [...veil.querySelectorAll('button, video')].filter(b => !b.hidden), i = n.indexOf(document.activeElement); n[(i + (ev.shiftKey ? n.length - 1 : 1)) % n.length].focus(); ev.preventDefault(); return }
      if (paint) {
        if (ev.key === 'Enter' && ev.target?.tagName !== 'BUTTON' && !ev.target?.closest?.('input')) { paint.done(); ev.preventDefault(); return }
        if (paint.key(ev)) ev.preventDefault()
        return
      }
      if (!ev.ctrlKey && !ev.metaKey && !ev.altKey && ev.key.toLowerCase() === 'd') { start_paint(); ev.preventDefault(); return }
      if (ev.key === 'Escape') close()
      else if (zoom > 1 && ev.key.startsWith('Arrow')) { x += { ArrowLeft: 80, ArrowRight: -80 }[ev.key] ?? 0; y += { ArrowUp: 80, ArrowDown: -80 }[ev.key] ?? 0; place() }
      else if (ev.key === 'ArrowLeft') show(-1)
      else if (ev.key === 'ArrowRight') show(1)
      else if (ev.key === '+' || ev.key === '=') near(zoom * 1.5)
      else if (ev.key === '-') near(zoom / 1.5)
      else return
      ev.preventDefault()
    }
    veil.addEventListener('wheel', ev => { if (paint || pic.tagName === 'VIDEO') return; ev.preventDefault(); near(zoom * Math.exp(-ev.deltaY / 300), ev.clientX, ev.clientY) }, { passive: false })
    veil.ondblclick = ev => { if (!paint && pic.contains(ev.target) && pic.tagName !== 'VIDEO') near(zoom > 1 ? 1 : 2.5, ev.clientX, ev.clientY) }
    // Two fingers make it larger, one moves it, or goes to the next one while it is not.
    const down = new Map()
    let gap = 0, moved = 0, sum = 0
    veil.onpointerdown = ev => { if (paint || ev.target.closest('button, video, input, canvas')) return; down.set(ev.pointerId, ev); veil.setPointerCapture(ev.pointerId); if (down.size === 1) { moved = 0; sum = 0 } }
    veil.onpointermove = ev => {
      const was = down.get(ev.pointerId)
      if (!was) return
      down.set(ev.pointerId, ev)
      const [a, b] = [...down.values()]
      if (b) { const d = Math.hypot(a.clientX - b.clientX, a.clientY - b.clientY); if (gap) near(zoom * d / gap, (a.clientX + b.clientX) / 2, (a.clientY + b.clientY) / 2); gap = d; moved = 99; return }
      const dx = ev.clientX - was.clientX, dy = ev.clientY - was.clientY
      moved += Math.abs(dx) + Math.abs(dy); sum += dx
      if (zoom > 1) { x += dx; y += dy; place() }
    }
    veil.onpointerup = veil.onpointercancel = ev => {
      if (!down.delete(ev.pointerId)) return
      gap = 0
      if (down.size) return
      if (zoom === 1 && moved < 99 && Math.abs(sum) > 60 && all.length > 1) return show(sum < 0 ? 1 : -1)
      if (moved < 6 && document.elementFromPoint(ev.clientX, ev.clientY) === veil) close()
    }
  }
}
