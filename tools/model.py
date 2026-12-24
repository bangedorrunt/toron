#!/usr/bin/env python3
"""A model that follows a script, for running real harnesses against toron without paying for one or
hoping it behaves. It speaks the Anthropic and the OpenAI chat wire, streams, and does one thing:
answers with toron's `answer` tool every ask it finds in what it was last handed. One that says "with the
tool NAME" makes it use that first.

With SCRIPT_LIMIT naming a file, it answers that its allowance is used up while that file exists, or
not at all while the file says slow.

    tools/model.py PORT [LOG [DIR for whole requests]]
"""
import json, os, re, sys, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

port, log = int(sys.argv[1]), open((sys.argv + ["/dev/null"])[2], "a", buffering=1)
count, owed, limit = 0, [], os.environ.get("SCRIPT_LIMIT")

def text_of(c):
    if isinstance(c, str): return c
    return "\n".join(b.get("text") or text_of(b.get("content", "")) for b in c if isinstance(b, dict))

def plan(messages, tools):
    """The next step: a tool call (name, arguments), or None for a closing word."""
    tail = []
    for m in reversed(messages):
        if m["role"] == "assistant": break
        tail.insert(0, text_of(m.get("content") or ""))
    asked = re.findall(r"\bAsk (\d+), ", "\n".join(tail))
    name = next((t for t in tools if t.endswith("answer")), None)
    log.write(json.dumps({"n": count, "asked": asked, "tools": tools, "tail": "\n".join(tail)[-6000:]}) + "\n")
    # An ask that wants another tool used first: its answer is then what that said.
    want = re.search(r"with the tool (\w+)", "\n".join(tail))
    tool = next((t for t in tools if want and t.endswith(want[1])), None)
    if asked and tool: owed.append(asked[-1]); return tool, {"text": "hello"}
    if owed and not asked: return name, {"ask": int(owed.pop()), "ok": True, "text": "\n".join(tail)[:2000]}
    if asked and name: return name, {"ask": int(asked[-1]), "ok": True, "text": f"done {asked[-1]}"}

class H(BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def do_HEAD(self): self.send_response(200); self.end_headers()
    def do_GET(self): self.send_response(404); self.end_headers()
    def do_POST(self):
        global count
        body = json.loads(self.rfile.read(int(self.headers.get("Content-Length", 0))) or b"{}")
        path = self.path.split("?")[0]
        if path.endswith("/count_tokens"): return self.whole({"input_tokens": 100})
        if not path.endswith(("/messages", "/chat/completions")): self.send_response(404); return self.end_headers()
        count += 1
        while limit and os.path.exists(limit) and open(limit).read() == "slow": time.sleep(0.1)
        if limit and os.path.exists(limit):
            # Out of allowance for as many seconds as the file says.
            wait = open(limit).read().strip()
            b = json.dumps({"type": "error", "error": {"type": "rate_limit_error", "message": "usage limit reached"}}).encode()
            self.send_response(429); self.send_header("retry-after", wait); self.send_header("Content-Type", "application/json"); self.send_header("Content-Length", str(len(b))); self.end_headers(); return self.wfile.write(b)
        if len(sys.argv) > 3: open(f"{sys.argv[3]}/{count}.json", "w").write(json.dumps(body, indent=1))
        openai = path.endswith("/chat/completions")
        tools = [t["function"]["name"] if openai else t["name"] for t in body.get("tools") or []]
        # Claude Code hands over tools that came late inside the conversation.
        for m in body["messages"]:
            for c in m["content"] if isinstance(m.get("content"), list) else []: tools += re.findall(r'"name": "(mcp__\w+)"', json.dumps(c)) if c.get("type") != "tool_use" else []
        step = plan(body["messages"], tools)
        (self.openai if openai else self.anthropic)(step, body.get("stream", False))

    def whole(self, x):
        b = json.dumps(x).encode()
        self.send_response(200); self.send_header("Content-Type", "application/json"); self.send_header("Content-Length", str(len(b))); self.end_headers(); self.wfile.write(b)

    def events(self, rows):
        self.send_response(200); self.send_header("Content-Type", "text/event-stream"); self.send_header("Connection", "close"); self.end_headers()
        for name, x in rows: self.wfile.write(((f"event: {name}\n" if name else "") + f"data: {x if isinstance(x, str) else json.dumps(x)}\n\n").encode())
        self.close_connection = True

    def anthropic(self, step, stream):
        block = {"type": "tool_use", "id": f"toolu_{count}", "name": step[0], "input": step[1]} if step else {"type": "text", "text": "Nothing left."}
        msg = {"id": f"msg_{count}", "type": "message", "role": "assistant", "model": "script", "content": [block], "stop_reason": "tool_use" if step else "end_turn", "stop_sequence": None, "usage": {"input_tokens": 1, "output_tokens": 1}}
        if not stream: return self.whole(msg)
        empty = dict(block, input={}) if step else dict(block, text="")
        delta = {"type": "input_json_delta", "partial_json": json.dumps(step[1])} if step else {"type": "text_delta", "text": block["text"]}
        self.events([("message_start", {"type": "message_start", "message": dict(msg, content=[], stop_reason=None)}),
            ("content_block_start", {"type": "content_block_start", "index": 0, "content_block": empty}),
            ("content_block_delta", {"type": "content_block_delta", "index": 0, "delta": delta}),
            ("content_block_stop", {"type": "content_block_stop", "index": 0}),
            ("message_delta", {"type": "message_delta", "delta": {"stop_reason": msg["stop_reason"], "stop_sequence": None}, "usage": {"output_tokens": 1}}),
            ("message_stop", {"type": "message_stop"})])

    def openai(self, step, stream):
        delta = {"role": "assistant", "content": None, "tool_calls": [{"index": 0, "id": f"call_{count}", "type": "function", "function": {"name": step[0], "arguments": json.dumps(step[1])}}]} if step else {"role": "assistant", "content": "Nothing left."}
        end = "tool_calls" if step else "stop"
        head = {"id": f"c{count}", "object": "chat.completion.chunk", "created": 0, "model": "script"}
        if not stream: return self.whole(dict(head, object="chat.completion", choices=[{"index": 0, "message": delta, "finish_reason": end}], usage={"prompt_tokens": 1, "completion_tokens": 1, "total_tokens": 2}))
        self.events([(None, dict(head, choices=[{"index": 0, "delta": delta, "finish_reason": None}])), (None, dict(head, choices=[{"index": 0, "delta": {}, "finish_reason": end}], usage={"prompt_tokens": 1, "completion_tokens": 1, "total_tokens": 2})), (None, "[DONE]")])

# Whoever asked may hang up.
ThreadingHTTPServer.handle_error = lambda *_: None
ThreadingHTTPServer(("127.0.0.1", port), H).serve_forever()
