#!/usr/bin/env python3
"""The model as the task containers see it: a Chat Completions endpoint on the host, one row per call in a log.

    meter.py --log calls.jsonl --key-file ~/.or-key --only coreweave/fp8 --effort low --max-usd 1     (forwards to OpenRouter)
    meter.py --log calls.jsonl --key-file ~/.mt-key --upstream https://mortera.cloud/v1 --price 0.014,0.00276,0.0466 --max-usd 0.5
    meter.py --log calls.jsonl --replay script.sh                                                     (free: no model at all)

Forwarding holds the real key, pins the upstream provider and the effort, and answers 402 once the calls cost --max-usd: what
the upstream says a call cost, or with --price (input, cached, output per million) what its tokens come to. tazuna shapes its
requests by the address: for Mortera hand it http://172.17.0.1:8790/mortera.cloud/v1.
--repair N asks up to N times more when an answer is lost on the way: nothing in it, its tool call dropped, or an error in the middle
(see lost(); Mortera did it to about 1 in 25 of GLM-5.3 Flash's on 2026-12-24). The agent sees one answer, the log every call. Without
it an agent takes what is left for the end of its task: 24 of pi's first 111 trials and 11 of tazuna's 136 ended that way, all failed.
Replaying answers the first call of a trial with one bash call that runs script.sh, and the next with a closing line."""
import argparse, collections, http.client, json, re, threading, time, urllib.error, urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

ap = argparse.ArgumentParser()
ap.add_argument("--port", type=int, default=8790)
ap.add_argument("--host", default="172.17.0.1", help="docker's bridge: reached from the containers, not from outside")
ap.add_argument("--log", required=True)
ap.add_argument("--upstream", default="https://openrouter.ai/api/v1")
ap.add_argument("--key-file", help="the real key; several, comma-separated: the next one is for a call the first refused twice (a backup seller)")
ap.add_argument("--max-tokens", type=int, help="the longest answer asked for on every call: a seller has its own cap where a request names none (16,384 and 32,768 seen)")
ap.add_argument("--patience", type=float, default=0, help="seconds a refused call (429, 5xx, no connection) is asked again before the agent hears of it")
ap.add_argument("--per-minute", type=int, help="the most calls sent upstream in any 60 seconds; the others wait their turn")
ap.add_argument("--quiet", type=float, default=900, help="seconds upstream may send nothing before the call counts as broken")
ap.add_argument("--only", help="upstream provider(s), comma-separated")
ap.add_argument("--effort")
ap.add_argument("--model", help="the model asked for upstream, whatever the agent names: for a pinned Antseed seller PEER@MODEL")
ap.add_argument("--price", type=lambda v: [float(x) for x in v.split(",")], help="USD per million: input,cached,output")
ap.add_argument("--max-usd", type=float, default=1.0)
ap.add_argument("--repair", type=int, default=0)
ap.add_argument("--wait", type=float, default=5, help="seconds before the second repair and each one after it: the same request is often lost several times in a row")
ap.add_argument("--dump", help="a folder for the raw stream of every lost answer")
ap.add_argument("--replay")
A = ap.parse_args()
KEYS = [Path(f).expanduser().read_text().strip() for f in A.key_file.split(",")] if A.key_file else []
SCRIPT = Path(A.replay).read_text() if A.replay else None
assert SCRIPT is not None or KEYS and all(KEYS), "--key-file or --replay"
LOCK, SPENT, SWITCH = threading.Lock(), [0.0], [0, 0.0]
TURN, SENT = threading.Lock(), collections.deque(maxlen=A.per_minute or 1)
ZERO = "\u200b"  # an invisible character two of SubRouter's sellers put before every answer's text (2026-12-24): taken off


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


def lost(said, thought, tools, fin, usage):
    """Why an answer that ended is not whole, None when it is. Some providers drop a tool call from the answer and bill it: what is
    left is nothing, a piece of its tag ("<to"), an announcement ("Now the tests:"), or far less text than the tokens come to
    (a whole answer has 2.4 characters a token or more)."""
    if tools or fin == "length":
        return None
    if not said.strip():
        return "empty"
    cut = re.search(r"(:|<(t|to|too|tool\w*))$", said.strip()) or len(said) + thought < 1.5 * (usage.get("completion_tokens") or 0)
    return "cut" if cut else None


