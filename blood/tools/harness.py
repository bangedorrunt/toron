#!/usr/bin/env python3
"""Runs a real harness in a real pane against a scripted model, so that what toron relies on in it
is tried and not read about: it takes what toron hands it, thinks as hard as you chose, uses toron's tools, rests, is woken
without anything being typed, is left alone when somebody at its pane interrupts it, goes on with its session after its process was killed, ends when toron is shut down, and waits when its provider says no.

    tools/harness.py claude|opencode|pi path/to/toron [asks]        needs tmux and the harness on PATH
"""
import json, os, re, shutil, signal, subprocess, sys, tempfile, time, urllib.request

name, toron, asks = sys.argv[1], os.path.abspath(sys.argv[2]), int((sys.argv + ["10"])[3])
here = os.path.dirname(os.path.abspath(__file__))
top = tempfile.mkdtemp(prefix=f"toron {name} ")  # a space, as people have in their folders
port = {"claude": 7750, "opencode": 7760, "pi": 7770}[name]; model_port = port + 1
home, repo = f"{top}/home", f"{top}/{name}-repo"
for d in ("home", "bin", "raw", f"{name}-repo"): os.makedirs(f"{top}/{d}")
shutil.copy(toron, f"{top}/bin/toron"); toron = f"{top}/bin/toron"
subprocess.run(["git", "init", "-q", "-b", "main", repo])
subprocess.run(["git", "-C", repo, "-c", "user.name=harness", "-c", "user.email=harness@localhost", "commit", "-q", "--allow-empty", "-m", "start"])
env = {"PATH": f"{top}/bin:{os.environ['PATH']}", "HOME": home, "TERM": "xterm-256color", "LANG": "C.UTF-8", "TMUX_TMPDIR": top}
env.update({k: v for k, v in os.environ.items() if re.fullmatch(r"(npm_config_)?(https?|no|all)_?proxy|(NODE_EXTRA_CA_CERTS|SSL_CERT_FILE|SSL_CERT_DIR|npm_config_cafile)", k, re.I)})
if name == "claude":
    env.update(ANTHROPIC_BASE_URL=f"http://127.0.0.1:{model_port}", ANTHROPIC_API_KEY="script", CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC="1", CLAUDE_CODE_MAX_RETRIES="0")
    json.dump({"hasCompletedOnboarding": True, "theme": "dark", "customApiKeyResponses": {"approved": ["script"], "rejected": []},
               "projects": {repo: {"hasTrustDialogAccepted": True, "hasCompletedProjectOnboarding": True}}}, open(f"{home}/.claude.json", "w"))
    model = "claude"
elif name == "pi":
    os.makedirs(f"{home}/.pi/agent")
    json.dump({"providers": {"script": {"baseUrl": f"http://127.0.0.1:{model_port}/v1", "api": "openai-completions", "apiKey": "x", "models": [{"id": "script", "reasoning": True}]}}}, open(f"{home}/.pi/agent/models.json", "w"))
    env["PI_OFFLINE"] = "1"
    model = "pi:script/script"
else:
    # On its first start opencode fetches packages into its home, for a minute or so: keep that.
    home = env["HOME"] = f"{tempfile.gettempdir()}/toron-harness-opencode"
    shutil.rmtree(f"{home}/.local/share", ignore_errors=True)
    os.makedirs(f"{home}/.config/opencode", exist_ok=True)
    json.dump({"provider": {"script": {"npm": "@ai-sdk/openai-compatible", "name": "Script", "options": {"baseURL": f"http://127.0.0.1:{model_port}/v1", "apiKey": "x"},
               "models": {"script": {"name": "Script", "reasoning": True, "limit": {"context": 200000, "output": 8000}}}}}}, open(f"{home}/.config/opencode/opencode.json", "w"))
    model = "opencode:script/script"

scripted = subprocess.Popen([sys.executable, f"{here}/model.py", str(model_port), f"{top}/model.log", f"{top}/raw"], env=dict(os.environ, SCRIPT_LIMIT=f"{top}/limit"))
def up():
    global daemon, key
    daemon = subprocess.Popen([toron, "up", "--repo", repo, "--dir", f"{top}/house", "--port", str(port), "--panes", "tmux"], env=env, stderr=subprocess.PIPE, text=True)
    key = daemon.stderr.readline().split("key=")[1].strip()
