import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'

const source = fs.readFileSync(new URL('../app.js', import.meta.url), 'utf8')
const { caret } = new Function(source.split('// ---- the app')[0].replace(/^import .*$/gm, '').replace(/^export /gm, '') + '\nreturn { caret }')()

test('an empty field ends up behind what arrived', () => {
  assert.deepEqual(caret('', 'What you said', 0, 0, 'none'), [13, 13, 'none'])
})

test('a caret at the end before stays at the end after', () => {
  assert.deepEqual(caret('Please :diagrams ', 'Please Use the skill diagrams. ', 17, 17, 'forward'), [31, 31, 'forward'])
  assert.deepEqual(caret('', 'Changed it', 0, 0, 'backward'), [10, 10, 'backward'])
})

test('a caret in unchanged words before it stays, with its direction', () => {
  assert.deepEqual(caret('Hello world', 'Hello brave world', 5, 5, 'backward'), [5, 5, 'backward'])
  assert.deepEqual(caret('Hello world', 'Hello brave world', 2, 9, 'backward'), [2, 9, 'backward'])
})

test('when words behind a selection stay, it keeps its distance from the end', () => {
  assert.deepEqual(caret('Fix :diagrams then', 'Fix Use the skill diagrams. then', 13, 13, 'none'), [27, 27, 'none'])
  assert.deepEqual(caret('a b c', 'X Y a b c', 1, 3, 'forward'), [5, 7, 'forward'])
})

test('when nothing changed, the caller leaves the selection alone', () => {
  assert.deepEqual(caret('same', 'same', 1, 3, 'backward'), [1, 3, 'backward'])
})
