import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'

const source = fs.readFileSync(new URL('../said.js', import.meta.url), 'utf8')
const says = new Function(source.replace(/^import .*$/gm, '').replace(/^export /gm, '') + '\nreturn says')()

function box() {
  const attrs = {}, classes = new Set()
  const button = {
    attrs, dataset: { do: 'preview' },
    title: '',
    closest: s => s === '.code' ? code : s === '.md' ? { nodeType: 1 } : null,
    setAttribute(k, v) { attrs[k] = v },
  }
  const code = {
    classList: {
      toggle(name) { if (classes.has(name)) { classes.delete(name); return false }; classes.add(name); return true },
    },
  }
  let click = null
  const root = {
    addEventListener(k, f) { if (k === 'click') click = f },
    querySelector: () => null,
  }
  globalThis.document = { addEventListener() {}, querySelector: () => null, querySelectorAll: () => [] }
  globalThis.setTimeout = () => 0
  globalThis.matchMedia = () => ({ matches: false, addEventListener() {} })
  globalThis.addEventListener = () => {}
  says(root, { event() { return true } })
  return { button, code, classes, fire: () => click({ target: { closest: () => button }, preventDefault() {}, stopImmediatePropagation() {} }) }
}

test('a rendered markdown fence swaps between source and preview labels', () => {
  const w = box()
  w.fire()
  assert.equal(w.classes.has('previewing'), true)
  assert.equal(w.button.attrs['aria-pressed'], 'true')
  assert.equal(w.button.attrs['aria-label'], 'Show markdown source')
  w.fire()
  assert.equal(w.button.attrs['aria-pressed'], 'false')
  assert.equal(w.button.attrs['aria-label'], 'Show rendered markdown')
})
