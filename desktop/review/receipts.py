#!/usr/bin/env python3
"""What a run came to in the terminal (review 44): the files it changed (its commands' too), tazuna's own checks after it and the
rounds that fix a failure, a stop of them; and what a run on SubRouter cost, read from its account. The real program in a pty
with a home folder of its own, a scripted model and a stand-in account on one port nobody else uses: no real provider is asked
(every other address goes to a proxy that is not there), no model is paid.

  pip install pyte && cargo build
  BIN=target/debug/tazuna python3 desktop/review/receipts.py [case…]     # a debug build; all: half a minute; SHOW=1 prints a failed screen
"""
import concurrent.futures, http.server, json, os, pathlib, re, subprocess, sys, threading, time
import welcome
from welcome import Term, ck, home, OK, BAD
CALC = "def add(a, b):\n    return a - b\n"
TEST = "import unittest\nfrom calc import add\n\n\nclass Calc(unittest.TestCase):\n    def test_add(self):\n        self.assertEqual(add(2, 3), 5)\n"
README = " && printf '# calc\\n\\nadd.\\n' > README.md"; EDIT = lambda op: f"sed -i.bak 's/a . b/a {op} b/' calc.py && rm -f calc.py.bak"
SEEN, PAID, READ, LOCK = {}, {}, {}, threading.Lock()   # by key: the requests, what its account was charged [(when, dollars)], how often it was read since a run's first call
class Server(http.server.BaseHTTPRequestHandler):
    """SubRouter's shape: a chat that bills whichever provider it picked ($0.50 a call; the list says $0.14 to $1.40), the account's
    use and its unit. The key says how the account behaves: late (a call is booked 0.7 s after it), busy (another program spends
    $9 there during the run), down (no figure)"""
    protocol_version = "HTTP/1.1"
    def log_message(self, *a): pass
    def key(self): return (self.headers.get("Authorization") or "").replace("Bearer sk-stand-in-", "")
    def do_GET(self):
        k = self.key(); late = .7 if "late" in k else 0
        if "usage" in self.path and "down" in k: READ[k] = 9; self.send_response(500); self.send_header("Content-Length", "0"); self.end_headers(); return
        with LOCK: "usage" in self.path and READ.update({k: READ.get(k, 0) + 1}); used = 12.5 + sum(d for t, d in PAID.get(k, []) if time.time() - t >= late)
        b = json.dumps({"total_usage": used * 100} if "usage" in self.path else {"data": {"quota_display_type": "USD"}} if "status" in self.path else {"data": [{"id": "stand-in-1"}]}).encode()
        self.send_response(200); self.send_header("Content-Length", str(len(b))); self.end_headers(); self.wfile.write(b)
    def do_POST(self):
        ms = json.loads(self.rfile.read(int(self.headers.get("Content-Length", 0))) or b"{}").get("messages", []); k = self.key()
        tx = lambda m: m["content"] if isinstance(m.get("content"), str) else " ".join(p.get("text", "") for p in m.get("content") or [])
        us = [i for i, m in enumerate(ms) if m.get("role") == "user"]; last = tx(ms[us[-1]]) if us else ""; n = sum(m.get("role") == "assistant" for m in ms[us[-1] if us else 0:])
        task = next((w for i in reversed(us) for w in re.findall(r"task: (\w+)", tx(ms[i]))), ""); back = "failed" in last and "task:" not in last
        route = "CODE or GENERAL" in last
        # a model takes longer than the reading of the account beside its first call (a slower reading does not count: meter.rs tests it)
        t0 = time.time(); after = 2 if PAID.get(k) else 1
        while n == 0 and not route and READ.get(k, 0) < after and time.time() - t0 < 3: time.sleep(.01)
        n == 0 and not route and time.sleep(.3)
        READ[k] = 0
        with LOCK: SEEN.setdefault(k, []).append(last); route or PAID.setdefault(k, []).append((time.time(), .5 + (9 if "busy" in k else 0)))
        self.send_response(200); self.send_header("Content-Type", "text/event-stream"); self.send_header("Connection", "close"); self.end_headers()
        def sse(o): self.wfile.write(b"data: " + json.dumps(o).encode() + b"\n\n"); self.wfile.flush()
        def run(c): sse({"choices": [{"delta": {"tool_calls": [{"index": 0, "id": f"c{time.time_ns()}", "type": "function", "function": {"name": "bash", "arguments": json.dumps({"command": c})}}]}}]})
        if route: sse({"choices": [{"delta": {"content": "CODE"}}]})
        elif task == "long" and n < 9: time.sleep(.6); run(f"echo step {n}")
        elif task in ("right", "slow") and n == 0: run(EDIT("+") + README)
        elif task in ("twice", "never") and n == 0 and not back: run(EDIT("*") + README)
        elif task == "twice" and n == 0: run(EDIT("+  "))   # (another size: Python keeps the bytecode of a file of the same size and second)
        elif task == "never" and n == 0: run("sed -i.bak 's/$//' calc.py && rm -f calc.py.bak && echo tried")
        else: sse({"choices": [{"delta": {"content": "That is what I did."}}]})
        sse({"choices": [], "usage": {"prompt_tokens": 100_000, "completion_tokens": 10_000}}); self.wfile.write(b"data: [DONE]\n\n"); self.wfile.flush(); self.close_connection = True
