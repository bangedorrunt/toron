import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'

const source = name => fs.readFileSync(new URL('../' + name, import.meta.url), 'utf8')
const FILES = [...source('had.js').match(/const FILES = \[([^\]]+)\]/)[1].matchAll(/'([^']+)'/g)].map(m => m[1])
const served = fs.readFileSync(new URL('../../daemon/hub.blood', import.meta.url), 'utf8').match(/"index\.html" => "text\/html; charset=utf-8"\n\s*"([\s\S]*?)" => "text\/javascript; charset=utf-8"/)[1]
  .split('" | "').map(x => x.replace(/^"/, ''))

test('every module the page imports is kept for offline and served', () => {
  const seen = new Set(), todo = ['app.js']
  while (todo.length) {
    const name = todo.pop()
    if (seen.has(name)) continue
    seen.add(name)
    assert.ok(FILES.includes(name), `${name} is missing from FILES in had.js`)
    assert.ok(served.includes(name), `${name} is missing from the server's js files in daemon/hub.blood`)
    for (const [, rel] of source(name).matchAll(/(?:from |import\(|import )['"]\.\/([^'"]+)['"]/g)) todo.push(rel)
  }
  assert.ok(seen.size >= 7, `only ${seen.size} modules walked`)
})
