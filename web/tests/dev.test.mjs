import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'

// The dev-only hot swap lives in tools/, never in what toron app serves or what the Mac app ships.
const read = p => fs.readFileSync(new URL(p, import.meta.url), 'utf8')
const dir = p => fs.readdirSync(new URL(p, import.meta.url), { withFileTypes: true })

test('nothing of the dev swap is served, kept offline, or in the Mac app', () => {
  const files = [...read('../had.js').match(/const FILES = \[([^\]]+)\]/)[1].matchAll(/'([^']+)'/g)].map(m => m[1])
  const hub = read('../../daemon/hub.blood')
  const served = hub.match(/"index\.html" => "text\/html; charset=utf-8"\n\s*"([\s\S]*?)" => "text\/javascript; charset=utf-8"/)[1]
  for (const word of ['dev-swap', 'dev.sh', 'toronDev', 'toronSwap', 'swap_places', 'swap_wasm', 'no-store']) {
    assert.equal(files.some(f => f.includes(word)), false, `${word} in FILES`)
    assert.equal(served.includes(word), false, `${word} in what toron app serves`)
    assert.equal(hub.includes(word), false, `${word} in the daemon`)
    assert.equal(read('../index.html').includes(word), false, `${word} in index.html`)
    for (const one of dir('../../desk')) if (one.name.endsWith('.blood')) assert.equal(read('../../desk/' + one.name).includes(word), false, `${word} in desk/${one.name}`)
  }
  // No web module imports or mentions the swap script; the two hooks in app.js are all that remain.
  for (const one of dir('../')) if (one.name.endsWith('.js')) {
    const text = read('../' + one.name)
    if (one.name === 'app.js') {
      assert.equal(text.includes('dev-swap.js'), true)
      assert.equal((text.match(/dev-only swap/gi) ?? []).length, 2, 'only the two one-line hooks')
      assert.equal(text.includes('setInterval(async'), false)
      assert.equal(text.includes('toronDev'), false)
    } else {
      for (const word of ['dev-swap', 'toronDev', 'swap_places']) assert.equal(text.includes(word), false, `${word} in web/${one.name}`)
    }
  }
  // The dev folder is made by tools/dev.sh alone.
  assert.equal(read('../../tools/dev.sh').includes('dev-swap.js'), true)
  assert.equal(read('../../tools/dev.sh').includes('toron app --web'), true)
})