def turn():
    """Waits until the call may go out (--per-minute), in the order they came."""
    if A.per_minute:
        with TURN:
            if len(SENT) == A.per_minute:
                time.sleep(max(0, SENT[0] + 60 - time.time()))
            SENT.append(time.time())


def ask(data, trial):
    """The upstream's answer to one call, and which key got it. A refusal waits and goes again for --patience seconds, from the
    third try on with the next key, where the calls of the next ten minutes start too: the board runs a trial again when its
    provider turned it away, here it is not turned away in the first place. Each refusal has its row. An empty account (not a
    seller's own empty one) ends the bench: every later call gets 402."""
    t0, n, full, first = time.time(), 0, 40, SWITCH[0] if time.time() < SWITCH[1] else 0
    while True:
        k = (first + n // 2) % len(KEYS)
        req = urllib.request.Request(A.upstream + "/chat/completions", data, {"content-type": "application/json", "authorization": "Bearer " + KEYS[k], "user-agent": "tazuna-bench"})
        turn()
        s = time.time()
        try:
            r = urllib.request.urlopen(req, timeout=A.quiet)
            if k != first:
                SWITCH[:] = k, time.time() + 600
            return r, k
        except urllib.error.HTTPError as e:
            code, body = e.code, e.read()
        except OSError as e:
            code, body = 502, json.dumps({"error": {"message": "upstream unreachable: " + str(e)[:200]}}).encode()
        if code == 402 and full and re.search(rb"in flight|spend_limit_reached", body):  # Antseed's gateway holds money for each request in flight
            full -= 1
            time.sleep(15)
            continue
        if re.search(rb"insufficient_user_quota|pre_consume_token_quota_failed", body):
            with LOCK:
                SPENT[0] = max(SPENT[0], A.max_usd)
            code = 402
        row(trial=trial, status=code, key=k, error=body[:300].decode("utf-8", "replace"), s=round(time.time() - s, 1))
        wait, again = min(3 * 2 ** n, 30), code in (408, 409, 429) or code >= 500 or len(KEYS) > 1 and code in (401, 402, 403, 404)
        if not again or SPENT[0] >= A.max_usd or time.time() - t0 + wait > A.patience:
            raise Refused(code, body)
        n += 1
        time.sleep(wait)


class Refused(Exception):
    pass


class Line:
    """The way back to the agent for a stream. Harbor's guard before an offline task hangs up on an answer that has not begun after
    15 seconds (2026-12-24: every slow first token there), so after 5 quiet seconds the answer begins, and a comment goes out
    whenever 5 more pass with nothing. Agents skip comments."""

    def __init__(self, h):
        self.h, self.lock, self.begun, self.gone, self.over, self.last = h, threading.Lock(), False, False, threading.Event(), time.time()
        self.asked, self.first = self.last, None  # when the agent asked, when the answer it got began: what it waited for upstream
        threading.Thread(target=self.beat, daemon=True).start()

    def beat(self):
        while not self.over.wait(1) and not self.gone:
            if time.time() - self.last >= 5:
                self.put(b": waiting\n")

    def put(self, data):
        with self.lock:
            if self.gone or self.over.is_set():
                return
            try:
                if not self.begun:
                    self.h.send_response(200)
                    self.h.send_header("content-type", "text/event-stream")
                    self.h.end_headers()
                    self.begun = True
                self.h.wfile.write(data)
                self.h.wfile.flush()
                self.last = time.time()
            except (OSError, ValueError):
                self.gone = True  # the container is gone, or its guard hung up

    def refuse(self, code, body):
        """A refusal as it came, or inside the stream when the answer has begun."""
        with self.lock:
            begun = self.begun
            self.begun = True
            if not begun and not self.gone:
                self.over.set()
                return self.h.send(code, body)
        try:
            m = json.loads(body)["error"]
            m = m.get("message") if isinstance(m, dict) else m
        except (ValueError, KeyError, TypeError):
            m = body[:300].decode("utf-8", "replace")
        self.put(b"data: " + json.dumps({"error": {"message": f"{code} {m}", "code": code}}).encode() + b"\n\n")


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
        if A.model:
            q["model"] = A.model
        if A.only:
            q["provider"] = {"only": A.only.split(","), "allow_fallbacks": False}
        if A.effort:
            q.pop("reasoning_effort", None)
            q["reasoning"] = {"effort": A.effort}
        if A.max_tokens:
            q.pop("max_completion_tokens", None)
            q["max_tokens"] = A.max_tokens
        if q.get("stream"):
            q["stream_options"] = {"include_usage": True}
        if not A.price:
            q["usage"] = {"include": True}
        data, line = json.dumps(q).encode(), Line(self) if q.get("stream") else None
        try:
            self.answer(q, data, trial, line)
        finally:
            if line:
                line.over.set()

    def answer(self, q, data, trial, line):
        for left in range(A.repair, -1, -1):
            if left < A.repair - 1:
                time.sleep(A.wait)
            t0, usage, who, why = time.time(), {}, None, None
            try:
                r, k = ask(data, trial)
            except Refused as e:
                if line and line.begun and left and not line.gone and e.args[0] >= 429 and SPENT[0] < A.max_usd:
                    time.sleep(3)
                    continue
                return line.refuse(*e.args) if line else self.send(*e.args)
            try:
                if line:
                    usage, who, why = self.relay(r, left, trial, line)
                else:
                    body = r.read()
                    d = json.loads(body)
                    usage, who = d.get("usage") or {}, d.get("provider")
                    c = (d.get("choices") or [{}])[0]
                    m = c.get("message") or {}
                    if (m.get("content") or "").startswith(ZERO):
                        m["content"] = m["content"].lstrip(ZERO)
                        body = json.dumps(d).encode()
                    why = lost(m.get("content") or "", len(m.get("reasoning_content") or m.get("reasoning") or ""), m.get("tool_calls"), c.get("finish_reason"), usage)
                    if not (why and left):
                        self.send(200, body)
            finally:  # a container that is gone mid-answer still cost what it cost
                gone = bool(line and line.gone)
                row(trial=trial, status=200, key=k, provider=who, input=usage.get("prompt_tokens"), output=usage.get("completion_tokens"),
                    effort=q.get("reasoning_effort") or q.get("reasoning"), cached=(usage.get("prompt_tokens_details") or {}).get("cached_tokens"),
                    cost=cost(usage, len(data)), s=round(time.time() - t0, 1), **({"gone": True} if gone else {"lost": why} if why else {}),
                    **({"wait": round((line.first or time.time()) - line.asked, 1)} if line and (gone or not (why and left)) else {}))
            if not why or gone:
                return

    def relay(self, r, left, trial, back):
        """Passes a stream on as it comes. A tool call and the end (finish_reason, usage, DONE) wait until the answer is known to be
        whole: a lost one with tries left ends without an end, and the next try goes on in the same stream."""
        usage, who, fin, broke, raw, held, lines = {}, None, None, None, [], [], iter(r)
        said, thought, tools, back.first = "", 0, False, None
        while True:
            try:
                line = next(lines, None)
            except (OSError, http.client.HTTPException) as e:
                broke = str(e) or "the stream broke"
                break
            if line is None:
                break
            if A.dump:
                raw.append(line)
            hold = line.startswith(b"data: [DONE]")
            if line.startswith(b"data: {"):
                try:
                    d = json.loads(line[6:])
                    usage, who, broke = d.get("usage") or usage, d.get("provider") or who, d.get("error") or broke
                    for c in d.get("choices") or []:
                        m = c.get("delta") or {}
                        if not back.first and any(m.get(x) for x in ("content", "reasoning_content", "reasoning", "tool_calls")):
                            back.first = time.time()
                        if not said and (m.get("content") or "").startswith(ZERO):
                            m["content"] = m["content"].lstrip(ZERO)
                            line = b"data: " + json.dumps(d).encode() + b"\n"
                        said, tools = said + (m.get("content") or ""), tools or bool(m.get("tool_calls"))
                        thought += len(m.get("reasoning_content") or m.get("reasoning") or "")
                        fin = c.get("finish_reason") or fin
                    hold = bool(fin or tools or broke)
                except ValueError:
                    pass
            if A.repair and (hold or held):
                held.append(line)
                line = b": held\n\n" if line.startswith(b"data: {") else b""  # a comment: the agent sees that the line is alive
            if line:
                back.put(line)
                if back.gone:
                    r.close()
                    return usage, who, "gone"
        why = "broke" if broke or not fin else lost(said, thought, tools, fin, usage)
        if why and A.dump:
            Path(A.dump).mkdir(exist_ok=True)
            (Path(A.dump) / f"{trial}-{time.time():.0f}.sse").write_bytes(b"".join(raw))
        if not (why and left):
            back.put(b"".join(held))
        return usage, who, why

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
