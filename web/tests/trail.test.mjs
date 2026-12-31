import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'

const source = fs.readFileSync(new URL('../touch.js', import.meta.url), 'utf8')
const trail = source.match(/  function trail\(\) \{[\s\S]*?\n  \}\n  let quiet/)[0].replace(/\n  let quiet$/, '')

function scene() {
  const pushes = [], goes = []
  const history = { pushState: s => pushes.push(s), go: by => goes.push(by) }
  const root = { dataset: { deep: '0', forth: '0' } }
  const api = new Function('root', 'history', 'phone', `let deep = 0, far = 0, quiet = false; ${trail}; return { trail, far: () => far, quiet: () => quiet }`)(root, history, () => false)
  return { root, pushes, goes, api }
}

test('the browser history follows two opens, a way back, and a new open after back', () => {
  const s = scene()
  s.root.dataset.deep = '1'; s.api.trail()
  s.root.dataset.deep = '2'; s.api.trail()
  assert.deepEqual(s.pushes, [{ far: 1 }, { far: 2 }])

  // A way back leaves a thread in the forward stack.
  s.root.dataset.deep = '1'; s.root.dataset.forth = '1'; s.api.trail()
  assert.deepEqual(s.goes, [-1])
  assert.equal(s.api.far(), 1)

  // Opening something new after going back replaces the old forward history.
  s.goes.length = 0
  s.root.dataset.deep = '3'; s.root.dataset.forth = '1'; s.api.trail()
  assert.deepEqual(s.pushes, [{ far: 1 }, { far: 2 }, { far: 2 }, { far: 3 }])
  assert.deepEqual(s.goes, [])
})
