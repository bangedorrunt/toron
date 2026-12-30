// Uses toron.app on a Mac as you would: opens it, gives it a project whose captain is a script, presses the
// thread, types, and quits. What it says comes from the screen, read back with the Mac's own eyes for text.
//
//     osascript -l JavaScript tools/mac.js path/to/toron.app DIR     a picture of each stop goes to DIR
ObjC.import('AppKit'); ObjC.import('Vision'); ObjC.import('CoreGraphics')
const me = Application.currentApplication(); me.includeStandardAdditions = true
const sh = (line, ...a) => me.doShellScript(line.replace(/\$(\d)/g, (_, n) => `'${String(a[n - 1]).replace(/'/g, `'\\''`)}'`))
const run_ = (...a) => { try { return sh(...a) } catch { return null } }
const until = (f, s) => { const end = Date.now() + s * 1000; do { const x = f(); if (x) return x; delay(0.25) } while (Date.now() < end); return null }

function run([app, out]) {
  const bad = [], work = sh('mktemp -d'), hands = `${work}/hands`
  const need = (what, ok, more = '') => { console.log(`${ok ? 'ok  ' : 'BAD '} ${what}${ok ? '' : ' ' + more}`); if (!ok) { bad.push(what); console.log(run_('ps -axo pid,ppid,etime,stat,%cpu,command | grep [t]oron; for p in $(pgrep toron); do sample $p 1 2>/dev/null | sed -n "/Call graph/,/Total number/p" | head -60; done; true')) } }
  const ask = (path, body) => run_(`read port key < $1/house/.toron/door; curl -fs -m 5 -H "Authorization: Bearer $key" ${body ? '--data-binary $3' : ''} "http://localhost:$port/"$2`, work, path, body ? JSON.stringify(body) : '')
  // read fails at the end of a file without a newline, and the door has none
  const up = () => ask('ready') !== null
  let n = 0, words = []
  // All words on the screen, each with its middle and how wide it is.
  const look = name => {
    const file = `${out}/${++n}-${name}.png`
    sh('screencapture -x $1', file)
    const req = $.VNRecognizeTextRequest.alloc.init
    $.VNImageRequestHandler.alloc.initWithURLOptions($.NSURL.fileURLWithPath(file), $()).performRequestsError($([req]), null)
    const { width, height } = $.NSScreen.mainScreen.frame.size, all = req.results
    words = []
    for (let i = 0; i < all.count; i++) { const o = all.objectAtIndex(i), b = o.boundingBox; words.push([o.topCandidates(1).objectAtIndex(0).string.js, (b.origin.x + b.size.width / 2) * width, (1 - b.origin.y - b.size.height / 2) * height, b.size.width * width]) }
    return words
  }
  const find = text => words.find(w => w[0].includes(text))
  const sees = (name, ...texts) => { until(() => { look(name); n--; return texts.every(find) }, 15); n++; for (const t of texts) need(`${name}: "${t}" is on the screen`, find(t), words.map(w => w[0]).join(' | ')) }
  const hand = (kind, x, y) => { $.CGEventPost($.kCGHIDEventTap, $.CGEventCreateMouseEvent(null, kind, { x, y }, $.kCGMouseButtonLeft)); delay(0.1) }
  const press = text => { const w = find(text); if (w) for (const kind of [$.kCGEventMouseMoved, $.kCGEventLeftMouseDown, $.kCGEventLeftMouseUp]) hand(kind, w[1], w[2]) }
  // When a press does not show what it should: the hands, a small picture as base64, and a second press.
  const shot = what => {
    const png = `${out}/${++n}-${what}.png`, jpg = `${out}/${n}.jpg`
    sh('screencapture -x $1', png)
    sh('sips -Z 900 -s format jpeg $1 --out $2 >/dev/null', png, jpg)
    console.log(`--- PICTURE ${what} START ---`)
    console.log(sh('base64 $1', jpg))
    console.log(`--- PICTURE ${what} END ---`)
  }
  const tells = what => {
    console.log(`--- HANDS ${what} ---`)
    console.log(run_('tail -30 $1', hands) ?? '')
    console.log('--- HANDS END ---')
    shot(what)
    press('lantern /')
    look(`${what}-again`)
    console.log(`second press: ${find('Rename') ? 'worked' : 'did not work'}`)
    return false
  }
  const events = Application('System Events'), mine = () => events.processes.byName('toron-app')

  // A home of its own, with Rex where Rex puts itself, and a project that toron 2.1.0 kept.
  const rex = work + '/house/Library/Application Support/com.superlogical.rex/RexServer/Versions/Current/Rex Server.app/Contents/MacOS'
  sh('mkdir -p $1/lantern $1/attic/.toron $1/private $2; printf "[user]\nname = you\nemail = you@localhost\n" > $1/house/.gitconfig; printf "#!/bin/sh\necho rex 9.9\n" > $2/rex; chmod +x $2/rex; cp $3 $1/attic/.toron/log; echo "*" > $1/attic/.toron/.gitignore', work, rex, sh('pwd') + '/trials/toron-2.1.0.log')
  sh('printf %s $1 > $2; chmod +x $2', `#!/bin/sh
b=${work}/brief; t=${app}/Contents/MacOS/toron; $t turn start > $b 2>&1
while true; do
  n=$(grep -o '^Ask [0-9]*, question for you' $b | tail -1 | grep -o '[0-9]*')
  test -z "$n" || $t call answer '{"ask":'$n',"ok":true,"text":"Lamp **'$n'** is lit."}'
  $t turn rest > $b 2>&1; sleep 1
done
`, work + '/lamp')

  // By where it is, since its name may lead elsewhere; where nothing answers, that is said and not waited for.
  const quits = () => run_('perl -e $1 osascript -e $2 2>&1', 'alarm 20; exec @ARGV', `tell application "${app}" to quit`)

  // Opened from a shell in some pane, whose words are not for toron.
  const opens = () => sh('REX_BLOCK=block:7 PATH=$2/private:$PATH open --env HOME=$2/house --env TORON_HANDS=$2/hands $1', app, work)
  opens()
  need('toron is up by itself', until(up, 30))
  need('the app is there', run_('pgrep -x toron-app'))
  sees('empty', 'toron', 'What should we work on?', 'From GitHub')
  const its = run_('ps eww -o command= -p $(pgrep -f "toron app" | head -1)') ?? ''
  need('toron is started as from the Finder', its.includes('SHELL=') && !its.includes('REX_BLOCK') && !its.includes('/private:'), its)
  need('and finds Rex', until(() => ask('wish', 'Have')?.includes('"rex"'), 20), its)
  sh('rm $1/rex', rex)
  const bar = (() => { try { return mine().menuBars[0].menuBarItems.name() } catch (e) { return [String(e)] } })()
  need('it has a menu bar', ['Edit', 'View', 'Window'].every(x => bar.includes(x)), bar.join(', '))

  // The three buttons of the window, against its corner: they stand in the sidebar, left of the name.
  const place = (() => { try { const w = mine().windows[0], [x, y] = w.position(); return w.buttons().slice(0, 3).map(b => { const [bx, by] = b.position(), [bw, bh] = b.size(); return [bx + bw / 2 - x, by + bh / 2 - y] }) } catch (e) { return [[String(e)]] } })()
  need('its buttons stand by the name', place.length === 3 && place.every(([x, y]) => x > 14 && x < 84 && y > 18 && y < 36), JSON.stringify(place))

  need('a project', ask('wish', { Folder: { path: work + '/lantern', begin: true } }) !== null)
  const up1 = until(() => ask('p/1/tell', { Lead: { seat: null, post: { name: 'ada', model: `sh:${work}/lamp`, words: '', crew: [], panes: 'none', stand: '', first: false } } }) !== null, 20)
  need('a captain', up1)
  need('a wish', ask('p/1/tell', { Ask: { by: 0, epoch: 0, parent: null, to: 1, kind: { Reply: { choices: [] } }, text: 'Light the first lamp', after: [], plan: false } }) !== null)
  need('a project of an older toron', ask('wish', { Folder: { path: work + '/attic', begin: true } }) !== null)
  sees('sidebar', 'lantern', 'ada', 'Light the first lamp', 'Add an option')
  need('nobody is told of other versions', !find('different versions'), words.map(w => w[0]).join(' | '))
  press('Light the first lamp')
  sees('thread', 'is lit')
  // Look for the lost press on purpose, twenty times in the same moment.
  let lost = 0
  for (let i = 0; i < 20; i++) {
    look('mark')
    const one = find('is lit')
    if (one) {
      const [, x, y, w] = one
      hand($.kCGEventMouseMoved, x - w / 2 - 4, y); hand($.kCGEventLeftMouseDown, x - w / 2 - 4, y); hand($.kCGEventLeftMouseDragged, x, y); hand($.kCGEventLeftMouseDragged, x + w / 2 + 30, y); hand($.kCGEventLeftMouseUp, x + w / 2 + 30, y)
    }
    events.keystroke('c', { using: 'command down' }); delay(0.5)
    press('lantern /')
    until(() => { look('title'); n--; return find('Rename') }, 15); n++
    if (!find('Rename')) {
      lost++
      console.log(`BAD title round ${i + 1}: no Rename`)
      tells(`title-${i + 1}`)
    }
    events.keyCode(53); delay(0.5)
  }
  console.log(`lost press sum: ${lost} of 20`)
  const said = find('is lit')
  if (said) {
    const [, x, y, w] = said
    hand($.kCGEventMouseMoved, x - w / 2 - 4, y); hand($.kCGEventLeftMouseDown, x - w / 2 - 4, y); hand($.kCGEventLeftMouseDragged, x, y); hand($.kCGEventLeftMouseDragged, x + w / 2 + 30, y); hand($.kCGEventLeftMouseUp, x + w / 2 + 30, y)
    events.keystroke('c', { using: 'command down' }); delay(0.5)
    need('its words are marked and copied', /^Lamp \d is lit\.$/.test(run_('pbpaste')), run_('pbpaste'))
  }
  press('lantern /')
  until(() => { look('title'); n--; return find('Rename') }, 15); n++
  need('title', find('Rename') ? true : tells('title'), words.map(w => w[0]).join(' | '))
  events.keyCode(53); delay(0.5)
  press('What next'); delay(0.5)
  events.keystroke('And the second one'); delay(0.5); events.keyCode(36)
  need('what was typed is sent and answered', until(() => { look('typed'); n--; return find('And the second one') && words.filter(w => w[0].includes('is lit')).length > 1 }, 20), words.map(w => w[0]).join(' | ')); n++

  quits()
  need('it quits', until(() => run_('pgrep -x toron-app') === null, 10), run_('ps -axo pid,ppid,etime,stat,command | grep [t]oron'))
  need('and ends the toron it started', until(() => !up(), 10))
  opens()
  sees('again', 'lantern', 'Light the first lamp')
  need('still nobody is told of other versions', !find('different versions'), words.map(w => w[0]).join(' | '))
  quits()
  for (const p of ['lantern', 'attic']) run_('cd $2 && $1/Contents/MacOS/toron down', app, `${work}/${p}`)
  if (bad.length) throw new Error(`${bad.length} did not work`)
}