up()

def call(path, body=None):
    r = urllib.request.Request(f"http://localhost:{port}{path}", None if body is None else json.dumps(body).encode(), {"Authorization": f"Bearer {key}"})
    return urllib.request.urlopen(r, timeout=5).read().decode()

def log(): return [e for e in (json.loads(l[17:]) for l in open(f"{top}/house/log").read().splitlines()[1:] if l.endswith("}")) if "x" in e]
def ended(n): return json.loads(call("/world"))["asks"][n]["end"] != "Open"
def ask(text):
    call("/tell", {"Ask": {"by": 0, "epoch": 0, "parent": None, "to": 1, "kind": {"Reply": {"choices": []}}, "text": text, "after": []}})
    n, t = len(json.loads(call("/world"))["asks"]) - 1, time.time()
    while not ended(n):
        if time.time() - t > 25: return False
        time.sleep(0.05)
    return True

def effort():
    """How hard the harness last told its model to think, on the wire."""
    raw = sorted(os.listdir(f"{top}/raw"), key=lambda f: int(f[:-5]))
    for f in reversed(raw):
        x = json.load(open(f"{top}/raw/{f}"))
        if "ask number" in json.dumps(x) and x.get("tools"): return (x.get("output_config") or {}).get("effort") or x.get("reasoning_effort") or "nothing"

def rests():
    """Resting, with its line open, so that the next ask has to wake it."""
    for _ in range(100):
        if json.loads(call("/world"))["seats"][1]["ear"]: return True
        time.sleep(0.05)

keys = lambda *k: subprocess.run(["tmux", "send-keys", "-t", f"{os.path.basename(repo)}:ada", *k], env=env)
why = []
try:
    call("/tell", {"Join": {"name": "ada", "role": "Captain", "model": f"{model}#high"}})
    for n in range(asks):
        if not ask(f"ask number {n}"): why.append(f"ask {n} was not answered"); break
        if not rests(): why.append(f"it did not come to rest after ask {n}"); break
        if n == 0:
            # It thinks as hard as you chose, and after you choose again.
            if effort() != "high": why.append(f"told to think high, it asked its model for {effort()}"); break
            call("/tell", {"Lead": {"seat": 1, "post": dict({k: v for k, v in json.loads(call("/world"))["seats"][1].items() if k in ("name", "words", "crew", "most", "panes", "stand", "crew_stand", "first")}, model=f"{model}#low")}})
        if n == 1 and effort() != "low": why.append(f"told to think low, it asked its model for {effort()}"); break
        if n == 2:
            # You speak to it at its own pane, while it rests and while it is at work.
            keys("are you there"); time.sleep(0.5); keys("Enter"); time.sleep(4); rests()
            open(f"{top}/limit", "w").write("slow")
            call("/tell", {"Ask": {"by": 0, "epoch": 0, "parent": None, "to": 1, "kind": {"Reply": {"choices": []}}, "text": "while you type", "after": []}})
            time.sleep(4); keys("and be quick"); time.sleep(0.5); keys("Enter"); time.sleep(1)
            os.remove(f"{top}/limit")
            for _ in range(200):
                if json.loads(call("/world"))["asks"][-1]["end"] != "Open": break
                time.sleep(0.1)
            else: why.append("it did not go on after you typed"); break
            time.sleep(3); rests()
        if n == 1:
            # You stop it in its pane, look, and then tell it to go on. Nobody ends it meanwhile.
            open(f"{top}/limit", "w").write("slow")
            call("/tell", {"Ask": {"by": 0, "epoch": 0, "parent": None, "to": 1, "kind": {"Reply": {"choices": []}}, "text": "while you watch", "after": []}})
            time.sleep(3); keys("Escape"); time.sleep(0.5); keys("Escape"); time.sleep(3)
            if json.loads(call("/world"))["seats"][1]["at"] != "Busy" or open(f"{top}/house/log").read().count('"Exit"') > 1: why.append("it was not left alone when it was interrupted"); break
            os.remove(f"{top}/limit"); keys("go on"); time.sleep(0.5); keys("Enter")
            for _ in range(200):
                if json.loads(call("/world"))["asks"][-1]["end"] != "Open": break
                time.sleep(0.1)
            else: why.append("it did not go on after it was interrupted"); break
            rests()
        if n == asks // 2:
            # The harness itself dies. The next ask starts it again, in the same session.
            seats = [p for p in subprocess.run(["pgrep", "-f", "toron[^ ]* seat"], capture_output=True, text=True).stdout.split() if f"TORON_PORT={port}\0" in open(f"/proc/{p}/environ").read()]
            os.kill(int(subprocess.run(["pgrep", "-P", seats[0]], capture_output=True, text=True).stdout.split()[0]), signal.SIGKILL)
            time.sleep(1)
        if n == asks // 2 + 1:
            # Shut down on purpose: nothing stays behind, and it goes on when toron is up again.
            call("/down", {})
            try: daemon.wait(15)
            except subprocess.TimeoutExpired: why.append("it does not shut down"); break
            time.sleep(0.5)
            if subprocess.run(["tmux", "list-windows"], capture_output=True, env=env).returncode == 0: why.append("a pane stayed behind")
            up()
        if n == asks - 2:
            # The provider says no for a while. The next ask waits for it and is then answered.
            open(f"{top}/limit", "w").write("70")
            call("/tell", {"Ask": {"by": 0, "epoch": 0, "parent": None, "to": 1, "kind": {"Reply": {"choices": []}}, "text": "while capped", "after": []}})
            for _ in range(200):
                seat = json.loads(call("/world"))["seats"][1]
                if seat["at"] == "Capped": break
                time.sleep(0.1)
            else: why.append("a used up allowance was not noticed"); break
            if not 30 < seat["until"] / 1000 - time.time() < 700: why.append(f"it waits until {seat['until']}, not as told")
            os.remove(f"{top}/limit")
            call("/tell", {"Uncap": {"seat": 1}})
            for _ in range(300):
                if json.loads(call("/world"))["asks"][-1]["end"] != "Open": break
                time.sleep(0.1)
            else: why.append("it did not go on after the cap"); break
            rests()
