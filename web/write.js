// How you write in a message box: files come along, a list goes on by itself, what is chosen gets marks round it,
// and the arrows leave a line only where it ends. What a key does to the words is worked out in the app.

const bytes_of = s => new TextEncoder().encode(s), words_of = b => new TextDecoder().decode(b)
// Text longer than this comes along as a file.
const LONG = 32 * 1024

/// The message box that `el` is in, or that the page of a thread has where files are dropped on it.
export const near = el => (el.closest?.('.comp') ?? el.closest?.('.page')?.querySelector('.compose .comp, .hero .comp'))?.querySelector('textarea')

// Writes words where the cursor is, so that the browser can take them back.
function put(field, from, to, words) {
  field.focus(); field.setSelectionRange(from, to)
  if (document.execCommand?.(words ? 'insertText' : 'delete', false, words)) return
  field.setRangeText(words, from, to, 'end'); field.dispatchEvent(new Event('input', { bubbles: true }))
}
export const put_in = (field, words) => put(field, field.selectionStart, field.selectionEnd, words)

// Whether the cursor is on the first line that you see, or the last: long lines are broken.
export function edge(field, up) {
  if (field.selectionStart !== field.selectionEnd) return false
  const like = getComputedStyle(field), mirror = document.createElement('div'), at = document.createElement('span')
  for (const k of ['font', 'letterSpacing', 'lineHeight', 'padding', 'border', 'textIndent', 'tabSize', 'direction']) mirror.style[k] = like[k]
  Object.assign(mirror.style, { position: 'absolute', visibility: 'hidden', boxSizing: 'border-box', width: field.clientWidth + 'px', whiteSpace: 'pre-wrap', overflowWrap: 'break-word' })
  at.textContent = '\u200b'
  mirror.append(field.value.slice(0, field.selectionStart), at, field.value.slice(field.selectionStart) || '\u200b')
  document.body.append(mirror)
  const high = at.offsetHeight, top = at.offsetTop - parseFloat(like.paddingTop), all = mirror.clientHeight - parseFloat(like.paddingTop) - parseFloat(like.paddingBottom)
  mirror.remove()
  return up ? top < high / 2 : top + high * 1.5 > all
}

/// Does to the words in `field` what the app says a key does there, and answers whether it did anything.
export function edits(field, app, how) {
  const text = field.value, bytes = s => bytes_of(s).length, a = field.selectionStart, b = field.selectionEnd
  const said = app.writes(text, bytes(text.slice(0, a)), bytes(text.slice(0, b)), how)
  if (!said) return false
  const all = bytes_of(text), place = n => words_of(all.subarray(0, n)).length, from = place(said.start)
  put(field, from, place(said.end), said.words)
  const at = words_of(bytes_of(field.value).subarray(0, said.at)).length
  field.setSelectionRange(at, at + (/^(on|in|out)$/.test(how) ? 0 : text.slice(a, b).trim().length ? marked(said.words, how).length : 0))
  return true
}
const marked = (words, mark) => words.startsWith(mark) && words.endsWith(mark) && words.length > 2 * mark.length ? words.slice(mark.length, -mark.length) : words

