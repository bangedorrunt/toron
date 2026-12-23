#!/usr/bin/env python3
"""Puts the app into one page that needs no toron: the real app and the real rules, with agents that only play.

    tools/try.py OUT.html      after tools/build.sh, which makes web/app.wasm; this makes play.wasm itself
"""
import base64, os, re, subprocess, sys, tempfile
here = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); read = lambda p: open(f"{here}/web/{p}", encoding="utf8").read()
with tempfile.TemporaryDirectory() as d:
    subprocess.run(["blood", "build", "play", "--cdylib", "--target", "wasm32-unknown-unknown", "-o", f"{d}/play.wasm"], cwd=here, check=True, capture_output=True)
    wasm = {n: base64.b64encode(open(p, "rb").read()).decode() for n, p in (("app", f"{here}/web/app.wasm"), ("play", f"{d}/play.wasm"))}
bare = lambda s: re.sub(r"^export ", "", re.sub(r"^import .*\n", "", s, flags=re.M), flags=re.M)
app = bare(read("app.js")).replace("await fetch('app.wasm')", "new Response(bytes('app'))")
page = f"""<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1,viewport-fit=cover,interactive-widget=resizes-content">
<title>toron, to try</title>
<meta name="description" content="The real toron app with agents that only play: add a project, make a captain, say what you want, watch and steer.">
<style>{read("app.css")}
.play{{display:flex;justify-content:center;align-items:center;gap:12px;height:32px;flex:none;font-size:13px;color:var(--mute);white-space:nowrap}}.play button{{color:var(--main);font-weight:600;height:32px}}</style>
</head>
<body>
<div class="play"><span>The real app; its agents only play</span><button id="fill">Fill it with an example</button></div>
<script type="application/wasm-base64" id="app">{wasm["app"]}</script>
<script type="application/wasm-base64" id="play">{wasm["play"]}</script>
<script type="module">
const bytes = id => Uint8Array.from(atob(document.getElementById(id).textContent), c => c.charCodeAt(0))
{bare(read("try.js"))}
const toron = await played(bytes('play')).catch(why => {{ document.querySelector('.play span').textContent = `This browser does not run it: ${{why.message}}`; throw why }}), fetch = toron.fetch
document.getElementById('fill').addEventListener('click', ev => {{ toron.fill(); ev.target.remove() }})
{bare(read("icons.js"))}
{bare(read("touch.js"))}
{app}
</script>
</body>
</html>
"""
open(sys.argv[1], "w", encoding="utf8").write(page)
print(sys.argv[1], f"{len(page) / 1e6:.1f} MB")