finally:
    rows = log(); at = {}
    count = lambda k: sum(isinstance(e["x"], dict) and k in e["x"] for e in rows)
    lag, called = [], None
    for e in rows:
        k = next(iter(e["x"])) if isinstance(e["x"], dict) else e["x"]
        if k == "Ask": asked = e["at"]
        if k == "TurnStart" and asked: lag.append(e["at"] - asked); asked = None
    if count("Called") != asks + 4: why.append(f"{count('Called')} rings for {asks + 3} asks and one cap")
    # All that you typed there, each once, and nothing that toron said to it.
    typed = [json.loads(l)["text"] for l in open(f"{top}/house/typed")] if os.path.exists(f"{top}/house/typed") else []
    if not why and typed != ["go on", "are you there", "and be quick"]: why.append(f"what was typed at its pane is not what shows: {typed}")
    raw = sorted(os.listdir(f"{top}/raw"), key=lambda f: int(f[:-5]))
    last = open(f"{top}/raw/{raw[-1]}").read() if raw else ""
    if count("Exit") != 3 and not why: why.append(f"{count('Exit')} exits for one kill, one shutdown and one new choice")
    if not why and "ask number 0" not in last: why.append("the session did not go on after the kill")
    if why: print(subprocess.run(["tmux", "capture-pane", "-p", "-t", f"{os.path.basename(repo)}:"], capture_output=True, text=True, env=env).stdout.strip()[-1500:])
    subprocess.run(["tmux", "kill-server"], capture_output=True, env=env)
    daemon.terminate(); scripted.terminate(); daemon.wait()
    lag.sort()
    print(f"{name}: {count('Answer')} of {asks + 3} asks answered, {count('Called')} rings, {count('TurnStart')} turns, {count('Exit')} exits; ask to turn {lag[len(lag) // 2] if lag else '-'} ms in the middle, {lag[-1] if lag else '-'} at most" + "".join(f"\n  WRONG {w}" for w in why))
    if why: print("  kept", top)
    else: shutil.rmtree(top, ignore_errors=True)
sys.exit(bool(why))
