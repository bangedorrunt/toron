import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'

const source = fs.readFileSync(new URL('../touch.js', import.meta.url), 'utf8')
const pointer = source.match(/root\.addEventListener\('pointermove', ev => \{[\s\S]*?\}, \{ passive: true \}\)/)?.[0] ?? ''
const follow = source.match(/else if \(now && \(now !== chat \|\| low && now\.scrollHeight !== high\)\) \{[\s\S]*?\n      \}/)?.[0] ?? ''

test('a hand aiming at a button holds the thread still while new words come', () => {
  assert.ok(source.includes('aiming = false'))
  assert.ok(pointer.includes("ev.target.closest?.('button')"))
  assert.ok(pointer.includes("behavior: 'instant'"), 'aiming cancels a smooth follow')
  assert.ok(follow.includes('if (aiming)'), 'new words do not start a smooth follow under an aiming hand')
  assert.ok(follow.includes("behavior: 'instant'"))
  assert.ok(source.includes("for (const e of ['pointerup', 'pointercancel', 'blur']) addEventListener(e, unaim)"))
})
