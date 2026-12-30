// Judge for find in changes: JavaScript's own RegExp over the same cases as app.found_at.
// usage: node beside/found_check.mjs CASES.jsonl OUT.jsonl
import fs from 'node:fs'
const [input, output] = process.argv.slice(2)
const wordChar = /[A-Za-z0-9_]/u
const lines = []
for (const line of fs.readFileSync(input, 'utf8').split('\n')) {
  if (!line) continue
  const c = JSON.parse(line)
  const pat = c.pattern ? c.pat : c.pat.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
  // The grammar both readers accept: no look-around, no back references.
  if (/\(\?[=!<]/.test(pat) || /\\[1-9]/.test(pat)) {
    lines.push(JSON.stringify({ spans: null }))
    continue
  }
  const flags = (c.exact ? '' : 'i') + 'gu'
  try {
    const re = new RegExp(pat, flags)
    const spans = []
    let m
    while ((m = re.exec(c.text)) !== null) {
      if (m[0].length === 0) {
        const c0 = c.text.charCodeAt(m.index)
        re.lastIndex = m.index + (c0 >= 0xd800 && c0 <= 0xdbff ? 2 : 1)
        continue
      }
      const from = Buffer.byteLength(c.text.slice(0, m.index), 'utf8')
      const to = from + Buffer.byteLength(m[0], 'utf8')
      if (c.word) {
        const before = [...c.text.slice(0, m.index)]
        const after = [...c.text.slice(m.index + m[0].length)]
        const prev = before[before.length - 1]
        const next = after[0]
        if ((prev && wordChar.test(prev)) || (next && wordChar.test(next))) continue
      }
      spans.push([from, to])
    }
    lines.push(JSON.stringify({ spans }))
  } catch {
    lines.push(JSON.stringify({ spans: null }))
  }
}
fs.writeFileSync(output, lines.join('\n') + '\n')
