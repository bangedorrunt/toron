import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import { createRequire } from 'node:module'

const require = createRequire(import.meta.url)
const { JSDOM } = require('/tmp/w/t3/node_modules/.pnpm/jsdom@30.1.0_@noble+hashes@1.8.0/node_modules/jsdom')
const { document } = new JSDOM('<body></body>').window
const source = fs.readFileSync(new URL('../app.js', import.meta.url), 'utf8')
  .split('// ---- together')[0].replace(/^import .*$/gm, '').replace(/^export /gm, '')
const laid = (el, html) => { el.innerHTML = html; return [...el.childNodes] }
const move = { calm: () => false }
const { make } = new Function('document', 'laid', 'ICONS', 'move', `${source}\nreturn { make }`)(document, laid, {}, move)

test('an entry animation runs once when its node comes in, whatever the attribute order', () => {
  const one = make(['div', { html: '<p>Hello world</p>', flow: '' }, []])
  const two = make(['div', { flow: '', html: '<p>Hello world</p>' }, []])
  assert.equal(one.querySelectorAll('.w').length, 2)
  assert.equal(two.querySelectorAll('.w').length, 2)
})
