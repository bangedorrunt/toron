import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'

const source = fs.readFileSync(new URL('../said.js', import.meta.url), 'utf8')
const { file_menu } = new Function(source.replace(/^import .*$/gm, '').replace(/^export /gm, '') + '\nreturn { file_menu }')()

function scene() {
  const events = [], copied = [], downloads = [], global_keys = {}
  globalThis.ICONS = {}
  globalThis.addEventListener = (k, f) => { (global_keys[k] ??= []).push(f) }
  globalThis.removeEventListener = () => {}
  Object.defineProperty(globalThis, 'navigator', { value: { clipboard: { writeText: t => copied.push(t) } }, configurable: true })
  globalThis.document = {
    body: { append(a) { downloads.push(a) } },
    createElement(tag) {
      return {
        tag, className: '', dataset: {}, attrs: {}, style: {}, textContent: '', kids: [],
        setAttribute(k, v) { this.attrs[k] = v },
        append(...xs) { this.kids.push(...xs) },
        addEventListener(k, f) { (this.handlers ??= {})[k] = f },
        remove() { this.gone = true },
        contains(x) { return this.kids.includes(x) },
        click() {},
      }
    },
  }
  const root = { kids: [], querySelector: () => null, append(x) { this.kids.push(x) } }
  const app = { event(name, target, value) { events.push([name, value]); return true } }
  const chip = { dataset: { file: 'src/a.rs:7', full: 'p/1/files/src/a.rs:7', base: 'p/1' } }
  const menu = file_menu(root, app, chip, 12, 34)
  return { menu, events, copied, downloads, root }
}

test('a file chip menu copies, downloads, opens the diff and the chosen editor', () => {
  const w = scene()
  assert.equal(w.menu.attrs.role, 'menu')
  assert.deepEqual(w.menu.kids.map(k => k.textContent), [
    'Copy relative path', 'Copy full path', 'Download', 'Copy file', 'Open diff', 'Open in editor',
  ])
  w.menu.kids[0].handlers.click()
  w.menu.kids[1].handlers.click()
  assert.deepEqual(w.copied, ['src/a.rs:7', 'p/1/files/src/a.rs:7'])
  w.menu.kids[4].handlers.click()
  w.menu.kids[5].handlers.click()
  assert.deepEqual(w.events, [['diff', 'src/a.rs:7'], ['edit', 'src/a.rs:7']])
})

test('Download asks for the raw file at its path', () => {
  const w = scene()
  w.menu.kids[2].handlers.click()
  assert.equal(w.downloads.length, 1)
  assert.equal(w.downloads[0].href, 'p/1/raw?at=src%2Fa.rs&keep')
  assert.equal(w.downloads[0].download, 'a.rs')
})
