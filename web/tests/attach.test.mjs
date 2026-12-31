import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'

const source = fs.readFileSync(new URL('../write.js', import.meta.url), 'utf8')
const { writes } = new Function(source.replace(/^export /gm, '') + '\nreturn { writes }')()

test('two pasted pictures wait in paste order even when the second upload finishes first', async () => {
  const events = [], sent = []
  globalThis.XMLHttpRequest = class {
    constructor() { this.upload = {} }
    open(how, url) { this.url = url }
    send(file) {
      const one = { xhr: this, name: file.name, over: false }
      sent.push(one)
      globalThis.finish_upload?.(sent.length - 1)
    }
  }
  globalThis.document = { addEventListener() {}, querySelector: () => null }
  globalThis.location = { origin: 'http://localhost' }
  const root = { dataset: { resizePictures: 'no' }, addEventListener() {}, querySelector: () => field }
  const field = {
    closest: sel => sel === '.comp' ? field : null,
    querySelector: sel => sel === '[data-attach]' ? { dataset: { attach: 'p/1' } } : null,
    focus() {},
  }
  const app = { event(kind, target, said) { if (kind === 'file') events.push(said); return true } }
  writes(root, app, () => {})
  // If both uploads were in flight, the second would answer before the first.
  globalThis.finish_upload = i => {
    if (i === 1) {
      if (!sent[1].over) { sent[1].over = true; sent[1].xhr.status = 200; sent[1].xhr.responseText = '[second.png](</h/files/2-second.png>)'; sent[1].xhr.onload() }
      if (!sent[0].over) { sent[0].over = true; sent[0].xhr.status = 200; sent[0].xhr.responseText = '[first.png](</h/files/1-first.png>)'; sent[0].xhr.onload() }
    } else if (i === 0) {
      setTimeout(() => {
        if (!sent[0].over) { sent[0].over = true; sent[0].xhr.status = 200; sent[0].xhr.responseText = '[first.png](</h/files/1-first.png>)'; sent[0].xhr.onload() }
      }, 0)
    }
  }
  app.add([{ name: 'first.png', type: 'image/png' }, { name: 'second.png', type: 'image/png' }])
  await new Promise(g => setTimeout(g, 30))
  const done = events.filter(e => e.includes(' there ')).map(e => e.split(' there ')[1])
  assert.deepEqual(done, ['[first.png](</h/files/1-first.png>)', '[second.png](</h/files/2-second.png>)'])
  delete globalThis.finish_upload
})