class Srv(http.server.ThreadingHTTPServer):
    def handle_error(self, *a): pass
S = Srv(("127.0.0.1", 0), Server); AT = f"http://127.0.0.1:{S.server_address[1]}"; threading.Thread(target=S.serve_forever, daemon=True).start()
offer = lambda i, c, o: {"billing_mode": "ratio", "input_price": i, "cache_read_price": c, "output_price": o}
LIST = {"data": [{"model_name": "stand-in-1", "supported_endpoint_types": ["openai"], "provider_prices": [offer(1, .1, 4), offer(10, 1, 40)]},
                 {"model_name": "stand-in-2", "supported_endpoint_types": ["openai"], "provider_prices": [offer(1, .1, 4), offer(1, .1, 4)]}]}
def term(key, *a, slow=0, rows=34, cols=100, model="stand-in-1", cap="off", hp=None, sub=True):
    h, p = hp or home(files=0); P = pathlib.Path(p)
    if not hp:
        P.joinpath("calc.py").write_text(CALC); P.joinpath("test_calc.py").write_text(TEST + (f"\n    def test_slow(self):\n        import subprocess; subprocess.run(['sleep', '{slow}'])\n" if slow else ""))
        P.joinpath(".gitignore").write_text("__pycache__\n"); P.joinpath("notes.md").write_text("one\n")
        for c in (["init", "-q", "-b", "main"], ["add", "-A"], ["commit", "-qm", "calc"]): subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", *c], cwd=p, env={"HOME": h, "PATH": "/usr/bin:/bin"}, capture_output=True)
        d = pathlib.Path(h, ".local/share/tazuna"); d.mkdir(parents=True, exist_ok=True); d.joinpath("subrouter-pricing.json").write_text(json.dumps(LIST))
        c = pathlib.Path(h, ".config/tazuna"); c.mkdir(parents=True, exist_ok=True); c.joinpath("spend-cap").write_text(cap)
    env = {"STAND_IN_KEY": f"sk-stand-in-{key}", "TAZUNA_SUBROUTER_AT": AT if sub else "", "HTTPS_PROXY": "http://127.0.0.1:9", "NO_PROXY": "127.0.0.1,localhost"}
    t = Term(h, p, "--provider", AT + "/v1", "--key-env", "STAND_IN_KEY", "--price", "1,0.1,4", "--model", model, "--data", "any", "--mode", "full", *a, rows=rows, cols=cols, env=env); t.h, t.p = h, p
    t.until(["Stand In"], 15); time.sleep(.4); return t
