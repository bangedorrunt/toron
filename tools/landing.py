#!/usr/bin/env python3
"""Lands programs on a real repository, killing the tree and the daemon on the way, and then asks
git and the log whether they agree: main holds what was reported as landed, once, and nothing else.

    tools/landing.py path/to/toron [pieces of work] [seed]
"""
import json, os, random, shutil, signal, subprocess, sys, tempfile, time, urllib.error, urllib.request

toron, pieces, seed = os.path.abspath(sys.argv[1]), int((sys.argv + ["12"])[2]), int((sys.argv + ["", "1"])[3])
rnd, port = random.Random(seed), 7940 + seed % 50
top = tempfile.mkdtemp(prefix="toron-landing-")
repo = f"{top}/repo"
os.makedirs(f"{top}/bin"); os.makedirs(repo); os.symlink(toron, f"{top}/bin/toron")
def git(*a): return subprocess.run(["git", "-C", repo, *a], capture_output=True, text=True, check=True).stdout.strip()
git("init", "-qb", "main"); git("config", "user.name", "you"); git("config", "user.email", "you@localhost")
lines = [f"line {i} = empty" for i in range(pieces)]
open(f"{repo}/table.txt", "w").write("\n".join(lines) + "\n")
# The repository's own check: no line may say "broken".
# It also writes a file that git tracks, as a build writes its lock file.
open(f"{repo}/lock", "w").write("")
open(f"{repo}/.toron-check", "w").write("sleep 0.1; ! grep -n broken table.txt && cksum table.txt > lock\n")
git("add", "-A"); git("commit", "-qm", "start")

# A crew that does its work in one of three ways the first time, and right after it came back.
open(f"{top}/bin/crew", "w").write(r'''#!/usr/bin/env python3
import json, os, re, subprocess, sys
def toron(*a): return subprocess.run(["toron", *a], capture_output=True, text=True)
def tool(name, **args): return toron("call", name, json.dumps(args)).stdout
def table(): return tool("look", what=["table.txt"]).split("\n", 1)[1]
def fill(i, word):
    """Sets line i, whatever others join meanwhile, and settles what git could not: of two versions of
    a line, the one that changed."""
    def both(m): return "".join(a if b == was else b for a, was, b in zip(*(m[k].splitlines(True) for k in (1, 2, 3))))
    for _ in range(12):
        now, edits = table(), []
        for m in re.finditer(r"<<<<<<<[^\n]*\n(.*?)\|\|\|\|\|\|\|[^\n]*\n(.*?)=======\n(.*?)>>>>>>>[^\n]*\n", now, re.S): edits.append({"file": "table.txt", "find": m[0], "replace": both(m)})
        if not edits:
            line = re.search(rf"^line {i} = .*$", now, re.M)[0]
            if line != f"line {i} = {word}": edits = [{"file": "table.txt", "find": line, "replace": f"line {i} = {word}"}]
        said = tool("change", edits=edits, why=f"line {i}")
        if "JOINED" in said or ("GREEN" in said and "in between" not in said and not edits): return True
        if "RED" in said and not "git's marks" in said: return False
text = toron("turn", "start").stdout
while True:
    for n, i, how, rest in re.findall(r"^Ask (\d+), work for \w+: fill line (\d+), (\w+)\n((?:  .*\n)*)", text, re.M):
        if "did not finish it" in rest: how = "right"
        # Red never leaves the bench, so this one mends it at once.
        if how == "red" and fill(i, "broken"): sys.exit("a red change joined")
        fill(i, "half" if how == "short" else "full")
        tool("send", asks=[int(n)])
        # Nobody would ever get this one, unless the work is back already.
        tool("change", edits=[{"file": f"stray{i}", "replace": "x\n"}])
    r = toron("turn", "rest")
    if r.returncode: sys.exit()
    text = r.stdout
'''); os.chmod(f"{top}/bin/crew", 0o755)
# A captain that has part of it filled: it raises what is missing, is called when that has ended, and
# answers when nothing is missing any more. What it raised it knows from its brief alone.
open(f"{top}/bin/captain", "w").write(r'''#!/usr/bin/env python3
import json, re, subprocess, sys
def toron(*a): return subprocess.run(["toron", *a], capture_output=True, text=True)
text = toron("turn", "start").stdout
while True:
    for n, wanted, rest in re.findall(r"^Ask (\d+), question for you: have these filled: (.*)\n((?:  .*\n)*)", text, re.M):
        if "You lead" not in text: sys.exit("nobody told it that it leads")
        left = [w for w in wanted.split("; ") if f": fill line {w} ->" not in rest]
        if left: toron("call", "ask", json.dumps({"under": int(n), "asks": [{"kind": "work", "text": f"fill line {w}", "check": f"grep -qx 'line {w.split(',')[0]} = full' table.txt"} for w in left]}))
        else: toron("call", "answer", json.dumps({"ask": int(n), "text": "all filled"}))
    r = toron("turn", "rest")
    if r.returncode: sys.exit()
    text = r.stdout
'''); os.chmod(f"{top}/bin/captain", 0o755)
env = dict(os.environ, PATH=f"{top}/bin:" + os.environ["PATH"])

