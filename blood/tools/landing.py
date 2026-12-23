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
open(f"{repo}/.toron-check", "w").write("sleep 0.1; ! grep -n broken table.txt\n")
git("add", "-A"); git("commit", "-qm", "start")

# A crew that does its work in one of three ways the first time, and right after it came back.
open(f"{top}/bin/crew", "w").write(r'''#!/usr/bin/env python3
import json, os, re, subprocess, sys
def toron(*a): return subprocess.run(["toron", *a], capture_output=True, text=True)
def send(n): return toron("call", "send", json.dumps({"asks": [n]})).stdout
def fill(i, word):
    """Sets line i, and settles what git could not: of two versions of a line, the one that changed."""
    table = open("table.txt").read()
    def both(m): return "".join(a if b == was else b for a, was, b in zip(*(m[k].splitlines(True) for k in (1, 2, 3))))
    table = re.sub(r"<<<<<<<[^\n]*\n(.*?)\|\|\|\|\|\|\|[^\n]*\n(.*?)=======\n(.*?)>>>>>>>[^\n]*\n", both, table, flags=re.S)
    # In one step: a crew can be killed at any moment too.
    open(".table", "w").write(re.sub(rf"^line {i} = .*$", f"line {i} = {word}", table, flags=re.M))
    os.replace(".table", "table.txt")
text = toron("turn", "start").stdout
while True:
    for n, i, how, rest in re.findall(r"^Ask (\d+), work for you: fill line (\d+), (\w+)\n((?:  .*\n)*)", text, re.M):
        if "did not finish it" in rest: how = "right"
        for k in re.findall(r"line (\d+) = broken", rest): fill(k, "full")
        for _ in range(5):
            fill(i, {"right": "full", "red": "broken", "short": "half"}[how])
            if "git's marks" not in send(int(n)): break
    r = toron("turn", "rest")
    if r.returncode: sys.exit()
    text = r.stdout
'''); os.chmod(f"{top}/bin/crew", 0o755)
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

daemon, key = up()
for c in range(3): call("/tell", {"Join": {"name": f"crew{c}", "role": "Crew", "model": f"sh:{top}/bin/crew"}})
hows = [rnd.choice(["right", "right", "red", "short"]) for _ in range(pieces)]
for i, how in enumerate(hows):
    call("/tell", {"Ask": {"by": 0, "epoch": 0, "parent": None, "to": None, "kind": {"Work": {"check": f"grep -qx 'line {i} = full' table.txt", "review": False}}, "text": f"fill line {i}, {how}", "after": []}})
start, kills, wrong_mine = time.time(), {"tree": 0, "daemon": 0}, False
# For a while you have changes of your own in the way: nothing may land over them, or be lost.
at, words = start + (0.5 if os.environ.get("CALM") else 3 + rnd.random() * 5), "my own words\n"
yours, seen = None, False
while time.time() - start < 80:
    time.sleep(0.15)
    if yours is None and time.time() > at: open(f"{repo}/table.txt", "w").write(words); yours = True
    if yours:
        seen = seen or bool(world().get("halt"))
        if open(f"{repo}/table.txt").read() != words: wrong_mine = True; break
        if time.time() > at + 4: git("checkout", "table.txt"); yours = False
    if all(a["end"] != "Open" for a in world()["asks"]): break
    if not os.environ.get("CALM") and rnd.random() < 0.4 and time.time() - start < 20:
        tree = [p for p in pids("toron[^ ]* tree ") if mine(p)]
        if rnd.random() < 0.6 and tree: os.kill(rnd.choice(tree), signal.SIGKILL); kills["tree"] += 1
        else: daemon.kill(); daemon.wait(); kills["daemon"] += 1; daemon, key = up()
took = time.time() - start
w, wrong = world(), ["your own changes were lost"] if wrong_mine else []
if yours is False and not seen: print("  (nothing was ready to land while your changes stood in the way)")
if w.get("halt"): wrong.append(f"landing is said to stand still: {w['halt']}")
log = git("log", "--format=%H%x00%B%x01", "main").split("\x01")
table = open(f"{repo}/table.txt").read().splitlines()
work = [(n, a) for n, a in enumerate(w["asks"]) if "Work" in str(a["kind"])]
for n, a in work:
    if a["end"] == "Open": wrong.append(f"ask {n} is still open: {a['text']}")
    elif "Paid" not in a["end"]: wrong.append(f"ask {n} ended as {a['end']}")
    elif git("branch", "--contains", next(iter(a["end"]["Paid"].values()))) == "": wrong.append(f"ask {n} names a commit that is not on main")
if table != [f"line {i} = full" for i in range(pieces)]: wrong.append(f"main is not what was asked for: {[l for l in table if 'full' not in l]}")
landed = sum(p["stage"] == "Landed" for p in w["programs"]); commits = len([c for c in log if c.strip()]) - 1
if landed != commits: wrong.append(f"{landed} programs are reported as landed, main has {commits} commits")
if git("status", "--porcelain"): wrong.append("the checkout is not clean: " + git("status", "--porcelain"))
back = sum(p["stage"] == "Back" for p in w["programs"])
daemon.terminate(); daemon.wait(); time.sleep(1.3)
for p in pids(top) + [p for p in pids("toron") if mine(p)]:
    try: os.kill(p, signal.SIGKILL)
    except OSError: pass
print(f"seed {seed}: {len(work)} pieces of work, {landed} programs landed, {back} sent back, {w['group']} groups tried, killed {kills}, {took:.1f} s, {len(wrong)} wrong")
for x in wrong[:10]: print("  " + x)
if wrong: print("  kept", top)
elif not os.environ.get("KEEP"): shutil.rmtree(top)
sys.exit(bool(wrong))
