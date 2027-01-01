import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'

const read = name => fs.readFileSync(new URL('../' + name, import.meta.url), 'utf8')
const manifest = JSON.parse(read('app.webmanifest'))
const html = read('index.html')

test('a phone opens as a page on the home screen, without the browser bars', () => {
  assert.equal(manifest.display, 'standalone')
  assert.equal(manifest.start_url, '/')
  assert.equal(manifest.name, 'toron')
  assert.ok(manifest.icons.length >= 2)
  assert.ok(html.includes('rel="manifest" href="app.webmanifest"'))
  assert.ok(html.includes('name="apple-mobile-web-app-capable" content="yes"'))
})
