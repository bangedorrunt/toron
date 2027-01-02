import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'

const source = fs.readFileSync(new URL('../app.js', import.meta.url), 'utf8').split('// ---- together')[0]
const { afresh_line } = new Function(source.replace(/^import .*$/gm, '').replace(/^export /gm, '') + '\nreturn { afresh_line }')()

const state = JSON.stringify({
  name: 'this page', version: '1',
  drafts: [{ to: '"New"', n: 2, v: 5, words: { text: 'Half a thought', files: [] }, others: [], heard: [] }],
  last: { screen: 'old', at: '{"Thread":{"room":"1","ask":0}}' },
})

test('an afresh page drops what the hub kept of the words that broke it', async () => {
  const data = { 'toron afresh': 'yes', 'toron screen': 'fresh-1' }
  globalThis.sessionStorage = { getItem: k => data[k] ?? null, removeItem: k => { delete data[k] } }
  const calls = []
  globalThis.fetch = async (url, opts) => { calls.push([url, opts]); return { ok: true } }
  const line = afresh_line('0 ' + state)
  assert.equal(calls.length, 1)
  assert.equal(calls[0][0], 'draft')
  const word = JSON.parse(calls[0][1].body)
  assert.equal(word.to, '"New"')
  assert.equal(word.screen, 'fresh-1')
  assert.deepEqual(word.gone, { text: 'Half a thought', files: [] })
  assert.ok(word.seq > 0)
  const given = JSON.parse(line.slice(2))
  assert.deepEqual(given.drafts, [])
  assert.equal(given.last, null)
  // Only the first state after opening afresh is stripped; later news from the hub stands.
  assert.equal(afresh_line('0 ' + state), '0 ' + state)
  assert.equal(calls.length, 1)
})

test('another line first, or a line that is not the state, keeps the afresh mark', () => {
  const data = { 'toron afresh': 'yes', 'toron screen': 'fresh-2' }
  globalThis.sessionStorage = { getItem: k => data[k] ?? null, removeItem: k => { delete data[k] } }
  const calls = []
  globalThis.fetch = async (url, opts) => { calls.push([url, opts]); return { ok: true } }
  assert.equal(afresh_line('1 @0'), '1 @0')
  assert.equal(afresh_line('0 not json'), '0 not json')
  assert.equal(data['toron afresh'], 'yes')
  assert.equal(calls.length, 0)
  assert.equal(afresh_line('0 ' + JSON.stringify({ name: 'this page', drafts: [], last: null })), '0 ' + JSON.stringify({ name: 'this page', drafts: [], last: null }))
  assert.equal(data['toron afresh'], undefined)
})
