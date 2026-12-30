// Judge for find in changes: t3code's own searchDocument from @pierre/diffs, as plain JavaScript.
// usage: node beside/found_check.mjs T3CODE CASES.jsonl OUT.jsonl
import fs from 'node:fs'
import path from 'node:path'
import { pathToFileURL } from 'node:url'

const [t3, input, output] = process.argv.slice(2)
const pnpm = path.join(t3, 'node_modules', '.pnpm')
const pkg = fs.readdirSync(pnpm).find(name => name.startsWith('@pierre+diffs@'))
if (!pkg) throw new Error('@pierre/diffs is not installed in ' + t3)
const searchFile = path.join(pnpm, pkg, 'node_modules', '@pierre', 'diffs', 'dist', 'search', 'index.js')
const { searchDocument } = await import(pathToFileURL(searchFile).href)

function document_of(text) {
  const lines = text.split('\n'), starts = []
  let at = 0
  for (const line of lines) { starts.push(at); at += line.length + 1 }
  return {
    lineCount: lines.length,
    getLineText: i => lines[i],
    getLineStartOffset: i => starts[i],
    textLength: text.length,
    charAt: o => (o < 0 || o >= text.length ? '' : text[o]),
  }
}
const isHigh = c => c >= 0xd800 && c <= 0xdbff
const isLow = c => c >= 0xdc00 && c <= 0xdfff

const lines = []
for (const line of fs.readFileSync(input, 'utf8').split('\n')) {
  if (!line) continue
  const c = JSON.parse(line)
  const doc = document_of(c.text)
  // t3code searches UTF-16 code units without `u`: `.` and negated classes can match half of a 🙂,
  // or fail to match across both halves where ours sees one whole letter.
  const half = /[\u{10000}-\u{10FFFF}]/u.test(c.text)
  let refused = false
  if (c.pattern) {
    try { new RegExp(c.pat, 'gm') } catch { refused = true }
  }
  const ranges = refused ? [] : searchDocument(doc, { text: c.pat, regex: c.pattern, wholeWord: c.word, caseSensitive: c.exact })
  const spans = ranges.map(([a, b]) => [Buffer.byteLength(c.text.slice(0, a), 'utf8'), Buffer.byteLength(c.text.slice(0, b), 'utf8')])
  lines.push(JSON.stringify({ spans, half, refused }))
}
fs.writeFileSync(output, lines.join('\n') + '\n')
