import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'

const curl = fs.readFileSync(new URL('../../daemon/ring.blood', import.meta.url), 'utf8')
  .split('\n').find(l => l.includes('curl -sS')) ?? ''

test('a phone is rung with no body, so nobody on the way learns why', () => {
  assert.ok(curl.includes('Content-Length: 0'), 'the ring sends an empty body')
  assert.ok(curl.includes('Topic: need') && curl.includes('Urgency: high'))
  assert.ok(!curl.includes('$what') && !curl.includes('$words'), 'neither the reason nor the words go in the push')
})
