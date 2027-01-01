import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'

const source = fs.readFileSync(new URL('../write.js', import.meta.url), 'utf8')
const { writes } = new Function(source.replace(/^export /gm, '') + '\nreturn { writes }')()

test('pasted files go up side by side, so one does not hold back another', async () => {
  const events = [], sent = []
  globalThis.XMLHttpRequest = class {
    constructor() { this.upload = {} }
    open(how, url) { this.url = url }
    send(file) { sent.push({ xhr: this, name: file.name }) }
  }
  globalThis.document = { addEventListener() {}, querySelector: () => null }
  globalThis.location = { origin: 'http://localhost' }
  const root = { dataset: { resizePictures: 'no' }, addEventListener() {}, querySelector: () => null }
  const field = {
    closest: sel => sel === '.comp' ? field : null,
    querySelector: sel => sel === '[data-attach]' ? { dataset: { attach: 'p/1' } } : null,
    focus() {},
  }
  root.querySelector = () => field
  const app = { event(kind, target, said) { if (kind === 'file') events.push(said); return true } }
  writes(root, app, () => {})
  app.add([{ name: 'first.png', type: 'image/png' }, { name: 'second.png', type: 'image/png' }])
  await new Promise(g => setTimeout(g, 20))
  assert.deepEqual(sent.map(s => s.name), ['first.png', 'second.png'])
  assert.equal(events.filter(e => e.includes(' 0 ')).length, 2)
  // The second upload ends first; each file reports its own completion without waiting for the first.
  sent[1].xhr.status = 200; sent[1].xhr.responseText = '[second.png](</h/files/2-second.png>)'; sent[1].xhr.onload()
  assert.equal(events.filter(e => e.includes(' there ')).length, 1)
  sent[0].xhr.status = 200; sent[0].xhr.responseText = '[first.png](</h/files/1-first.png>)'; sent[0].xhr.onload()
  assert.deepEqual(events.filter(e => e.includes(' there ')).map(e => e.split(' there ')[1]), [
    '[second.png](</h/files/2-second.png>)', '[first.png](</h/files/1-first.png>)',
  ])
})
