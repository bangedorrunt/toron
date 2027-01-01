// Drawing on an expanded picture: pen, arrow, text, eraser, six colors, undo, save, Add to chat.
// The picture is drawn on the canvas before the marks, so what is saved and added holds the picture too.

export const COLORS = [
  ['var(--main)', 'Accent'], ['#ef4444', 'Red'], ['#f59e0b', 'Amber'],
  ['#22c55e', 'Green'], ['#ffffff', 'White'], ['#000000', 'Black'],
]
export const TOOLS = [
  ['draw', 'Draw freehand (D)'], ['arrow', 'Arrow (A)'],
  ['text', 'Text (T)'], ['erase', 'Erase (E)'],
]

const ink = color => {
  const at = COLORS[color]?.[0] ?? COLORS[0][0]
  if (at !== COLORS[0][0]) return at
  return globalThis.getComputedStyle?.(document.documentElement).getPropertyValue('--main').trim() || '#2563eb'
}

const distance = (x, y, ax, ay, bx, by) => {
  const dx = bx - ax, dy = by - ay, len = dx * dx + dy * dy
  const t = len ? Math.max(0, Math.min(1, ((x - ax) * dx + (y - ay) * dy) / len)) : 0
  return Math.hypot(x - ax - t * dx, y - ay - t * dy)
}