line = lambda t, w: next((l.strip() for l in reversed(t.text().split("\n")) if w in l), "")
head = lambda t: t.text().split("\n")[0]
def ended(t, s=20):
    # over: an end in the status, nothing left to stop, for half a second (a failed check's line is no end: a fix round follows)
    end, since = time.time() + s, None
    while time.time() < end:
        x = t.text(); over = any(w in x for w in ("✓ done", "✗ checks fail", "■ stopped")) and "esc stops" not in x
        since = (since or time.time()) if over else None
        if since and time.time() - since > .5: return
        time.sleep(.03)
def passes():
    t = term("a"); t.say("task: right", .2); ended(t); s = t.text()
    ck("the files a command changed stand on the answer's line, with git's lines", "README.md +3" in line(t, "✓ Done") and "calc.py +1 −1" in line(t, "✓ Done"), t)
    ck("the check: how it went, its time, its command", re.search(r"✓ checks passed  \d+\.\d s   python3 -m (unittest|pytest)", line(t, "checks passed")), t); ck("one round: no sum under it", "in all" not in s, t); ck("the status says done", "✓ done" in s, t); t.close()
def rounds():
    t = term("b", rows=44); t.say("task: twice", .2); ended(t); s = t.text()
    ck("a failure goes back, and says so for any model", "sent the failure back to be fixed (round 1 of 2)" in s and "to claude" not in s, t)
    ck("the failed check folds to its line once a later one has said more", "✗ checks failed" in s and "AssertionError" not in s, t)
    ck("the last one says what all rounds came to", re.search(r"in all   README\.md \+3  calc\.py \+1 −1   1 fix round   ≈\$2\.00   \d", line(t, "in all")), t)
    y = next(i for i, l in enumerate(s.split("\n")) if "✗ checks failed" in l) + 1; t.key(f"\x1b[<0;12;{y}M", .04); t.key(f"\x1b[<0;12;{y}m", .5); ck("a click opens it again", "AssertionError" in t.text(), t); t.close()
def fails():
    for d, w in (("zen", 100), ("zen", 60), ("cockpit", 120)):
        t = term(f"c{d}{w}", "--design", d, rows=60, cols=w); t.say("task: never", .2); ended(t); s = t.text(); n = f"never right, {d} at {w}"
        ck(f"{n}: not a green done", "✗ checks fail" in s and "✓ done" not in s, t); ck(f"{n}: the last failure open, its file by name", "✗ checks still fail" in s and re.search(r'File "test_calc\.py", line 7', s), t)
        ck(f"{n}: no rule of the runner's, no row wrapped", not re.search(r"▎ [-=]{5}", s), t); t.close()
def stops():
    t = term("d", slow=37); t.say("task: slow", .2); t.until("checking", 15); time.sleep(1.2)
    at = lambda: subprocess.run(["pgrep", "-f", "sleep 37"], capture_output=True, text=True).stdout.split()
    ck("the check runs what it starts", len(at()) > 0, t); t0 = time.time(); t.key("\x1b", 0); t.until("checks stopped", 5); ck("esc ends it at once", time.time() - t0 < 2, t); time.sleep(.4)
    ck("with what it started", not at(), t); ck("the status: stopped, not failed", "■ stopped" in t.text() and "checks fail" not in t.text(), t)
    t.say("task: slow", .2); t.until("⠋ checking", .1); time.sleep(1); t.close(); time.sleep(.5)
    t = term("e", slow=38); t.say("task: slow", .2); t.until("checking", 15); time.sleep(1); t.key("\x04", .1); t.key("\x04", 1.5); ck("leaving ends a check too", not subprocess.run(["pgrep", "-f", "sleep 38"], capture_output=True).stdout, t); t.close()
def dirty():
    hp = home(files=0); t = term("f", hp=None); p = pathlib.Path(t.p); p.joinpath("calc.py").write_text("# mine\n" + CALC); t.say("task: right", .2); ended(t)
    ck("a file with changes of yours is named without a count", re.search(r"calc\.py(?! \+)", line(t, "✓ Done")) and "README.md +3" in line(t, "✓ Done"), t); t.close()
