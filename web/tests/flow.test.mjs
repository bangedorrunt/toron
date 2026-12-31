import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'

const text = data => ({ nodeType: 3, data, parentElement: null, replaceWith(...xs) {
  const at = this.parentElement.childNodes.indexOf(this)
  this.parentElement.childNodes.splice(at, 1, ...xs)
  for (const x of xs) if (x && typeof x === "object") x.parentElement = this.parentElement
} })
const document = { createElement(tag) {
  return { nodeType: 1, tagName: tag.toUpperCase(), className: '', attrs: {}, childNodes: [], parentElement: null,
    setAttribute(k, v) { this.attrs[k] = v }, hasAttribute(k) { return k in this.attrs },
    matches() { return false },
    append(...xs) { for (const x of xs) { this.childNodes.push(x); x.parentElement = this } },
    querySelectorAll(sel) { const out = []; const walk = n => { for (const k of n.childNodes ?? []) { if (k.nodeType === 1) { if (sel === '.w' && k.className === 'w') out.push(k); walk(k) } } }; walk(this); return out },
  }
} }
const source = fs.readFileSync(new URL('../app.js', import.meta.url), 'utf8')
  .split('// ---- together')[0].replace(/^import .*$/gm, '').replace(/^export /gm, '')
const laid = (el, html) => { const p = document.createElement('p'); p.append(text(html.replace(/<[^>]+>/g, ''))); el.append(p); return [p] }
const move = { calm: () => false }
const { make } = new Function('document', 'laid', 'ICONS', 'move', `${source}\nreturn { make }`)(document, laid, {}, move)

test('an entry animation runs once when its node comes in, whatever the attribute order', () => {
  const one = make(['div', { html: '<p>Hello world</p>', flow: '' }, []])
  const two = make(['div', { flow: '', html: '<p>Hello world</p>' }, []])
  assert.equal(one.querySelectorAll('.w').length, 2)
  assert.equal(two.querySelectorAll('.w').length, 2)
})
