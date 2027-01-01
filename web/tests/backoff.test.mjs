import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'

const source = fs.readFileSync(new URL('../app.js', import.meta.url), 'utf8')
const [, wait] = source.match(/await rest\((Math\.min\(5000, 300 \* \+\+tries\))\)/) ?? []
assert.ok(wait, 'the line has a growing wait')
const backoff = new Function('tries', `return ${wait}`)

test('the line retries closer together at first, never more than five seconds apart, and wakes on a page', () => {
  let tries = 0
  const waits = [...Array(20).keys()].map(() => backoff(++tries))
  assert.ok(waits[0] < 1000 && waits[0] < waits[1])
  assert.ok(waits.every((w, i) => i === 0 || w >= waits[i - 1]))
  assert.equal(waits.at(-1), 5000)
  assert.ok(source.includes("addEventListener('online', now)"))
  assert.ok(source.includes("addEventListener('pageshow', now)"))
})
