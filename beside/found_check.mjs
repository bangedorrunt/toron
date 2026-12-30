// Judge for find in changes: JavaScript's own RegExp over the same cases as app.found_at.
// usage: node beside/found_check.mjs CASES.jsonl OUT.jsonl
import fs from 'node:fs'
const [input, output] = process.argv.slice(2)
const word = '(?:[])'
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
  const body = c.word ? `(?<![\\p{L}\\p{N}_])(?:${pat})(?![\\p{L}\\p{N}_])` : pat
  try {
    const re = new RegExp(body, flags)
    const spans = []
    let m
    while ((m = re.exec(c.text)) !== null) {
      if (m[0].length === 0) { re.lastIndex += 1; continue }
      const from = Buffer.byteLength(c.text.slice(0, m.index), 'utf8')
      spans.push([from, from + Buffer.byteLength(m[0], 'utf8')])
    }
    lines.push(JSON.stringify({ spans }))
  } catch {
    lines.push(JSON.stringify({ spans: null }))
  }
}
fs.writeFileSync(output, lines.join('\n') + '\n')
