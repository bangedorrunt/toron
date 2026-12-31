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
