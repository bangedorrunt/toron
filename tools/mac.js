// Uses toron.app on a Mac as you would: opens it, gives it a project whose captain is a script, presses the
// thread, types, and quits. What it says comes from the screen, read back with the Mac's own eyes for text.
//
//     osascript -l JavaScript tools/mac.js path/to/toron.app DIR     a picture of each stop goes to DIR
ObjC.import('AppKit'); ObjC.import('Vision'); ObjC.import('CoreGraphics')
const me = Application.currentApplication(); me.includeStandardAdditions = true
const sh = (line, ...a) => me.doShellScript(line.replace(/\$(\d)/g, (_, n) => `'${String(a[n - 1]).replace(/'/g, `'\\''`)}'`))
const run_ = (...a) => { try { return sh(...a) } catch { return null } }
const until = (f, s) => { for (let i = 0; i < s * 4; i++) { const x = f(); if (x) return x; delay(0.25) } return null }

function run([app, out]) {
  const said = [], bad = [], home = sh('echo ~'), work = sh('mktemp -d')
  const need = (what, ok, more = '') => { said.push(`${ok ? 'ok  ' : 'BAD '} ${what}${ok ? '' : ' ' + more}`); if (!ok) bad.push(what) }
  const ask = (path, body) => run_(`read port key < $1/.toron/door; curl -fs -m 20 -H "Authorization: Bearer $key" ${body ? '--data-binary $3' : ''} "http://localhost:$port/"$2`, home, path, body ? JSON.stringify(body) : '')
  // read fails at the end of a file without a newline, and the door has none
  const up = () => ask('ready') !== null
  let n = 0, words = []
  // All words on the screen, each with its middle.
  const look = name => {
    const file = `${out}/${++n}-${name}.png`
    sh('screencapture -x $1', file)
    const req = $.VNRecognizeTextRequest.alloc.init
    $.VNImageRequestHandler.alloc.initWithURLOptions($.NSURL.fileURLWithPath(file), $()).performRequestsError($([req]), null)
    const { width, height } = $.NSScreen.mainScreen.frame.size, all = req.results
    words = []
    for (let i = 0; i < all.count; i++) { const o = all.objectAtIndex(i), b = o.boundingBox; words.push([o.topCandidates(1).objectAtIndex(0).string.js, (b.origin.x + b.size.width / 2) * width, (1 - b.origin.y - b.size.height / 2) * height]) }
    return words
  }
  const find = text => words.find(w => w[0].includes(text))
  const sees = (name, ...texts) => { until(() => { look(name); n--; return texts.every(find) }, 15); n++; for (const t of texts) need(`${name}: "${t}" is on the screen`, find(t), words.map(w => w[0]).join(' | ')) }
  const press = text => {
    const w = find(text); if (!w) return
    for (const kind of [$.kCGEventMouseMoved, $.kCGEventLeftMouseDown, $.kCGEventLeftMouseUp]) { $.CGEventPost($.kCGHIDEventTap, $.CGEventCreateMouseEvent(null, kind, { x: w[1], y: w[2] }, $.kCGMouseButtonLeft)); delay(0.1) }
  }
  const events = Application('System Events')

  sh(`mkdir -p $1/lantern; git config --global user.name >/dev/null || git config --global user.name you; git config --global user.email >/dev/null || git config --global user.email you@localhost`, work)
  sh('printf %s $1 > $2; chmod +x $2', `#!/bin/sh
b=${work}/brief; t=${app}/Contents/MacOS/toron; $t turn start > $b 2>&1
while true; do
  n=$(grep -o '^Ask [0-9]*, question for you' $b | tail -1 | grep -o '[0-9]*')
  test -z "$n" || $t call answer '{"ask":'$n',"ok":true,"text":"Lamp **'$n'** is lit."}'
  $t turn rest > $b 2>&1; sleep 1
done
`, work + '/lamp')

  sh('open $1', app)
  need('toron is up by itself', until(up, 30))
  need('the app is there', run_('pgrep -x toron-app'))
  sees('empty', 'toron', 'What should we work on?', 'From GitHub')
  const bar = (() => { try { return events.processes.byName('toron-app').menuBars[0].menuBarItems.name() } catch (e) { return [String(e)] } })()
  need('it has a menu bar', ['Edit', 'View', 'Window'].every(x => bar.includes(x)), bar.join(', '))

  need('a project', ask('wish', { Folder: { path: work + '/lantern', begin: true } }) !== null)
  const up1 = until(() => ask('p/1/tell', { Lead: { seat: null, post: { name: 'ada', model: `sh:${work}/lamp`, words: '', crew: '', most: 0, panes: 'none', stand: '', crew_stand: '', first: false } } }) !== null, 20)
  need('a captain', up1)
  need('a wish', ask('p/1/tell', { Ask: { by: 0, epoch: 0, parent: null, to: 1, kind: { Reply: { choices: [] } }, text: 'Light the first lamp', after: [], plan: false } }) !== null)
  sees('sidebar', 'lantern', 'ada', 'Light the first lamp')
  press('Light the first lamp')
  sees('thread', 'is lit')
  press('Say something to ada'); delay(0.5)
  events.keystroke('And the second one'); delay(0.5); events.keyCode(36)
  need('what was typed is sent and answered', until(() => { look('typed'); n--; return find('And the second one') && words.filter(w => w[0].includes('is lit')).length > 1 }, 20), words.map(w => w[0]).join(' | ')); n++

  run_('osascript -e $1', 'tell application "toron" to quit')
  need('it quits', until(() => run_('pgrep -x toron-app') === null, 10), run_('ps -axo pid,ppid,etime,stat,command | grep [t]oron'))
  need('and ends the toron it started', until(() => !up(), 10))
  run_('cd $2 && $1/Contents/MacOS/toron down', app, work + '/lantern')
  if (bad.length) throw new Error('\n' + said.join('\n'))
  return said.join('\n')
}
