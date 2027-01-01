import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'

const source = fs.readFileSync(new URL('../app.js', import.meta.url), 'utf8')
const { named } = await new Function(`return (async () => {\n${source.replace(/^import .*$/gm, '').replace(/^export /gm, '')}\nreturn { named }\n})()`)()

// t3code keybindingMatching.test.ts: US Mac Option+Shift glyphs on their own letter keys.
const usMacOptionShiftGlyphs = 'ÅıÇÎ´Ï˝ÓˆÔ\uf8ffÒÂ˜Ø∏Œ‰Íˇ¨◊„˛Á¸'

test('a US Mac Option+Shift glyph on its own letter key is that letter', () => {
  ;[...usMacOptionShiftGlyphs].forEach((glyph, index) => {
    const letter = String.fromCharCode(97 + index)
    const code = `Key${letter.toUpperCase()}`
    assert.equal(
      named({ key: glyph, code, metaKey: true, altKey: true, shiftKey: true }),
      `mod+alt+shift+${letter}`,
    )
  })
})

test('a glyph typed on another key or without Option stays its character', () => {
  assert.equal(named({ key: 'Å', code: 'KeyQ', metaKey: true, altKey: true, shiftKey: true }), 'mod+alt+shift+å')
  assert.equal(named({ key: 'Å', code: 'KeyA', metaKey: true, shiftKey: true }), 'mod+shift+å')
})

test('mod is meta or ctrl, and a symbol on a letter key stays the symbol', () => {
  assert.equal(named({ key: ',', code: 'KeyW', metaKey: true }), 'mod+,')
  assert.equal(named({ key: 's', code: 'KeyS', ctrlKey: true }), 'mod+s')
  assert.equal(named({ key: '8', code: 'Digit8', metaKey: true, shiftKey: true }), 'mod+shift+8')
})

test('an unshifted US Mac Option glyph on its own letter key is that letter, only with mod', () => {
  assert.equal(named({ key: '∫', code: 'KeyB', metaKey: true, altKey: true }), 'mod+alt+b')
  assert.equal(named({ key: '∂', code: 'KeyD', ctrlKey: true, altKey: true }), 'mod+alt+d')
  assert.equal(named({ key: 'ø', code: 'KeyO', metaKey: true, altKey: true }), 'mod+alt+o')
  assert.equal(named({ key: 'Å', code: 'KeyA', altKey: true, shiftKey: true }), 'alt+shift+a')
  assert.equal(named({ key: '∫', code: 'KeyB', altKey: true }), 'alt+b')
})

test('punctuation on another layout\'s letter key reaches the physical letter', () => {
  assert.equal(named({ key: "'", code: 'KeyW', ctrlKey: true }), 'mod+w')
  assert.equal(named({ key: ',', code: 'KeyW', metaKey: true }), 'mod+,')
})