export function painter(veil, pic, app, onDone = () => {}, opts = {}) {
  const width = pic.naturalWidth || pic.width || 800, height = pic.naturalHeight || pic.height || 600
  let undo_button
  let scale = 1, stroke = 4, label_size = 20
  let tool = 'draw', color = 0, marks = [], past = [], live = null, live_id = null, input = null
  const canvas = Object.assign(document.createElement('canvas'), { className: 'paint', width, height })
  const ctx = canvas.getContext('2d')
  const bar = Object.assign(document.createElement('div'), { className: 'painting', role: 'toolbar', 'aria-label': 'Drawing tools' })
  let down = null
  const button = (name, label, go, role = '') => {
    const b = Object.assign(document.createElement('button'), { className: role === 'radio' ? 'dye' : 'tool', title: label, ariaLabel: label, textContent: label })
    b.dataset.paint = name
    if (role) b.setAttribute('role', role)
    // A touch tap's click is not always delivered; a press that slid onto another button is no tap.
    let done = false
    b.addEventListener('pointerdown', ev => { down = { b, id: ev.pointerId, x: ev.clientX, y: ev.clientY }; done = false })
    b.addEventListener('pointerup', ev => {
      const d = down
      down = null
      if (!d || d.b !== b || d.id !== ev.pointerId) return
      if (Math.abs((ev.clientX ?? d.x) - d.x) + Math.abs((ev.clientY ?? d.y) - d.y) > 12) return
      if (done) return
      done = true
      go()
    })
    b.addEventListener('click', ev => {
      down = null
      // The click a pointer tap brings has a count; a key press has none and always acts.
      if (done && (ev?.detail ?? 0) > 0) { done = false; return }
      done = false
      go()
    })
    bar.append(b)
    return b
  }

  const groups = Object.assign(document.createElement('div'), { role: 'radiogroup', 'aria-label': 'Stroke color' })
  bar.append(groups)
  for (const [name, label] of TOOLS) button(name, label, () => select(name))
  for (let i = 0; i < COLORS.length; i++) {
    const [swatch, name] = COLORS[i]
    const b = button(`color-${i}`, name, () => { color = i; if (tool === 'erase') tool = 'draw'; sync() }, 'radio')
    b.style.background = ink(i)
    b.dataset.color = String(i)
    groups.append(b)
  }
  undo_button = button('undo', 'Undo', undo)
  button('save', 'Save', () => { keep_words(); save() })
  const deliver = () => canvas.toBlob(blob => {
    if (!blob) return
    if (opts.waiting) opts.replace?.(blob)
    else app.add?.([new File([blob], opts.name || 'painted.png', { type: 'image/png' })])
  })
  button('add', 'Add to chat', () => { keep_words(); deliver(); shut() })
  const done = () => { const waiting = opts.waiting; keep_words(); shut(); opts.done?.(); if (waiting) deliver() }
  button('done', 'Done', done)

  function mark(m, c = ctx) {
    c.strokeStyle = c.fillStyle = ink(m.color)
    c.lineWidth = stroke, c.lineCap = 'round', c.lineJoin = 'round'
    if (m.kind === 'draw' && m.points?.length > 1) {
      c.beginPath(); c.moveTo(m.points[0][0], m.points[0][1])
      for (let i = 1; i < m.points.length; i++) c.lineTo(m.points[i][0], m.points[i][1])
      c.stroke()
    } else if (m.kind === 'arrow') {
      c.beginPath(); c.moveTo(m.x0, m.y0); c.lineTo(m.x1, m.y1); c.stroke()
      const a = Math.atan2(m.y1 - m.y0, m.x1 - m.x0), tip = 14 * scale
      c.beginPath(); c.moveTo(m.x1, m.y1)
      c.lineTo(m.x1 - tip * Math.cos(a - .5), m.y1 - tip * Math.sin(a - .5))
      c.lineTo(m.x1 - tip * Math.cos(a + .5), m.y1 - tip * Math.sin(a + .5))
      c.closePath(); c.fill()
    } else if (m.kind === 'text') {
      c.font = `600 ${label_size}px system-ui, sans-serif`
      c.lineWidth = 3 * scale
      c.strokeStyle = m.color === 0 || m.color === 5 ? 'rgba(255,255,255,0.85)' : 'rgba(0,0,0,0.6)'
      c.strokeText(m.text, m.x0, m.y0)
      c.fillStyle = ink(m.color)
      c.fillText(m.text, m.x0, m.y0)
    }
  }
  function redraw() {
    ctx.clearRect(0, 0, width, height)
    ctx.drawImage(pic, 0, 0, width, height)
    for (const m of marks) mark(m)
    if (live) mark(live)
    if (undo_button) undo_button.disabled = !past.length
  }
  // The upper mark touched by `x, y` goes first, by distance to its stroke rather than a loose box.
  function erase(x, y) {
    let hit = -1
    for (let i = marks.length - 1; i >= 0; i--) {
      const m = marks[i], d = m.kind === 'draw' && m.points?.length > 1 ? (() => {
        let least = 1e9
        for (let k = 1; k < m.points.length; k++) least = Math.min(least, distance(x, y, m.points[k - 1][0], m.points[k - 1][1], m.points[k][0], m.points[k][1]))
        return least
      })() : m.kind === 'text' ? distance(x, y, m.x0, m.y0 - label_size / 2, m.x0 + m.text.length * label_size * .55, m.y0 - label_size / 2) : distance(x, y, m.x0, m.y0, m.x1, m.y1)
      if (d <= stroke * 3) { hit = i; break }
    }
    if (hit < 0) return
    past.push([...marks])
    marks.splice(hit, 1)
    redraw()
  }
  function undo() { if (past.length) { marks = past.pop(); redraw() } }
  function save() {
    canvas.toBlob(blob => {
      if (!blob) return
      const a = Object.assign(document.createElement('a'), { href: URL.createObjectURL(blob), download: 'painted.png' })
      document.body.append(a); a.click(); a.remove()
    })
  }
  function select(name) { tool = name; sync() }
  function sync() {
    for (const b of bar.querySelectorAll('[data-paint]')) if (TOOLS.some(t => t[0] === b.dataset.paint)) b.setAttribute('aria-pressed', String(b.dataset.paint === tool))
    for (const b of bar.querySelectorAll('[data-color]')) b.setAttribute('aria-checked', String(Number(b.dataset.color) === color))
  }
  function point(ev) {
    const r = canvas.getBoundingClientRect()
    return [Math.round((ev.clientX - r.left) * width / (r.width || 1)), Math.round((ev.clientY - r.top) * height / (r.height || 1))]
  }
  // Words still being typed go onto the picture when you go on to anything else.
  function keep_words() {
    if (!input) return
    if (input.value.trim()) { past.push([...marks]); marks.push({ kind: 'text', color, x0: input.at[0], y0: input.at[1], text: input.value.trim() }); redraw() }
    input.remove(); input = null
  }
  function label(at) {
    input = Object.assign(document.createElement('input'), { className: 'paint-label', placeholder: 'Words on the picture' })
    const r = canvas.getBoundingClientRect(), v = veil.getBoundingClientRect?.() ?? { left: 0, top: 0 }
    input.style.left = `${r.left - v.left + (at[0] / width) * (r.width || width)}px`
    input.style.top = `${r.top - v.top + (at[1] / height) * (r.height || height)}px`
    input.at = at
    input.addEventListener('keydown', ev => {
      if (ev.key === 'Enter') {
        keep_words(); ev.preventDefault(); ev.stopPropagation()
      } else if (ev.key === 'Escape') { input.remove(); input = null; ev.preventDefault(); ev.stopPropagation() }
    })
    veil.append(input)
    input.focus()
  }
  canvas.addEventListener('pointerdown', ev => {
    ev.stopPropagation()
    if (live) return
    keep_words()
    const [x, y] = point(ev)
    if (tool === 'erase') return erase(x, y)
    if (tool === 'text') return label([x, y])
    canvas.setPointerCapture?.(ev.pointerId)
    live_id = ev.pointerId
    live = tool === 'draw' ? { kind: 'draw', color, points: [[x, y]] } : { kind: 'arrow', color, x0: x, y0: y, x1: x, y1: y }
    redraw()
  })
  canvas.addEventListener('pointermove', ev => {
    ev.stopPropagation()
    if (!live) return
    for (const one of ev.getCoalescedEvents?.() ?? [ev]) {
      const [x, y] = point(one)
      if (live.kind === 'draw') live.points.push([x, y])
      else { live.x1 = x; live.y1 = y }
    }
    redraw()
  })
  const finish = ev => {
    ev.stopPropagation()
    if (!live || (ev.pointerId !== undefined && live_id !== null && ev.pointerId !== live_id)) return
    const last = marks[marks.length - 1]
    if (!(live.kind === 'draw' && last?.kind === 'draw' && last.color === live.color && JSON.stringify(last.points) === JSON.stringify(live.points))) {
      past.push([...marks]); marks.push(live); redraw()
    }
    live = null; live_id = null
  }
  canvas.addEventListener('pointerup', finish)
  canvas.addEventListener('pointercancel', finish)
  function key(ev) {
    if (ev.key === 'Escape') { shut(); return true }
    if (ev.ctrlKey || ev.metaKey) {
      if (ev.key.toLowerCase() === 'z') { ev.preventDefault(); undo(); return true }
      return false
    }
    if (ev.altKey || input) return false
    const short = { d: 'draw', a: 'arrow', t: 'text', e: 'erase' }[ev.key.toLowerCase()]
    if (short) { select(short); ev.preventDefault(); return true }
    return false
  }
  function shut() {
    input?.remove(); input = null
    bar.remove(); canvas.remove()
    veil.classList.remove('drawing')
    onDone()
  }
  veil.append(canvas, bar)
  veil.classList.add('drawing')
  const shown = canvas.getBoundingClientRect?.() ?? { width, height }
  scale = width / (shown.width || width)
  stroke = 4 * scale
  label_size = 20 * scale
  sync()
  redraw()
  return { shut, done, key, undo, active: () => true, marks: () => marks, tool: () => tool, color: () => color }
}
