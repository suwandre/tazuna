#!/usr/bin/env python3
"""The model as the task containers see it: a Chat Completions endpoint on the host, one row per call in a log.

    meter.py --log calls.jsonl --key-file ~/.or-key --only coreweave/fp8 --effort low --max-usd 1     (forwards to OpenRouter)
    meter.py --log calls.jsonl --key-file ~/.mt-key --upstream https://mortera.cloud/v1 --price 0.014,0.00276,0.0466 --max-usd 0.5
    meter.py --log calls.jsonl --replay script.sh                                                     (free: no model at all)

Forwarding holds the real key, pins the upstream provider and the effort, and answers 402 once the calls cost --max-usd: what
the upstream says a call cost, or with --price (input, cached, output per million) what its tokens come to. tazuna shapes its
requests by the address: for Mortera hand it http://172.17.0.1:8790/mortera.cloud/v1.
Replaying answers the first call of a trial with one bash call that runs script.sh, and the next with a closing line."""
import argparse, json, threading, time, urllib.error, urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

ap = argparse.ArgumentParser()
ap.add_argument("--port", type=int, default=8790)
ap.add_argument("--host", default="172.17.0.1", help="docker's bridge: reached from the containers, not from outside")
ap.add_argument("--log", required=True)
ap.add_argument("--upstream", default="https://openrouter.ai/api/v1")
ap.add_argument("--key-file")
ap.add_argument("--only", help="upstream provider(s), comma-separated")
ap.add_argument("--effort")
ap.add_argument("--price", type=lambda v: [float(x) for x in v.split(",")], help="USD per million: input,cached,output")
ap.add_argument("--max-usd", type=float, default=1.0)
ap.add_argument("--replay")
A = ap.parse_args()
KEY = Path(A.key_file).expanduser().read_text().strip() if A.key_file else ""
SCRIPT = Path(A.replay).read_text() if A.replay else None
assert SCRIPT is not None or KEY, "--key-file or --replay"
LOCK, SPENT = threading.Lock(), [0.0]


def row(**r):
    with LOCK:
        SPENT[0] += r.get("cost") or 0
        with open(A.log, "a") as f:
            f.write(json.dumps({"at": round(time.time(), 1), **r, "spent": round(SPENT[0], 6)}) + "\n")


def cost(u, sent):
    """What a call cost. No usage came back (cut off, or never sent): its request counted as uncached, so the budget holds."""
    if not A.price:
        return u.get("cost")
    cached = (u.get("prompt_tokens_details") or {}).get("cached_tokens") or 0
    return ((u.get("prompt_tokens", sent / 4) - cached) * A.price[0] + cached * A.price[1] + u.get("completion_tokens", 0) * A.price[2]) / 1e6


class H(BaseHTTPRequestHandler):
    def log_message(self, *a): pass

    def send(self, code, body, kind="application/json"):
        self.send_response(code)
        self.send_header("content-type", kind)
        self.send_header("content-length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):  # the model list; nothing else is offered
        self.send(200, b'{"object":"list","data":[]}')

    def do_POST(self):
        q = json.loads(self.rfile.read(int(self.headers["content-length"])))
        trial = self.headers.get("authorization", "").removeprefix("Bearer ")
        if not self.path.endswith("/chat/completions"):
            return self.send(404, b'{"error":{"message":"only chat/completions here"}}')
        if SCRIPT is not None:
            return self.replay(q, trial)
        if SPENT[0] >= A.max_usd:
            row(trial=trial, status=402, error="budget")
            return self.send(402, b'{"error":{"message":"the bench budget is used up","code":402}}')
        if A.only:
            q["provider"] = {"only": A.only.split(","), "allow_fallbacks": False}
        if A.effort:
            q.pop("reasoning_effort", None)
            q["reasoning"] = {"effort": A.effort}
        if q.get("stream"):
            q["stream_options"] = {"include_usage": True}
        if not A.price:
            q["usage"] = {"include": True}
        t0, usage, who, data = time.time(), {}, None, json.dumps(q).encode()
        req = urllib.request.Request(A.upstream + "/chat/completions", data,
                                     {"content-type": "application/json", "authorization": "Bearer " + KEY})
        try:
            r = urllib.request.urlopen(req, timeout=900)
        except urllib.error.HTTPError as e:
            body = e.read()
            row(trial=trial, status=e.code, error=body[:300].decode("utf-8", "replace"), s=round(time.time() - t0, 1))
            return self.send(e.code, body)
        except OSError as e:
            row(trial=trial, status=502, error=str(e)[:300])
            return self.send(502, b'{"error":{"message":"upstream unreachable"}}')
        try:
            if q.get("stream"):
                self.send_response(200)
                self.send_header("content-type", "text/event-stream")
                self.end_headers()
                for line in r:
                    if line.startswith(b"data: {"):
                        try:
                            d = json.loads(line[6:])
                            usage, who = d.get("usage") or usage, d.get("provider") or who
                        except ValueError:
                            pass
                    self.wfile.write(line)
                    self.wfile.flush()
            else:
                body = r.read()
                d = json.loads(body)
                usage, who = d.get("usage") or {}, d.get("provider")
                self.send(200, body)
        finally:  # a container that is gone mid-answer still cost what it cost
            row(trial=trial, status=200, provider=who, input=usage.get("prompt_tokens"), output=usage.get("completion_tokens"),
                effort=q.get("reasoning_effort") or q.get("reasoning"), cached=(usage.get("prompt_tokens_details") or {}).get("cached_tokens"), cost=cost(usage, len(data)), s=round(time.time() - t0, 1))

    def replay(self, q, trial):
        done = any(m.get("role") == "tool" for m in q["messages"])
        m = {"role": "assistant", "content": "Done."} if done else {"role": "assistant", "content": "", "tool_calls": [
            {"index": 0, "id": "c1", "type": "function", "function": {"name": "bash", "arguments": json.dumps({"command": SCRIPT, "timeout": 600})}}]}
        fin, u = "stop" if done else "tool_calls", {"prompt_tokens": 100, "completion_tokens": 5, "total_tokens": 105}
        row(trial=trial, status=200, replay=True, last=str(q["messages"][-1].get("content"))[-600:])
        if not q.get("stream"):
            for t in m.get("tool_calls", []):
                t.pop("index")
            return self.send(200, json.dumps({"id": "r", "object": "chat.completion", "model": q["model"], "usage": u, "choices": [{"index": 0, "message": m, "finish_reason": fin}]}).encode())
        parts = [{"choices": [{"index": 0, "delta": m, "finish_reason": None}]}, {"choices": [{"index": 0, "delta": {}, "finish_reason": fin}], "usage": u}]
        self.send(200, b"".join(b"data: " + json.dumps({"id": "r", "object": "chat.completion.chunk", "model": q["model"], **p}).encode() + b"\n\n" for p in parts) + b"data: [DONE]\n\n", "text/event-stream")


ThreadingHTTPServer((A.host, A.port), H).serve_forever()
