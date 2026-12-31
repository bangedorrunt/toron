// Drawing on an expanded picture: pen, arrow, text, eraser, six colors, undo, save, Add to chat.
// What may be drawn and taken back is ruled by app/paint.blood; this is the canvas in the browser.

export const COLORS = ['var(--main)', '#ef4444', '#f59e0b', '#22c55e', '#ffffff', '#000000']
export const TOOLS = ['draw', 'arrow', 'text', 'erase']

const ink = color => {
  const at = COLORS[color] ?? COLORS[0]
  if (at !== COLORS[0]) return at
  return globalThis.getComputedStyle?.(document.documentElement).getPropertyValue('--main').trim() || '#2563eb'
}

export function painter(veil, pic, app) {
  let tool = 'draw', color = 0, marks = [], past = [], live = null
  const width = pic.naturalWidth || pic.width || 800, height = pic.naturalHeight || pic.height || 600
  const canvas = Object.assign(document.createElement('canvas'), { className: 'paint', width, height })
  const ctx = canvas.getContext('2d')
  const bar = Object.assign(document.createElement('div'), { className: 'painting', role: 'toolbar', 'aria-label': 'Drawing tools' })
  const button = (name, label, go) => {
    const b = Object.assign(document.createElement('button'), { className: 'tool', title: label, ariaLabel: label, textContent: label })
    b.dataset.paint = name
    b.addEventListener('click', go)
    bar.append(b)
    return b
  }
  for (const one of TOOLS) button(one, one, () => select(one))
  for (let i = 0; i < COLORS.length; i++) {
    const b = Object.assign(document.createElement('button'), { className: 'dye', title: `Color ${i + 1}`, ariaLabel: `Color ${i + 1}` })
    b.dataset.color = String(i)
    b.style.background = ink(i)
    b.addEventListener('click', () => { color = i; if (tool === 'erase') tool = 'draw'; sync() })
    bar.append(b)
  }
  button('undo', 'Undo', undo)
  button('save', 'Save', save)
  const add = button('add', 'Add to chat', () => {
    canvas.toBlob(blob => { if (blob) app.add?.([new File([blob], 'painted.png', { type: 'image/png' })]) })
    shut()
  })
  button('done', 'Done', shut)

  function mark(m, c = ctx) {
    c.strokeStyle = c.fillStyle = ink(m.color)
    c.lineWidth = 4, c.lineCap = 'round', c.lineJoin = 'round'
    if (m.kind === 'draw') {
      c.beginPath(); c.moveTo(m.x0, m.y0); c.lineTo(m.x1, m.y1); c.stroke()
    } else if (m.kind === 'arrow') {
      c.beginPath(); c.moveTo(m.x0, m.y0); c.lineTo(m.x1, m.y1); c.stroke()
      const a = Math.atan2(m.y1 - m.y0, m.x1 - m.x0)
      c.beginPath(); c.moveTo(m.x1, m.y1)
      c.lineTo(m.x1 - 14 * Math.cos(a - .5), m.y1 - 14 * Math.sin(a - .5))
      c.lineTo(m.x1 - 14 * Math.cos(a + .5), m.y1 - 14 * Math.sin(a + .5))
      c.closePath(); c.fill()
    } else if (m.kind === 'text') {
      c.font = '600 20px system-ui, sans-serif'
      c.fillText(m.text, m.x0, m.y0)
    }
  }
  function redraw() {
    ctx.clearRect(0, 0, width, height)
    for (const m of marks) mark(m)
    if (live) mark(live)
  }
  function erase(x, y) {
    let hit = -1
    for (let i = 0; i < marks.length; i++) {
      const m = marks[i]
      if (x >= Math.min(m.x0, m.x1) - 16 && x <= Math.max(m.x0, m.x1) + 16 && y >= Math.min(m.y0, m.y1) - 16 && y <= Math.max(m.y0, m.y1) + 16) { hit = i; break }
    }
    if (hit < 0) return
    past.push([...marks])
    marks.splice(hit, 1)
    redraw()
  }
  function undo() {
    if (!past.length) return
    marks = past.pop()
    redraw()
  }
  function save() {
    canvas.toBlob(blob => {
      if (!blob) return
      const a = Object.assign(document.createElement('a'), { href: URL.createObjectURL(blob), download: 'painted.png' })
      document.body.append(a); a.click(); a.remove()
    })
  }
  function select(name) { tool = name; sync() }
  function sync() {
    for (const b of bar.querySelectorAll('[data-paint]')) b.setAttribute('aria-pressed', String(b.dataset.paint === tool))
    for (const b of bar.querySelectorAll('[data-color]')) b.setAttribute('aria-checked', String(Number(b.dataset.color) === color))
  }
  function point(ev) {
    const r = canvas.getBoundingClientRect()
    return [Math.round((ev.clientX - r.left) * width / (r.width || 1)), Math.round((ev.clientY - r.top) * height / (r.height || 1))]
  }
  canvas.addEventListener('pointerdown', ev => {
    const [x, y] = point(ev)
    if (tool === 'erase') return erase(x, y)
    if (tool === 'text') {
      const text = globalThis.prompt?.('Words on the picture') ?? ''
      if (text.trim()) { past.push([...marks]); marks.push({ kind: 'text', color, x0: x, y0: y, x1: x, y1: y, text: text.trim() }); redraw() }
      return
    }
    canvas.setPointerCapture?.(ev.pointerId)
    live = { kind: tool, color, x0: x, y0: y, x1: x, y1: y, text: '' }
    redraw()
  })
  canvas.addEventListener('pointermove', ev => { if (!live) return; [live.x1, live.y1] = point(ev); redraw() })
  canvas.addEventListener('pointerup', () => { if (!live) return; past.push([...marks]); marks.push(live); live = null; redraw() })
  function key(ev) {
    if ((ev.ctrlKey || ev.metaKey) && ev.key.toLowerCase() === 'z') { ev.preventDefault(); undo(); return true }
    if (ev.ctrlKey || ev.metaKey || ev.altKey) return false
    const short = { d: 'draw', a: 'arrow', t: 'text', e: 'erase' }[ev.key.toLowerCase()]
    if (short) { select(short); ev.preventDefault(); return true }
    return false
  }
  function shut() { bar.remove(); canvas.remove(); veil.classList.remove('drawing') }
  veil.append(canvas, bar)
  veil.classList.add('drawing')
  sync()
  return { shut, key, undo, marks: () => marks, tool: () => tool, color: () => color }
}
