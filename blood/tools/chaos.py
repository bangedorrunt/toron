#!/usr/bin/env python3
"""Runs a real daemon with real processes and kills them at random: harnesses, the programs that sit
with them, and the daemon itself, always with SIGKILL. Then it lets everything settle and reads the
log and the world: each ask must have ended, and none may have been answered twice.

    tools/chaos.py path/to/toron [seconds] [seed] [seconds between two kills]
"""
import json, os, random, shutil, signal, subprocess, sys, tempfile, time, urllib.error, urllib.request

toron, seconds, seed = os.path.abspath(sys.argv[1]), float((sys.argv + ["30"])[2]), int((sys.argv + ["", "1"])[3])
rnd, port, seats, between = random.Random(seed), 7730 + seed % 200, 4, float(sys.argv[4]) if len(sys.argv) > 4 else 0.3
top = tempfile.mkdtemp(prefix="toron-chaos-")
os.makedirs(f"{top}/bin"); subprocess.run(["git", "init", "-q", "-b", "main", f"{top}/repo"])
subprocess.run(["git", "-C", f"{top}/repo", "-c", "user.name=chaos", "-c", "user.email=chaos@localhost", "commit", "-q", "--allow-empty", "-m", "start"])
os.symlink(toron, f"{top}/bin/toron")
agent = f"{top}/bin/agent"
open(agent, "w").write(r'''#!/bin/sh
text=$(toron turn start)
while :; do
  sleep 0.0$((RANDOM_SEED % 9 + 1))
  n=$(printf '%s\n' "$text" | sed -n 's/^Ask \([0-9]*\),.*/\1/p' | head -1)
  [ -n "$n" ] && curl -s -X POST -H "Authorization: Bearer $TORON_KEY" localhost:$TORON_PORT/tool/answer -d "{\"ask\":$n,\"text\":\"done $n\"}" >/dev/null
  toron turn tool >/dev/null
  text=$(toron turn rest) || exit
done
'''.replace("RANDOM_SEED", "$$")); os.chmod(agent, 0o755)
env = dict(os.environ, PATH=f"{top}/bin:" + os.environ["PATH"])
key = None

def up():
    global key
    p = subprocess.Popen([toron, "up", "--repo", f"{top}/repo", "--dir", f"{top}/house", "--port", str(port), "--panes", "none"], env=env, stderr=subprocess.PIPE, text=True)
    line = p.stderr.readline()
    if "key=" not in line: sys.exit(f"the daemon did not start: {line}{p.stderr.read()}")
    key = line.split("key=")[1].strip()
    return p

def post(path, body):
    r = urllib.request.Request(f"http://localhost:{port}{path}", json.dumps(body).encode(), {"Authorization": f"Bearer {key}"})
    return urllib.request.urlopen(r, timeout=5).read().decode()

def tell(x):
    """Says it until it is heard; answers whether it may have been heard twice."""
    try: post("/tell", x); return
    except urllib.error.HTTPError as e: sys.exit(f"refused: {x} {e.read()}")
    except OSError: return "unsure"

def tool(name, args):
    return json.loads(post(f"/tool/{name}", args))["text"]

def log(): return [e for e in (json.loads(l[17:]) for l in open(f"{top}/house/log", errors="replace").read().splitlines()[1:] if l[17:].endswith("}")) if "x" in e]

def pids(what):
    """Processes of this run only: another may be going on beside it."""
    out = []
    for p in subprocess.run(["pgrep", "-f", what], capture_output=True, text=True).stdout.split():
        try:
            if f"TORON_PORT={port}\0" in open(f"/proc/{p}/environ").read(): out.append(int(p))
        except OSError: pass
    return out

def answer_mine():
    for l in tool("inbox", {}).splitlines():
        if l.startswith("Ask "): tool("answer", {"ask": int(l[4:].split(",")[0]), "text": "again"})

daemon = up()
for s in range(seats): tell({"Join": {"name": f"s{s}", "role": "Crew", "model": f"sh:{agent}"}})
killed = {"agent": 0, "seat": 0, "daemon": 0}
end = time.time() + seconds
while time.time() < end:
    time.sleep(rnd.uniform(0.01, 0.12))
    tell({"Ask": {"by": 0, "epoch": 0, "parent": None, "to": rnd.randint(1, seats), "kind": {"Reply": {"choices": []}}, "text": "say when", "after": []}})
    if rnd.random() < 0.065 / between:
        what = rnd.choice(["agent", "agent", "seat", "seat", "daemon"])
        if what == "daemon":
            daemon.kill(); daemon.wait(); daemon = up()
            killed[what] += 1
        else:
            hit = pids(f"sh {agent}" if what == "agent" else f"^{top}/bin/toron seat|^{toron} seat")
            if hit:
                try: os.kill(rnd.choice(hit), signal.SIGKILL); killed[what] += 1
                except ProcessLookupError: pass
    if rnd.random() < 0.1: answer_mine()

def world(): return json.loads(urllib.request.urlopen(urllib.request.Request(f"http://localhost:{port}/world", headers={"Authorization": f"Bearer {key}"}), timeout=5).read())

# As long as it gets on with it, it is given time.
calm = quiet = time.time(); left = None
while time.time() - quiet < 60:
    time.sleep(0.2); answer_mine()
    now = sum(a["end"] == "Open" for a in world()["asks"])
    if now != left: left, quiet = now, time.time()
    if not now: break
settle = time.time() - calm
rows, bad = log(), []
said, rings, turns, exits = {}, 0, 0, 0
for e in rows:
    if not isinstance(e["x"], dict): continue
    (k, v), = e["x"].items()
    if k == "Answer": said[v["ask"]] = said.get(v["ask"], 0) + 1
    rings += k == "Called"; turns += k == "TurnStart"; exits += k == "Exit"
asks = world()["asks"]
bad += [f"ask {n}: {a['end']}, answered {said.get(n, 0)} times" for n, a in enumerate(asks) if a["end"] == "Open" or said.get(n, 0) > 1]
daemon.terminate(); daemon.wait(); time.sleep(1.5)
for p in pids(top): 
    try: os.kill(p, signal.SIGKILL)
    except ProcessLookupError: pass
print(f"seed {seed}: {len(rows)} log lines, {len(asks)} asks, {rings} rings, {turns} turns, {exits} exits, killed {killed}, settled in {settle:.1f} s, {len(bad)} wrong")
for b in bad[:10]: print("  " + b)
if not bad: shutil.rmtree(top)
else: print("  kept", top)
sys.exit(bool(bad))
