import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { execFileSync } from 'node:child_process'

// The dev-only hot swap lives in tools/, never in what toron app serves or what the Mac app ships.
const read = p => fs.readFileSync(new URL(p, import.meta.url), 'utf8')
const dir = p => fs.readdirSync(new URL(p, import.meta.url), { withFileTypes: true })

test('nothing of the dev swap is served, kept offline, or in the Mac app', () => {
  const files = [...read('../had.js').match(/const FILES = \[([^\]]+)\]/)[1].matchAll(/'([^']+)'/g)].map(m => m[1])
  const hub = read('../../daemon/hub.blood')
  const served = hub.match(/"index\.html" => "text\/html; charset=utf-8"\n\s*"([\s\S]*?)" => "text\/javascript; charset=utf-8"/)[1]
  for (const word of ['dev-swap', 'dev.js', 'dev.sh', 'toronDev', 'toronSwap', 'swap_places', 'swap_wasm', 'no-store', 'dev_stamp']) {
    assert.equal(files.some(f => f.includes(word)), false, `${word} in FILES`)
    assert.equal(served.includes(word), false, `${word} in what toron app serves`)
    assert.equal(hub.includes(word), false, `${word} in the daemon`)
    assert.equal(read('../index.html').includes(word), false, `${word} in index.html`)
    assert.equal(read('../app.js').includes(word), false, `${word} in web/app.js`)
    for (const one of dir('../../desk')) if (one.name.endsWith('.blood')) assert.equal(read('../../desk/' + one.name).includes(word), false, `${word} in desk/${one.name}`)
  }
  assert.equal(read('../../tools/dev.sh').includes('dev-swap.js'), true)
  assert.equal(read('../../tools/dev.sh').includes('mktemp -d'), true)
  assert.equal(read('../../tools/dev.sh').includes('web/*.js'), true)
})

test('the join puts the few hooks into its own copy of app.js and fails loudly on a changed base', () => {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'toron-dev-'))
  try {
    const out = path.join(tmp, 'app.js'), manifest = path.join(tmp, 'app.webmanifest')
    const join = () => execFileSync(process.execPath, ['tools/dev.js', 'web/app.js', 'tools/dev-swap.js', out, manifest, '1 2 3'], { cwd: new URL('../../', import.meta.url).pathname, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] })
    join()
    assert.throws(() => execFileSync(process.execPath, ['tools/dev.js', out, 'tools/dev-swap.js', path.join(tmp, 'again.js'), manifest, '1 2 3'], { cwd: new URL('../../', import.meta.url).pathname, stdio: ['ignore', 'pipe', 'pipe'] }), /dev join: expected one/)
    const got = fs.readFileSync(out, 'utf8')
    assert.equal(got.includes('toronSwap'), true)
    assert.equal(got.includes('async function follow(tell, there, gone)'), true)
    assert.equal(got.includes('function follows()'), true)
    assert.equal(got.includes('let app = null'), true)
    assert.equal(got.includes('page_close(app)'), true)
    assert.equal(got.indexOf('swap_watch()') < got.lastIndexOf('}'), true, 'the swap sits inside the page block')
    assert.equal(JSON.parse(fs.readFileSync(manifest, 'utf8')).dev_stamp, '1 2 3')
  } finally { fs.rmSync(tmp, { recursive: true, force: true }) }
})
