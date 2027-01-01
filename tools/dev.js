// Dev only: makes the served app.js by joining dev-swap.js into it, plus the small build stamp.
import fs from 'node:fs'
const [src, fragment, out, manifest, stamp] = process.argv.slice(2)
let text = fs.readFileSync(src, 'utf8')
const patches = [
  ['  const draw = () => {\n    due = false', '  const draw = () => {\n    due = false; if (ended) return'],
  ['  const page = {\n    draw,', "  const page = {\n    close() { if (ended) return false; const gone = !!e.page_close(app); ended = 'swapped'; return gone }, // dev swap frees the old wasm\n    draw,"],
  ['async function follow(app, tell, there, gone) {', '// Dev swap: one feed and one stream follower stay with the live wasm.\nlet app = null, root = null\nasync function follow(tell, there, gone) {'],
  ['function follows(app) {', 'function follows() {'], ['  let app\n  addEventListener(\'error\'', '  addEventListener(\'error\''],
  ['  const root = document.body.appendChild(document.createElement(\'div\'))', '  root = document.body.appendChild(document.createElement(\'div\'))'],
  ['  app.streams = follows(app)', '  app.streams = follows()'], ['  follow(app, tell, () => keeps', '  follow(tell, () => keeps'],
]
for (const [from, to] of patches) { const n = text.split(from).length - 1; if (n !== 1) throw new Error(`dev join: expected one ${JSON.stringify(from.slice(0, 40))}, found ${n}`); text = text.replace(from, to) }
if (!/\}\s*$/.test(text)) throw new Error('dev join: no end of page'); text = text.replace(/\}\s*$/, fs.readFileSync(fragment, 'utf8') + '}\n')
fs.writeFileSync(out, text)
if (manifest) { const m = fs.readFileSync('web/app.webmanifest', 'utf8'); if (!/}\s*$/.test(m)) throw new Error('dev join: no end of manifest'); fs.writeFileSync(manifest, m.replace(/}\s*$/, `, "dev_stamp": "${stamp}" }`)) }
