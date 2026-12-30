import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'

const source = fs.readFileSync(new URL('../read.js', import.meta.url), 'utf8')
const paging_keys = new Function(source.replace(/^import .*$/gm, '').replace(/^export /gm, '') + '\nreturn paging_keys')()

const env = { top: 5000, max: 20000, dist: 704 }
const down = (key, repeat = false) => ({ type: 'down', key, repeat })
const up = key => ({ type: 'up', key })

test('two quick taps take two pages, from where the first was going', () => {
  let s = null
  let r = paging_keys(s, down('PageDown'), env)
  assert.equal(r.take, true)
  assert.equal(r.state.start, 5000)
  const first_to = r.state.slide.to
  s = r.state
  r = paging_keys(s, down('PageDown'), { ...env, top: 5300 })
  assert.equal(r.take, true)
  assert.equal(r.state.start, first_to)
  assert.equal(r.state.slide.to, 5000 + 2 * 704)
})

test('a tap releases its timer on keyup and stays on its page', () => {
  let s = paging_keys(null, down('PageDown'), env).state
  const r = paging_keys(s, up('PageDown'), env)
  assert.equal(r.stop, false)
  assert.equal(r.state.holding, false)
  assert.equal(r.state.slide.to, 5704)
})

test('PageDown holds, then a PageUp tap takes over and goes up one page', () => {
  let s = paging_keys(null, down('PageDown'), env).state
  s = paging_keys(s, { type: 'hold' }, env).state
  assert.equal(s.holding, true)
  assert.equal(s.slide, null)
  // The other key while PageDown is held stops the hold and starts PageUp from where it stood.
  const r = paging_keys(s, down('PageUp'), { ...env, top: 8289 })
  assert.equal(r.take, true)
  assert.equal(r.stop, true)
  assert.equal(r.state.by, -1)
  assert.equal(r.state.start, 8289)
  assert.equal(r.state.slide.to, 8289 - 704)
  // Keyup of the tap after 80 ms ends neither the timer nor the page.
  const t = paging_keys(r.state, up('PageUp'), env)
  assert.equal(t.stop, false)
  assert.equal(t.state.slide.to, 8289 - 704)
  // Keyup of the old held key changes nothing now.
  const u = paging_keys(t.state, up('PageDown'), env)
  assert.equal(u.stop, false)
  assert.equal(u.state, t.state)
})

test('blur stops a hold, and a repeated key while held does nothing', () => {
  let s = paging_keys(null, down('PageDown'), env).state
  s = paging_keys(s, { type: 'hold' }, env).state
  assert.equal(paging_keys(s, down('PageDown', true), env).take, false)
  const r = paging_keys(s, { type: 'blur' }, env)
  assert.equal(r.state, null)
  assert.equal(r.stop, true)
})
