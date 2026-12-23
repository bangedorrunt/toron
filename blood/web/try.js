// Stands in for toron where nothing is installed: `play.wasm` holds the real rules and agents that follow
// a script, and this answers the app's requests from it. `tools/try.py` puts it all into one page.
export async function played(wasm) {
  const { instance: { exports: e } } = await WebAssembly.instantiate(wasm, {})
  e.__wasm_call_ctors?.()
  const enc = new TextEncoder(), dec = new TextDecoder(), play = e.play_open()
  const lend = (texts, use) => {
    const held = texts.map(t => { const b = enc.encode(t), p = e.blood_alloc(b.length || 1, 16) >>> 0; new Uint8Array(e.memory.buffer, p, b.length).set(b); return [p, b.length] })
    try { return use(...held.flat()) } finally { for (const [p, n] of held) e.blood_free(p, n || 1) }
  }
  const read = n => {
    if (!n) return ''
    const p = e.blood_alloc(n, 16) >>> 0
    try { e.play_read(play, p, n); return dec.decode(new Uint8Array(e.memory.buffer, p, n)) } finally { e.blood_free(p, n) }
  }
  const ask = (path, body = '') => { const said = read(lend([path, body], (...a) => e.play_ask(play, ...a))); return [said[0] === 'y', said.slice(1)] }
  let feed, rest = ''
  const tick = now => { const said = read(e.play_tick(play, now)); if (feed) feed(said); else rest += said }
  setInterval(() => tick(Date.now()), 250)
  tick(Date.now())

  // A reply that goes on: `more` gives what there is by now.
  const goes = (more, signal) => new Response(new ReadableStream({
    start(to) { const id = setInterval(() => { const said = more(); if (said) to.enqueue(enc.encode(said)) }, 200); signal?.addEventListener('abort', () => { clearInterval(id); try { to.close() } catch {} }) },
  }))
  return {
    ask, tick,
    async fetch(path, { body, signal } = {}) {
      if (path.startsWith('feed')) return new Response(new ReadableStream({ start(to) { feed = said => { if (said) to.enqueue(enc.encode(said)) }; feed(rest); rest = '' } }))
      const said = /^(.*\/said\/[1-9]\d*)\?from=(\d+)$/.exec(path)
      if (said) { let at = +said[2]; return goes(() => { const all = enc.encode(read(lend([said[1]], (...a) => e.play_said(play, ...a)))), more = dec.decode(all.subarray(at)); at = all.length; return more }, signal) }
      if (path.includes('/files/')) return new Response('This example keeps no files.', { status: 400 })
      const [ok, text] = ask(path.replace(/\?once=.*$/, ''), body ?? '')
      return new Response(text, { status: ok ? 200 : 409 })
    },
    // Three projects with something going on, as after a morning's work.
    fill() {
      const tell = (room, x) => ask(room + '/tell', JSON.stringify(x))
      const lead = (room, post) => tell(room, { Lead: { seat: null, post: { words: '', crew: 'opencode:opencode/muse-ember-1.1-free', most: 3, panes: 'rex', stand: '', crew_stand: '', first: false, ...post } } })
      const want = (room, text, more = {}) => tell(room, { Ask: { by: 0, epoch: 0, parent: null, to: 1, kind: { Reply: { choices: [] } }, text, after: [], plan: false, ...more } })
      const world = room => JSON.parse(ask(room + '/world')[1])
      let now = Date.now() - 47 * 60_000
      const goes = (seconds, answers = {}) => {
        for (let k = 0; k < seconds * 2; k++) {
          tick(now += 500)
          if (k % 6 === 0) for (const room in answers) world(room).asks.forEach((a, n) => { if (a.to === 0 && a.end === 'Open' && a.kind.Reply) tell(room, { Answer: { by: 0, epoch: 0, ask: n, ok: true, text: answers[room] } }) })
        }
      }
      tick(now)
      ask('wish', JSON.stringify({ Folder: { path: '~/lantern' } })); ask('wish', JSON.stringify({ Folder: { path: '~/code/quay' } })); ask('reach/studio'); ask('m/studio/wish', JSON.stringify({ Folder: { path: '~/code/tidepool' } }))
      const rooms = JSON.parse(ask('rooms')[1]), [lantern, quay, tidepool] = ['lantern', 'quay', 'tidepool'].map(n => rooms[n])
      lead(quay, { name: 'june', model: 'opencode:opencode/muse-ember-1.1-free', most: 2 }); lead(lantern, { name: 'ada', model: 'claude:opus', words: 'No new dependencies. Ask me before anything that changes the database.', first: true }); lead(tidepool, { name: 'otto', model: 'claude:opus', most: 2, panes: 'herd-core', crew_stand: 'claude:haiku' })
      want(quay, 'Limit public search to 60 calls a minute'); goes(70, { [quay]: 'Only public ones' })
      tick(now = Date.now() - 34_000)
      want(tidepool, 'Move the nightly job off the old queue'); goes(8); want(lantern, 'Queue edits made offline and send them when the connection is back'); goes(24)
    },
  }
}
