#!/usr/bin/env python3
"""Two repositories whose torons ask each other, while everything on both sides is killed at random:
every question gets its own answer from the other side, and is asked there once.

    tools/neighbours.py path/to/toron [questions] [seed]
"""
import json, os, random, shutil, signal, subprocess, sys, tempfile, time, urllib.error, urllib.request

toron, many, seed = os.path.abspath(sys.argv[1]), int((sys.argv + ["30"])[2]), int((sys.argv + ["", "1"])[3])
rnd, top = random.Random(seed), tempfile.mkdtemp(prefix="toron-neighbours-")
# It answers after a while, and says whose answer it is.
open(f"{top}/captain", "w").write(r'''#!/usr/bin/env python3
import json, os, re, subprocess, sys, time
def toron(*a): return subprocess.run([os.environ["TORON_ME"], *a], capture_output=True, text=True)
text = toron("turn", "start").stdout
while True:
    for n, what in re.findall(r"^Ask (\d+), question for you: say (\w+)", text, re.M):
        time.sleep(0.2)
        toron("call", "answer", json.dumps({"ask": int(n), "text": f"{os.environ['TORON_REPO'][-3:]} says {what}"}))
    r = toron("turn", "rest")
    if r.returncode: sys.exit()
    text = r.stdout
'''); os.chmod(f"{top}/captain", 0o755)

class Side:
    def __init__(s, name, port):
        s.name, s.port, s.repo = name, port, f"{top}/{name}"
        os.makedirs(s.repo)
        for a in (["init", "-qb", "main"], ["-c", "user.name=x", "-c", "user.email=x@localhost", "commit", "-q", "--allow-empty", "-m", "start"]): subprocess.run(["git", "-C", s.repo, *a], check=True)
        s.up()
    def up(s):
        s.daemon = subprocess.Popen([toron, "up", "--repo", s.repo, "--port", str(s.port), "--panes", "none"], stderr=subprocess.PIPE, text=True)
        line = s.daemon.stderr.readline()
        if "key=" not in line: sys.exit(f"the daemon did not start: {line}{s.daemon.stderr.read()}")
        s.key = line.split("key=")[1].strip()
    def call(s, path, body=None):
        r = urllib.request.Request(f"http://localhost:{s.port}{path}", None if body is None else json.dumps(body).encode(), {"Authorization": f"Bearer {s.key}"})
        return urllib.request.urlopen(r, timeout=5).read().decode()
    def world(s): return json.loads(s.call("/world"))
    def seats(s):
        out = []
        for p in os.listdir("/proc"):
            try:
                if p.isdigit() and f"TORON_PORT={s.port}\0" in open(f"/proc/{p}/environ").read() and int(p) != os.getpid(): out.append(int(p))
            except OSError: pass
        return out

one, two = sides = Side("one", 7980 + seed % 10 * 2), Side("two", 7981 + seed % 10 * 2)
for s, other in ((one, two), (two, one)):
    s.call("/tell", {"Join": {"name": "ada", "role": "Captain", "model": f"sh:{top}/captain"}})
    s.call("/tell", {"Join": {"name": other.name, "role": "Neighbour", "model": f"toron:{other.repo}"}})
start, kills, asked, dropped = time.time(), {"daemon": 0, "seat": 0}, 0, set()
while time.time() - start < 170:
    time.sleep(0.4)
    if asked < many:
        s = sides[asked % 2]
        s.call("/tell", {"Ask": {"by": 0, "epoch": 0, "parent": None, "to": 2, "kind": {"Reply": {"choices": []}}, "text": f"say w{asked}", "after": []}}); asked += 1
    elif all(a["end"] != "Open" for s in sides for a in s.world()["asks"]): break
    if asked < many and rnd.random() < 0.2:
        s = rnd.choice(sides); seats = s.seats()
        if rnd.random() < 0.7 and seats:
            try: os.kill(rnd.choice(seats), signal.SIGKILL); kills["seat"] += 1
            except ProcessLookupError: pass
        else: s.daemon.kill(); s.daemon.wait(); kills["daemon"] += 1; s.up()
took, wrong = time.time() - start, []
worlds = {s.name: s.world()["asks"] for s in sides}
for i in range(many):
    s, other = sides[i % 2], sides[1 - i % 2]
    mine = [a for a in worlds[s.name] if a["text"] == f"say w{i}"]
    if len(mine) != 1 or mine[0]["end"] != {"Paid": {"said": f"{other.name} says w{i}"}}: wrong.append(f"w{i} ended as {[a['end'] for a in mine]}")
    there = [a for a in worlds[other.name] if a["text"].startswith(f"say w{i}\n")]
    if len(there) != 1: wrong.append(f"w{i} was asked {len(there)} times there")
for s in sides: s.call("/down", {}); s.daemon.wait(20)
print(f"seed {seed}: {many} questions between two repositories, killed {kills}, {took:.1f} s, {len(wrong)} wrong", *wrong[:10], sep="\n  ")
if not wrong: shutil.rmtree(top)
sys.exit(1 if wrong else 0)
