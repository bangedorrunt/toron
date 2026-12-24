#!/usr/bin/env python3
"""Plants one bug at a time in a copy of the rules and expects the tests to fail.

usage: mutants.py [only-name-substring]
"""
import concurrent.futures as cf, os, shutil, subprocess, sys, tempfile

os.environ["PATH"] = f"{os.path.expanduser('~')}/.blood/bin:{os.environ['PATH']}"
HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
W = "core/world.blood"
R = "core/routines.blood"
F = "flow/run.blood"
C = "core/recipes.blood"
CU = "core/cues.blood"
# What has to notice a bug there; all of core, where nothing is said.
TESTS = {R: ["core.a routine may have a captain of its own, on a model of its own, who leaves with it", "core.a routine asks when its time has come, one at a time, and no time twice", "core.worlds where something comes back", "core.worlds with strangers at the door", "core.a stranger's words come to you first, and go on as you saw them"], CU: ["core.a stranger's words come to you first, and go on as you saw them", "core.what is forgotten of GitHub does not come again", "core.worlds with strangers at the door"], F: ["flow/", "core.worlds where a workflow runs"], C: ["core.worlds where a workflow runs", "core.a workflow is a thread: its steps are asks and scripts, and its schedule starts it"]}
BUGS = [
    ("parent ready over an open child", W, "&& !w.has_open_child(a) && !w.in_flight(a) && w.may_start(a)", "&& !w.in_flight(a) && w.may_start(a)"),
    ("work ready while with the tree", W, "&& !w.has_open_child(a) && !w.in_flight(a) && w.may_start(a)", "&& !w.has_open_child(a) && w.may_start(a)"),
    ("order ignored", W, "    for b in w.asks[a].after {\n        if w.open(b) { return false }\n    }\n", ""),
    ("order on a later sibling", W, "if b >= w.asks.len() || w.asks[b].parent != parent { return .Some(.BadOrder) }", "if b >= w.asks.len() { return .Some(.BadOrder) }"),
    ("told work kept after a red", W, "priv fn World.red(mut w: World, a: u64) {\n    w.news(a)", "priv fn World.red(mut w: World, a: u64) {"),
    ("children outlive their parent", W, "    w.end_below(a)\n}\n\n/// Ends", "}\n\n/// Ends"),
    ("answer over open work", W, "if w.open_work_below(ask) { return .Some(.OpenWork) }", ""),
    ("send over open work", W, "if w.open_work_below(a) { return .Some(.OpenWork) }", ""),
    ("ask under work with the tree", W, "|| w.in_flight(p) { return .Some(.NotNow) }", "{ return .Some(.NotNow) }"),
    ("two programs for one work", W, "if w.in_flight(a) || !w.may_start(a) { return .Some(.NotNow) }", "if !w.may_start(a) { return .Some(.NotNow) }"),
    ("replaced seat still owes", W, "                w.vacate(s)\n", ""),
    ("replaced seat's program stays", W, "&& w.owner(p) is .None { w.pull(p, .Back) }", "&& false { w.pull(p, .Back) }"),
    ("replaced seat still speaks", W, "if w.seats[seat].at is .Gone || w.seats[seat].epoch != epoch", "if w.seats[seat].epoch != epoch"),
    ("landing closes every work", W, "if done.contains(a) { w.finish", "if true { w.finish"),
    ("dropped work keeps its program", W, "|| w.all_open(w.programs[p].asks) { continue }", "|| true { continue }"),
    ("lands before its review", W, "for a in w.programs[p].asks { held = held || w.has_open_child(a) }", ""),
    ("a question about a question", W, "if !(w.asks[a].kind is .Work { .. }) && w.asks[a].parent is .Some(_) {", "if false {"),
    ("the captain is asked for ever", W, "w.asks[n].to = .Some(line[at])", "w.asks[n].to = .Some(line[0])"),
    ("idle over a duty", W, "if !w.hand(seat) { w.seats[seat].at = .Idle }", "w.seats[seat].at = .Idle"),
    ("rings a busy seat", W, "seat != YOU && (w.seats[seat].at is .Off | .Idle)", "seat != YOU && (w.seats[seat].at is .Off | .Idle | .Busy)"),
    ("rings for nothing", W, "&& !w.duties(seat).is_empty()\n}", "\n}"),
    ("late takes it from you", W, "if w.asks[ask].to is .None | .Some(YOU) ||", "if w.asks[ask].to is .None ||"),
    ("questions fall to the pool", W, "            _ => .Some(w.up(a))\n", "            _ => .None\n"),
    ("words close work", W, ".Work { .. } => return .Some(.NeedsLanding)", ".Work { .. } => w.finish(ask, .Paid(text.clone()))"),
    ("dropping loses the rest of its program", W, "for a in w.programs[p].asks.clone() { if w.open(a) { w.news(a) } }", ""),
    ("a pull leaves its group open", W, "if w.programs[p].stage is .Gating { w.ungate() }", ""),
    ("an idle seat is never rung", W, "(w.seats[seat].at is .Off | .Idle) && !w", "(w.seats[seat].at is .Off) && !w"),
    ("a turn starts without its news", W, "w.seats[seat].at = .Busy\n            w.seats[seat].ear = false\n            let _ = w.hand(seat)", "w.seats[seat].at = .Busy\n            w.seats[seat].ear = false"),
    ("a tool call brings no news", W, "            if !(w.seats[seat].at is .Busy) { return .Some(.NotNow) }\n            let _ = w.hand(seat)\n", "            if !(w.seats[seat].at is .Busy) { return .Some(.NotNow) }\n"),
    ("a lifted cap forgets the news", W, "            w.seats[seat].at = .Off\n            for a in w.duties(seat) { w.asks[a].told = false }\n        }\n        .Release", "            w.seats[seat].at = .Capped\n        }\n        .Release"),
    ("released with the tree still at it", W, "!(w.asks[a].kind is .Work { .. }) || w.in_flight(a) { continue }", "!(w.asks[a].kind is .Work { .. }) { continue }"),
    ("a refused take keeps half", W, "if !(w.asks[a].to is .None) || !w.ready(a) || !w.suits(seat, a) { return .Some(.NotNow) }\n            }\n            for a in asks {\n                w.asks[a].to", "if !(w.asks[a].to is .None) || !w.ready(a) || !w.suits(seat, a) { return .Some(.NotNow) }\n                w.asks[a].to"),
    ("a new process keeps the old number", W, "if w.listens(seat) { w.seats[seat].ear = false }", "if w.seats[seat].at is .Idle { w.seats[seat].ear = false }"),
    ("a line outlives its session", W, "{ w.seats[seat].at = .Off }\n            w.seats[seat].ear = false\n", "{ w.seats[seat].at = .Off }\n"),
    ("up skips a rung", W, "if w.asks[a].to == .Some(line[i]) { return line[i + 1] }", "if w.asks[a].to == .Some(line[i]) { return YOU }"),
    ("a seat's programs land in any order", W, "&& w.owner(q) == w.owner(p) { return true }", "&& false { return true }"),
    ("what builds on a returned program lands", W, "        w.pull(q, .Back)\n        w.programs[q].why", "        w.programs[q].why"),
    ("a returned program is not told", W, "        for a in w.programs[q].asks.clone() { w.news(a) }\n        return", "        return"),
    ("others being quicker counts as a failure", W, "{ if moved { w.news(a) } else { w.red(a) } }", "{ w.red(a) }"),
    ("a halt outlives its cause", W, "            w.halt = \"\"\n            let group", "            let group"),
    ("sessions lost long ago count, answers aside", W, "            w.did(by)\n        }\n        .Drop", "        }\n        .Drop"),
    ("sessions lost long ago count, sending aside", W, "            w.did(by)\n            for a in asks", "            for a in asks"),
    ("what waits while other work gets done is given up on", W, "    for a in w.duties(seat) { w.asks[a].nudges = 0 }\n", ""),
    ("sessions lost long ago count, turns aside", W, "            w.seats[seat].crashes = 0\n            if !w.hand", "            if !w.hand"),
    ("sessions lost never count", W, "w.seats[seat].crashes += 1", "w.seats[seat].crashes = 0"),
    ("a neighbour is given work", W, "            if to is .Some(s) && w.seats[s].role is .Neighbour && !(kind is .Reply { .. }) { return .Some(.Elsewhere) }\n", ""),
    ("a neighbour reviews", W, "w.seats[s].at is .Gone || w.seats[s].role is .Neighbour { continue }", "w.seats[s].at is .Gone { continue }"),
    ("a time comes twice", R, "slot < r.next || ", ""),
    ("a time that has come stays due", R, "    w.routines[id].next = next\n", ""),
    ("the next one does not wait for the one before", R, "} else if w.at_it(id) { .Busy }", "}"),
    ("what was missed is made up for unasked", R, "if late && !r.late { .Missed } else if", "if"),
    ("a day holds more than you want", R, "r.most > 0 && day >= r.most", "false"),
    ("a routine at rest starts", R, "r.gone || !r.on || ", "r.gone || "),
    ("each time forgets the one before", R, "if r.same && ", "if false && "),
    ("a plan is not waited for again", R, "held: r.plan", "held: false"),
    ("its captain stays when it goes", R, "    if r.own && !(w.seats[r.to].at is .Gone) { let _ = w.step(.Retire(r.to)) }\n", ""),
    ("a plan holds nobody", W, "    if w.asks[a].kind is .Work { .. } && w.asks[w.root(a)].held { return false }\n", ""),
    ("a plan is shown before it is done", W, "    w.asks[a].held && w.open(a) && still && w.open_work_below(a)", "    w.asks[a].held && w.open(a) && still"),
    ("your word on it does not start a plan", W, "            w.asks[ask].held = false\n", ""),
    ("what you said meanwhile is lost", W, "|| w.asks[i].yours || w.open_work_below(i)", "|| w.open_work_below(i)"),
    ("the answer to it goes to the captain", W, "    if w.asks[a].yours { return .Some(YOU) }\n", ""),
    ("lands before your look", W, "else if by != YOU && w.for_you(n) { w.review(n, .Some(YOU)) }", ""),
    ("a reviewer's yes skips your look", W, "else if by != YOU && w.for_you(program) { w.review(program, .Some(YOU)) }", ""),
    ("a limit with a stand-in still waits", W, "            if own && one.runs != one.stand { w.seats[seat].stood = true }\n", ""),
    ("a stand-in nobody named", W, "if s.stand != \"\" && (s.stood || w.shut(s.model))", "if s.stood || w.shut(s.model)"),
    ("a stand-in stays after the limit", W, "            w.seats[seat].stood = false\n", ""),
    ("a step begins before those it waits for", F, "s.after.all({ b => r.ended(b) })", "true"),
    ("a step is tried for ever", F, "if nth - r.past[i] < s.tries {", "if true {"),
    ("a try number is given twice", F, "r.past[i] = match r.at[i] { .Stuck { nth, .. } => nth, .Rests { nth, .. } => nth, _ => return false }", "if !(r.at[i] is .Stuck { .. } | .Rests { .. }) { return false }"),
    ("what an old try says counts", F, "!(r.at[i] is .On { nth: n, .. } && n == nth)", "!(r.at[i] is .On { .. })"),
    ("a word that ends it all does not", F, "    if r.recipe.steps[i].stop.any({ w => same(w, said) }) { r.over = .Some(.Held { at: i }) }\n", ""),
    ("the next wait is as long as the first", F, "ms = ms * 2", "ms = ms"),
    ("a signal is taken twice", F, "r.heard[k].used = true; ", ""),
    ("a signal said twice counts twice", F, "r.heard.any({ h => h.id == id && same(h.name, name) }) || ", ""),
    ("a step never takes too long", F, "r.recipe.steps[i].within > 0 && ", "false && "),
    ("a stranger starts an agent", CU, "else if e.ours { ran.ask", "else if true { ran.ask"),
    ("a stranger counts as one of ours", CU, "ours: e.ours }", "ours: true }"),
    ("anything you say to the question is a yes", CU, "        if !same(said, START_IT) { continue }\n", ""),
    ("what has happened comes twice", CU, " || r.seen.any({ s => s.key == e.key })", ""),
    ("strangers fill your list", CU, " || !e.ours && waiting >= WAITING", ""),
    ("what cannot be seen is passed on", CU, "        if !seen_by_eyes(n) { continue }\n", ""),
    ("the fence can be closed from inside", CU, "        if run >= long { long = run + 1 }\n", ""),
    ("what is forgotten comes again", CU, "        w.routines[id].since = r.seen[old].at + 1\n", ""),
    ("the question stays when its automation goes", R, "    for x in r.runs { if x.asked is .Some(q) && w.open(q) { w.dropped(q, \"the automation is no more\") } }\n", ""),
    ("a run that is over goes on", F, "    if r.over is .Some(_) { return false }\n    for i in", "    for i in"),
    ("a step that was let go is still asked for", C, "    for l in w.jobs[job].links.clone() { if w.open(l.ask) && !w.jobs[job].under_way(l) { w.dropped(l.ask, \"the workflow went on without it\") } }\n", ""),
    ("what a step came to is not told to its run", C, "if l.ask == a && w.jobs[j].run.came(l.step, l.nth, ok, said) { w.swept(j) }", "if false { w.swept(j) }"),
    ("anybody says what an asked step came to", C, "|| !(w.jobs[job].run.recipe.steps[step].does is .Code { .. }) ", ""),
    ("a run begins without what it needs", C, "flow.Run.of(flow.Recipe.of(w.recipes[id].text) ?? return .None, given) ?? return .None", "flow.Run.of(flow.Recipe { needs: [], ..flow.Recipe.of(w.recipes[id].text) ?? return .None }, given) ?? return .None"),
]

