// Stands in for toron where nothing is installed: `play.wasm` holds the real rules and agents that follow
// a script, and this answers the app's requests from it. `tools/try.py` puts it all into one page.
// Made-up subscription numbers: no harness's own account, workspace or error text.
const made_up_limits = newer => {
  const at = Date.now()
  const tomorrow = new Date(at)
  tomorrow.setDate(tomorrow.getDate() + 1)
  tomorrow.setHours(9, 0, 0, 0)
  const more = newer ? [3, 1, 2] : [0, 0, 0]
  return [
    { harness: 'claude', at, status: 'ok', windows: [
      { name: 'Session', used: 62 + more[0], resets_at: at + 3 * 3600_000, lasts: 5 * 3600_000 },
      { name: 'Weekly', used: 91 + more[1], resets_at: tomorrow.getTime(), lasts: 7 * 86400_000 }
    ] },
    { harness: 'opencode', at, status: 'ok', windows: [
      { name: 'Go session', used: 12 + more[2], resets_at: at + 2 * 3600_000, lasts: 5 * 3600_000 }
    ] },
    { harness: 'pi', at, status: 'unsupported', windows: [] }
  ]
}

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
  let given = made_up_limits(false)
  const ask = (path, body = '') => { const said = read(lend([path, body], (...a) => e.play_ask(play, ...a))); return [said[0] === 'y', said.slice(1)] }
  e.play_clocks(play, -60 * new Date().getTimezoneOffset())
  let feed, rest = ''
  const tick = now => { const said = read(e.play_tick(play, now)); if (feed) feed(said); else rest += said }
  setInterval(() => tick(Date.now()), 250)
  tick(Date.now())

  // A reply that goes on: `more` gives what there is by now.
  const goes = (more, signal) => new Response(new ReadableStream({
    start(to) { const id = setInterval(() => { const said = more(); if (said) to.enqueue(enc.encode(said)) }, 200); signal?.addEventListener('abort', () => { clearInterval(id); try { to.close() } catch {} }) },
  }))
  // A test may hold an answer back and let the person keep typing.
  const fetch_now = async (path, { body, signal } = {}) => {
      if (path === '/limits/look') { given = made_up_limits(true); return new Response(JSON.stringify(given), { status: 200, headers: { 'content-type': 'application/json' } }) }
      if (path === '/limits') return new Response(JSON.stringify(given), { status: 200, headers: { 'content-type': 'application/json' } })
      if (path.startsWith('feed')) return new Response(new ReadableStream({ start(to) { feed = said => { if (said) to.enqueue(enc.encode(said)) }; feed(rest); rest = '' } }))
      const said = /^(.*\/said\/[1-9]\d*)\?from=(\d+)$/.exec(path)
      if (said) { let at = +said[2]; return goes(() => { const all = enc.encode(read(lend([said[1]], (...a) => e.play_said(play, ...a)))), more = dec.decode(all.subarray(at)); at = all.length; return more }, signal) }
      const [ok, text] = ask(path.split('?')[0], body ?? '')
      return new Response(text, { status: ok ? 200 : 409 })
    }
  const fetch = async (path, opts = {}) => {
    const at = globalThis.hold?.findIndex(h => path.includes(h)) ?? -1
    if (at >= 0) {
      globalThis.hold.splice(at, 1)
      return new Promise(go => (globalThis.held ??= []).push(() => go(fetch_now(path, opts))))
    }
    return fetch_now(path, opts)
  }

  return {
    ask, tick,
    framed: path => ask(path)[1],
    // A test may have it keep them.
    Sends: class {
      upload = {}; status = 400; responseText = 'This example keeps no files.'
      open() {}
      abort() { clearTimeout(this.over); this.onabort() }
      send(file) {
        globalThis.got = file
        if (globalThis.keeps) { this.status = 200; this.responseText = `${(file.type || '').startsWith('image/') ? '!' : ''}[${file.name}](</example/files/1-${file.name}>)`; this.upload.onprogress({ lengthComputable: true, loaded: 1, total: 2 }) }
        this.over = setTimeout(() => this.onload(), globalThis.keeps ?? 0)
      }
    },
    fetch,    // Three projects with something going on, as after a morning's work.
    fill() {
      ask('mark', JSON.stringify({ key: 'set/used_limits', value: '=yes' }))
      const tell = (room, x) => ask(room + '/tell', JSON.stringify(x))
      const lead = (room, post) => tell(room, { Lead: { seat: null, post: { words: '', crew: [{ on: 'opencode:opencode/hy4-flash-free', most: 2 }, { on: 'pi', most: 1 }], panes: 'rex', stand: '', first: false, ...post } } })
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
      ask('wish', JSON.stringify({ Folder: { path: '~/lantern' } })); ask('wish', JSON.stringify({ Folder: { path: '~/code/quay' } })); ask('reach/studio'); ask('reach/attic'); ask('m/studio/wish', JSON.stringify({ Folder: { path: '~/code/tidepool' } }))
      const rooms = JSON.parse(ask('rooms')[1]), [lantern, quay, tidepool] = ['lantern', 'quay', 'tidepool'].map(n => rooms[n])
      lead(quay, { name: 'june', model: 'opencode:opencode/hy4-flash-free' }); lead(lantern, { name: 'ada', model: 'claude:opus', words: 'No new dependencies. Ask me before anything that changes the database.', first: true }); lead(tidepool, { name: 'otto', model: 'claude:opus', most: 2, panes: 'herd-core', crew_stand: 'claude:haiku' })
      want(quay, 'Limit public search to 60 calls a minute'); goes(70, { [quay]: 'Only public ones' })
      // Done again and again, one after the other in one thread; and one that comes in the morning.
      const daily = (room, set) => tell(room, { Routine: { does: { Set: { id: null, set: { zone: Intl.DateTimeFormat().resolvedOptions().timeZone, to: 1, ...set }, post: null } } } })
      daily(quay, { name: 'Watch the checks', words: 'See what broke since the last time, and say so only if something did.', when: 'every 15', same: true, most: 40 })
      daily(lantern, { name: 'Monday dependencies', words: 'Look through the dependencies for known holes and for what is out of date. Bring one change that puts the worst of it right.', when: '30 9 * * 1', plan: true })
      const cook = (room, does) => tell(room, { Recipe: { does } })
      cook(quay, { Keep: { id: null, text: '# Release\nPuts a new version out.\n\nNeeds: version\n\n## Notes\nWrite what changed since the last tag, for the people who use it. Ten lines at most.\n\n## Tests\nTries: 2, 1 minute apart\n```sh\nmake test\n```\n\n## Ship it?\nAfter: Notes, Tests\nAsk: Ship {version}?\n\n{Notes}\nChoices: Ship, Hold\nStop if: Hold\n\n## Publish\n```sh\nmake publish VERSION="$VERSION"\n```\n' } })
      cook(quay, { Start: { id: 0, given: [{ name: 'version', is: '2.4' }], to: null } }); goes(30, { [quay]: 'Ship' })
      for (let k = 0; k < 2; k++) { tick(now += 15 * 60_000); goes(8) }
      tick(now = Date.now() - 79_000)
      want(tidepool, 'Move the nightly job off the old queue'); goes(8); want(lantern, 'Queue edits made offline and send them when the connection is back'); goes(24)
      // A long thread of its own, of real words that stay when the page draws again.
      tell(lantern, { Ask: { by: 0, epoch: 0, parent: null, to: 1, kind: { Reply: { choices: [] } }, text: 'Notes from the offline work', after: [], plan: false } })
      const long = world(lantern).asks.length - 1
      const subjects = ['queue', 'retries', 'badges', 'order', 'connection', 'files', 'checks', 'landing']
      const details = ['edited while offline', 'held until the connection came back', 'sent in the order they were written', 'shown as a count on the row', 'kept when the page drew again', 'marked as already answered', 'taken back before it went out', 'checked before anything landed']
      for (let i = 0; i < 40; i++) tell(lantern, { Ask: { by: 0, epoch: 0, parent: long, to: 1, kind: { Reply: { choices: [] } }, text: 'Note ' + i + ' on the ' + subjects[i % subjects.length] + ': these words were ' + details[Math.floor(i / subjects.length) % details.length] + ', and the thread kept its place as more came in. We went through each row again when the connection returned, checked the order against the time each edit was made, and wrote down what had been taken back before it went out. Nothing here is a test row; it is the working log of the offline edits, kept so that the next morning the whole story could be read from top to bottom without guessing what happened while there was no network.', after: [], plan: false } })
      // Every note is answered, and what follows from that has happened, before anybody looks: a page that still talks moves what is pressed.
      goes(45)
    },
  }
}