def account():
    # two calls of $0.50; at the cheapest provider they'd be $0.28, at the dearest $2.80
    def at(k, want, done, why):
        t = term(k); t.say("task: right", .3); t.until("Working", 2); mid = head(t); ended(t); ck(f"account, {k}: the header says {want}", want in head(t), t); ck(f"account, {k}: so does its answer", f"  {done}  " in line(t, "✓ Done") + "  ", t)
        ck(f"account, {k}: no exact price while it runs", "$" not in mid or "≥" in mid or "≈" in mid, t); t.key("\x0f", .5); ck(f"account, {k}: opened, it says why", why in t.text(), t); return t
    t = at("exact", "≈$1.00", "≈$1.00", "your SubRouter balance went down by this"); t.say("task: right", .3); more = time.time() + 20
    while len(PAID["exact"]) < 4 and time.time() < more: time.sleep(.05)
    t.until("≈$2.00", 6); ended(t); ck("account, exact: the second run adds up", "≈$2.00" in head(t), t); t.close()
    at("late", "≈$1.00", "≈$1.00", "your SubRouter balance went down by this").close()
    at("busy", "≥$0.28", "≥$0.28", "at the cheapest price on SubRouter").close(); at("down", "≥$0.28", "≥$0.28", "at the cheapest price on SubRouter").close()
def oneprice():
    t = term("one", model="stand-in-2"); t.say("task: right", .2); ended(t); ck("one price among its providers: an exact one, no mark", "$0.28" in head(t) and "≥" not in head(t) and "≈" not in head(t), t); t.close()
def cap():
    t = term("cap", cap="1.2"); t.say("task: long", .2); ended(t, 25); n = len(PAID["cap"]); s = t.text()
    ck(f"the cap goes by what the account was charged: {n} calls of $0.50 for $1.20", 3 <= n <= 5, t); ck("and says so, and where to raise it", "your cap on API spend in 24 hours is reached" in " ".join(s.split()) and "spend-cap" in s, t); t.close()
def headless():
    h, p = (t := term("g")).h, t.p; t.close(); pathlib.Path(p, "task.md").write_text("task: right"); e = {"HOME": h, "PATH": "/usr/bin:/bin", "TERM": "dumb", "STAND_IN_KEY": "sk-stand-in-run", "TAZUNA_SUBROUTER_AT": AT, "HTTPS_PROXY": "http://127.0.0.1:9", "NO_PROXY": "127.0.0.1"}
    r = subprocess.run([welcome.BIN, "--run", "task.md", "--provider", AT + "/v1", "--key-env", "STAND_IN_KEY", "--price", "1,0.1,4", "--model", "stand-in-1", "--data", "any"], cwd=p, env=e, capture_output=True, text=True, timeout=60); o = r.stdout
    ck("--run: the account's figure, and where it is from", '"tazuna_basis":"balance"' in o.replace(" ", "") and re.search(r'"total_cost_usd":\s*1(\.0+\d?)?\b', o)); os.environ.get("SHOW") and print(r.returncode, o[-900:], r.stderr[-300:])
CASES = {f.__name__: f for f in (passes, rounds, fails, stops, dirty, account, oneprice, cap, headless)}
if __name__ == "__main__":
    pick = [CASES[a] for a in sys.argv[1:]] or list(CASES.values()); t0 = time.time()
    def one(f):
        try: f()
        except Exception as e: ck(f"{f.__name__}: ran to its end ({type(e).__name__}: {e})", False)
    with concurrent.futures.ThreadPoolExecutor(5) as ex: list(ex.map(one, pick))
    print(f"receipts: {len(OK)} of {len(OK) + len(BAD)} passed, {time.time() - t0:.0f} s"); sys.exit(bool(BAD))