def up():
    p = subprocess.Popen([toron, "up", "--repo", repo, "--dir", f"{top}/house", "--port", str(port), "--panes", "none"], env=env, stderr=subprocess.PIPE, text=True)
    line = p.stderr.readline()
    if "key=" not in line: sys.exit(f"the daemon did not start: {line}{p.stderr.read()}")
    return p, line.split("key=")[1].strip()

def call(path, body=None):
    r = urllib.request.Request(f"http://localhost:{port}{path}", None if body is None else json.dumps(body).encode(), {"Authorization": f"Bearer {key}"})
    return urllib.request.urlopen(r, timeout=5).read().decode()
def world(): return json.loads(call("/world"))
def pids(what): return [int(p) for p in subprocess.run(["pgrep", "-f", what], capture_output=True, text=True).stdout.split()]
def mine(p):
    try: return f"TORON_PORT={port}\0" in open(f"/proc/{p}/environ").read()
    except OSError: return False

# Half of the time main is shared: somebody else pushes to it too.
shared, other, pushed = rnd.random() < 0.5, f"{top}/other", 0
if shared:
    subprocess.run(["git", "clone", "-q", "--bare", repo, f"{top}/origin"], check=True); git("remote", "add", "origin", f"{top}/origin"); git("config", "toron.push", "origin")
    subprocess.run(["git", "clone", "-q", f"{top}/origin", other], check=True)
def push():
    """Somebody else's commit, as they would make it."""
    global pushed
    do = lambda *a: subprocess.run(["git", "-C", other, "-c", "user.name=eve", "-c", "user.email=eve@localhost", *a], capture_output=True).returncode == 0
    open(f"{other}/theirs", "a").write(f"{pushed}\n"); do("add", "-A"); do("commit", "-qm", f"theirs {pushed}"); pushed += 1
    for _ in range(20):
        if do("pull", "-q", "--rebase") and do("push", "-q"): return
    sys.exit("nobody else could push any more")

daemon, key = up()
for c in range(3): call("/tell", {"Join": {"name": f"crew{c}", "role": "Crew", "model": f"sh:{top}/bin/crew"}})
hows = [rnd.choice(["right", "right", "red", "short"]) for _ in range(pieces)]
call("/tell", {"Join": {"name": "ada", "role": "Captain", "model": f"sh:{top}/bin/captain"}})
led = pieces // 2
call("/tell", {"Ask": {"by": 0, "epoch": 0, "parent": None, "to": 4, "kind": {"Reply": {"choices": []}}, "text": "have these filled: " + "; ".join(f"{i}, {how}" for i, how in enumerate(hows[:led])), "after": []}})
for i, how in list(enumerate(hows))[led:]:
    call("/tell", {"Ask": {"by": 0, "epoch": 0, "parent": None, "to": None, "kind": {"Work": {"check": f"grep -qx 'line {i} = full' table.txt", "review": False}}, "text": f"fill line {i}, {how}", "after": []}})
start, kills, wrong_mine = time.time(), {"tree": 0, "daemon": 0}, False
# For a while you have changes of your own in the way: nothing may land over them, or be lost.
at, words = start + (0.5 if os.environ.get("CALM") else 3 + rnd.random() * 5), "my own words\n"
yours, seen, climbed = None, False, 0
# Or you open a branch of your own and work there: nothing may land on it, and main goes on without you.
away = rnd.random() < 0.5
def open_branch(*a):
    while subprocess.run(["git", "-C", repo, "checkout", "-q", *a], capture_output=True).returncode: time.sleep(0.02)