def run(bug):
    name, path, old, new = bug
    d = tempfile.mkdtemp(prefix="mut-")
    try:
        t = os.path.join(d, "blood")
        # The rules alone: they need nothing else, and the rest may be mid-edit.
        for part in ("flow", "core"): shutil.copytree(os.path.join(HERE, part), os.path.join(t, part))
        open(os.path.join(t, "workspace.blood"), "w").write('Workspace { members: ["flow", "core"] }\n')
        subprocess.run(["blood", "pkg", "lock"], cwd=t, capture_output=True)
        p = os.path.join(t, path)
        s = open(p).read()
        if s.count(old) != 1:
            return name, f"PLANT FAILED: found {s.count(old)} times"
        open(p, "w").write(s.replace(old, new))
        out = subprocess.run(["blood", "test", "--release", "--show-output", "--timeout", "100", *TESTS.get(path, ["core/"])], cwd=t, capture_output=True, text=True)
        text = out.stdout + out.stderr
        if "refused=0" not in text:
            return name, "PLANT DOES NOT COMPILE\n" + "\n".join(l for l in text.splitlines() if "refused" in l)[:300]
        if out.returncode == 0:
            return name, "SURVIVED"
        # A test that only took too long has caught nothing.
        broke = [l.split("BROKEN", 1)[1].strip(" :") for l in text.splitlines() if "BROKEN" in l]
        said = [l.split("assert failed in ")[1].split(":", 1)[1].split("#")[0] for l in text.splitlines() if "assert failed in " in l]
        return name, "caught: " + (broke + said)[0] if broke or said else "NOT CAUGHT, only " + text.splitlines()[-1]
    finally:
        shutil.rmtree(d, ignore_errors=True)

if __name__ == "__main__":
    want = sys.argv[1:]
    bugs = [b for b in BUGS if not want or any(w in b[0] for w in want)]
    bad = 0
    with cf.ThreadPoolExecutor(2) as ex:
        for name, res in ex.map(run, bugs):
            bad += not res.startswith("caught")
            print(f"{name:36} {res}", flush=True)
    print(f"{len(bugs) - bad}/{len(bugs)} caught")
    sys.exit(bad > 0)