export function writes(root, app, tell) {
  const under = new Map()
  let nth = 0
  // A file goes to the machine at once and shows how far it is; what was sent meanwhile waits for it.
  // PNG and JPEG over 2000 px on their longest edge are made smaller on this device before they go up.
  // Anthropic refuses pictures over 2000 px once many are in one request.
  const scalable = file => ['image/png', 'image/jpeg', 'image/jpg'].includes((file.type || '').toLowerCase())
  const heic = file => ['image/heic', 'image/heif', 'image/heic-sequence', 'image/heif-sequence'].includes((file.type || '').toLowerCase()) || /\.(heic|heif)$/i.test(file.name || '')
  // Returns `.None` when an HEIC photo cannot be read here: agents cannot read that kind either.
  async function shrink(file) {
    const is_heic = heic(file)
    if (!is_heic && (!scalable(file) || root.dataset.resizePictures === 'no')) return { file }
    let pic
    try { pic = await createImageBitmap(file) } catch { return {} }
    const limit = is_heic || root.dataset.resizePictures !== 'no' ? 2000 : Math.max(pic.width, pic.height)
    const scale = Math.min(1, limit / Math.max(pic.width, pic.height))
    if (scale === 1 && !is_heic) { pic.close?.(); return { file } }
    const width = Math.max(1, Math.round(pic.width * scale))
    const height = Math.max(1, Math.round(pic.height * scale))
    const canvas = Object.assign(document.createElement('canvas'), { width, height })
    canvas.getContext('2d').drawImage(pic, 0, 0, width, height)
    pic.close?.()
    const type = is_heic || file.type.toLowerCase() === 'image/jpg' ? 'image/jpeg' : file.type.toLowerCase()
    const name = is_heic ? (file.name || 'photo').replace(/\.(heic|heif)$/i, '.jpg') : file.name
    const blob = await new Promise(r => canvas.toBlob(r, type, type === 'image/jpeg' ? 0.92 : undefined))
    return blob ? { file: new File([blob], name, { type, lastModified: file.lastModified }) } : {}
  }
  app.add = files => attach(root.querySelector('.comp textarea'), files)
  // A drawn picture takes the place of the one that waits in the box, keeping its own name as PNG.
  app.replace = (from, blob, name) => {
    const field = from?.closest?.('.comp')?.querySelector('textarea')
    const png = /\.[a-z0-9]+$/i.test(name) ? name.replace(/\.[a-z0-9]+$/i, '.png') : 'picture.png'
    if (!field) return app.add?.([new File([blob], png, { type: 'image/png' })])
    const clips = [...field.closest('.comp').querySelectorAll('.clip')]
    const at = clips.indexOf(from.closest('.clip'))
    attach(field, [new File([blob], png, { type: 'image/png' })], at < 0 ? undefined : at)
  }
  async function attach(field, files, at) {
    const to = field.closest('.comp').querySelector('[data-attach]').dataset.attach
    for (const given of files) {
      const id = Date.now().toString(36) + nth++, called = (given.name || 'file').replace(/\s+/g, ' ')
      // The chip stands at once and what you send waits while the picture is made smaller.
      if (!app.event('file', field, at !== undefined ? `${id} 0 /${at} ${called}` : `${id} 0 ${called}`)) continue
      under.set(id, { abort() {} })
      const got = await shrink(given)
      if (!got.file) {
        under.delete(id)
        app.event('file', null, `${id} gone`)
        tell(`${called} could not be read as an image. Save the photo as JPEG first.`)
        continue
      }
      const file = got.file
      const go = new XMLHttpRequest(), over = (how, why) => { under.delete(id); app.event('file', null, `${id} ${how}`); if (why) tell(why) }
      let part = 0
      under.set(id, go)
      go.upload.onprogress = ev => { const now = ev.lengthComputable && ev.total ? Math.min(99, Math.floor(100 * ev.loaded / ev.total)) : 0; if (now !== part) app.event('file', null, `${id} ${part = now} ${called}`) }
      // One upload at a time: what waits in the box stands in the order it was pasted.
      await new Promise(end => {
        go.onload = () => { go.status === 200 ? over('there ' + go.responseText) : over('gone', go.status === 413 ? `${called} is too big: 20 MB is the most.` : go.responseText || `${called} was not taken.`); end() }
        go.onerror = () => { over('gone', `toron does not answer. ${called} is not attached.`); end() }
        go.onabort = () => { over('out'); end() }
        go.open('POST', `${to}/files/${(file.name || 'file').replace(/[^\w.-]/g, '_')}`)
        go.send(file)
      })
    }
    field.focus()
  }

  root.addEventListener('paste', ev => {
    const field = ev.target.closest?.('.comp') && near(ev.target), data = ev.clipboardData
    if (!field || !data) return
    const text = data.getData('text/plain'), files = [...data.files]
    // A link to a thread of this app says which one it is, in words that an agent understands.
    const known = !files.length && /^\S+#thread=\S+$/.test(text.trim()) && app.called(text.trim())
    if (known) { ev.preventDefault(); const before = field.value.slice(0, field.selectionStart); return put_in(field, /\S$/.test(before) ? ' ' + known : known) }
    if (!files.length && bytes_of(text).length >= LONG) files.push(new File([text], 'pasted.txt', { type: 'text/plain' }))
    if (!files.length) return
    ev.preventDefault(); attach(field, files)
  })

  // Files are dropped anywhere on the page of a thread, or on its row in the list, which opens it.
  let under_hand = null
  const lit = el => { if (el === under_hand) return; under_hand?.classList.remove('drop'); under_hand = el; el?.classList.add('drop') }
  const target = el => el.closest?.('.swipe[data-row]')?.querySelector('.card') ?? near(el)?.closest('.comp')
  root.addEventListener('dragover', ev => { if (![...ev.dataTransfer?.types ?? []].includes('Files')) return; const at = target(ev.target); if (at) ev.preventDefault(); lit(at ?? null) })
  root.addEventListener('dragleave', ev => { if (!root.contains(ev.relatedTarget)) lit(null) })
  root.addEventListener('drop', ev => {
    const at = target(ev.target), files = [...ev.dataTransfer?.files ?? []]
    lit(null)
    if (!at || !files.length) return
    ev.preventDefault()
    if (!at.matches('.card')) return attach(at.querySelector('textarea'), files)
    app.event('click', at); app.draw()
    const field = root.querySelector('.page .comp textarea')
    if (field) attach(field, files)
  })

  root.addEventListener('click', ev => {
    const stop = ev.target.closest('[data-halt]')
    if (stop) return under.get(stop.dataset.halt)?.abort()
    const field = ev.target.closest('[data-attach]') && near(ev.target)
    if (!field) return
    const pick = Object.assign(document.createElement('input'), { type: 'file', multiple: true })
    pick.addEventListener('change', () => attach(field, [...pick.files]))
    pick.click()
  })

  // A mark that is typed while words are chosen goes round them.
  root.addEventListener('beforeinput', ev => {
    const field = ev.target
    if (field.matches?.('.comp textarea') && ev.inputType === 'insertText' && /^[`*_]$/.test(ev.data ?? '') && field.selectionStart !== field.selectionEnd && edits(field, app, ev.data)) ev.preventDefault()
  })
}