while time.time() - start < 150:
    time.sleep(0.15)
    if away and yours is None and time.time() > at:
        open_branch("-b", "mine"); yours = False; own = git("rev-parse", "HEAD")
        open(f"{repo}/own", "w").write("mine\n"); git("add", "own"); git("commit", "-qm", "my own")
    if yours is None and time.time() > at: open(f"{repo}/table.txt", "w").write(words); yours = True
    if yours:
        seen = seen or bool(world().get("halt"))
        if open(f"{repo}/table.txt").read() != words: wrong_mine = True; break
        if time.time() > at + 4: git("checkout", "table.txt"); yours = False
    if shared and pushed < 6 and rnd.random() < 0.05: push()
    now = world()["asks"]
    for n, a in enumerate(now):
        if a["to"] == 0 and a["end"] == "Open": call("/tell", {"Answer": {"by": 0, "epoch": 0, "ask": n, "ok": True, "text": "try again"}}); climbed += 1
    if all(a["end"] != "Open" for a in now): break
    if not os.environ.get("CALM") and rnd.random() < 0.15 and time.time() - start < 40:
        tree = [p for p in pids("toron[^ ]* tree ") if mine(p)]
        if rnd.random() < 0.6 and tree: os.kill(rnd.choice(tree), signal.SIGKILL); kills["tree"] += 1
        else: daemon.kill(); daemon.wait(); kills["daemon"] += 1; daemon, key = up()
took = time.time() - start
if shared:
    push()
    # Whatever others did in between comes in within a minute.
    for _ in range(90):
        if git("rev-parse", "main") == subprocess.run(["git", "-C", f"{top}/origin", "rev-parse", "main"], capture_output=True, text=True).stdout.strip(): break
        time.sleep(1)
if away and yours is False:
    if git("log", "--format=%s", f"{own}..mine") != "my own": wrong_mine = True
    open_branch("main")
w, wrong = world(), ["your own changes were lost, or not alone on your branch"] if wrong_mine else []
if yours is False and not seen and not away: print("  (nothing was ready to land while your changes stood in the way)")
if w.get("halt"): wrong.append(f"landing is said to stand still: {w['halt']}")
work = [(n, a) for n, a in enumerate(w["asks"]) if "Work" in str(a["kind"])]
if "Paid" not in w["asks"][0]["end"]: wrong.append(f"the captain's ask ended as {w['asks'][0]['end']}")
if len(work) != pieces: wrong.append(f"{len(work)} pieces of work were raised, not {pieces}")
if shared:
    if git("rev-parse", "main") != subprocess.run(["git", "-C", f"{top}/origin", "rev-parse", "main"], capture_output=True, text=True).stdout.strip(): wrong.append("main here and there are not one")
    if git("show", "main:theirs").split() != [str(i) for i in range(pushed)]: wrong.append("what others pushed is not all here")
table = open(f"{repo}/table.txt").read().splitlines()
for n, a in work:
    if a["end"] == "Open": wrong.append(f"ask {n} is still open: {a['text']}")
    elif "Paid" not in a["end"]: wrong.append(f"ask {n} ended as {a['end']}")
    elif git("branch", "--contains", next(iter(a["end"]["Paid"].values()))) == "": wrong.append(f"ask {n} names a commit that is not on main")
if table != [f"line {i} = full" for i in range(pieces)]: wrong.append(f"main is not what was asked for: {[l for l in table if 'full' not in l]}")
landed = sum(p["stage"] == "Landed" for p in w["programs"]); commits = sum(a.endswith("@toron") for a in git("log", "--format=%ae", "main").split("\n"))
if landed != commits: wrong.append(f"{landed} programs are reported as landed, main has {commits} commits")
if git("diff", "--name-only", "main", "refs/toron/tip") .replace("lock", "").strip() not in ["", "theirs"]: wrong.append("the tip holds what nobody will land: " + git("diff", "--stat", "main", "refs/toron/tip"))
if git("show", "main:lock") != subprocess.run(["cksum", "table.txt"], cwd=repo, capture_output=True, text=True).stdout.strip(): wrong.append("the lock file on main is not what the last check wrote")
if git("status", "--porcelain"): wrong.append("the checkout is not clean: " + git("status", "--porcelain"))
back = sum(p["stage"] == "Back" for p in w["programs"])
daemon.terminate(); daemon.wait(); time.sleep(1.3)
for p in pids(top) + [p for p in pids("toron") if mine(p)]:
    try: os.kill(p, signal.SIGKILL)
    except OSError: pass
print(f"seed {seed}: {len(work)} pieces of work, {landed} programs landed, {back} sent back, {w['group']} groups tried, killed {kills}, {climbed} came up to you, {'you went to a branch of your own, ' if away else ''}{f'others pushed {pushed} times, ' if shared else ''}{took:.1f} s, {len(wrong)} wrong")
for x in wrong[:10]: print("  " + x)
if wrong: print("  kept", top)
elif not os.environ.get("KEEP"): shutil.rmtree(top)
sys.exit(bool(wrong))
