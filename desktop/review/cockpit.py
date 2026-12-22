#!/usr/bin/env python3
"""The terminal's second design (review 40): the figures beside the transcript against totals counted here on their own, over a
made-up session of 400 model calls, at many sizes; what stands there before the first call and while one runs, after a stopped
one, in a conversation of two sittings; what a click opens; and the designs switched while scrolled up. The real program in a
pty with a home folder of its own (`welcome.py`'s terminal): nothing of the user's is read, no model is paid.

  pip install pyte && cargo build
  BIN=target/debug/tazuna python3 desktop/review/cockpit.py [case…]     # all: under half a minute; SHOW=1 prints a failed screen

Holds port 1234 (LM Studio's, where tazuna looks for a local server) while it runs.
"""
import concurrent.futures, json, os, pathlib, random, re, sys, threading, time
import transcript as X
from welcome import Term, ck, home, OK, BAD
SID = "0f0e0d0c-1111-4222-8333-444455556666"
TOOLS = [("Read", .3), ("Edit", .2), ("Bash", 4.5), ("Grep", .4), ("Glob", .2), ("Write", .3), ("WebFetch", 2.2), ("Agent", 95.0), ("mcp__issue_tracker__search_everything", 1.4), ("mcp__notes__search_everything", .9)]
RARE = ("Agent", "WebFetch", "Write", "mcp__notes__search_everything")
def record(dest, messages, cwd, seed=40, before=0):
    """A session as tazuna records one (Claude's events), and its totals, added up here as the events are written. `before`: the
    context an earlier sitting left; hours later its cache is gone, which is a miss."""
    R = random.Random(seed); L = [json.dumps({"t": 0, "prompt": "", "effort": "medium", "model": "claude-opus-5-6", "cwd": cwd})]
    T = dict(calls=0, sent=0, out=0, read=0, write=0, misses=0, cost=0.0, working=0.0, tools={}, files=set(), context=0); t, ctx, cached, cid = 0.0, before or 14000, 0, 0
    ev = lambda e: L.append(json.dumps({"t": round(t, 1), "e": e})); st = lambda e: ev({"type": "stream_event", "event": e})
    ev({"type": "system", "subtype": "init", "session_id": SID, "model": "claude-opus-5-6", "cwd": cwd, "apiKeySource": "none", "slash_commands": [], "mcp_servers": []})
    for m in range(messages):
        t += R.uniform(5e3, 9e4); ev({"type": "harness_user", "text": f"Step {m + 1}: move the next part over and run its tests"}); t0 = t; n = R.randint(5, 14); ctx += R.randint(60, 900)
        if m % 13 == 12:     # a compaction: the context is a summary afterwards, nothing of it was lost by accident
            ev({"type": "system", "subtype": "status", "status": "compacting"}); t += 42e3; ev({"type": "system", "subtype": "status", "status": None, "compact_result": "success"})
            ev({"type": "system", "subtype": "compact_boundary", "compact_metadata": {"post_tokens": 21000}}); ctx, cached = 21000, 14000
        for c in range(n):
            last = c == n - 1; picks = [] if last else R.choices(TOOLS, [1 if x[0] in RARE else 5 for x in TOOLS], k=R.choice([1, 1, 1, 2, 3]))
            st({"type": "message_start"}); t += R.uniform(700, 2600); words = f"Look {T['calls'] + 1}: the part " + ("is moved over and its tests pass." if last else "that reads the settings.")
            st({"type": "content_block_start", "content_block": {"type": "text"}}); out = R.randint(60, 2400)
            for k in range(6): st({"type": "content_block_delta", "delta": {"type": "text_delta", "text": words[k * 9:(k + 1) * 9 if k < 5 else None]}}); t += out / 80 * 1000 / 6
            st({"type": "content_block_stop"}); ran = []
            for name, secs in picks:
                cid += 1; p = f"{cwd}/src/part_{cid % 17}.rs"; st({"type": "content_block_start", "content_block": {"type": "tool_use", "id": f"t{cid}", "name": name}})
                t += 3000            # the model writes the call: no time of the tool's
                a = {"Bash": {"command": f"cargo test part_{cid}"}, "Read": {"file_path": p}, "Edit": {"file_path": p, "old_string": "a", "new_string": "b"}, "Write": {"file_path": p, "content": "x"}, "Agent": {"description": f"look into part {cid}", "prompt": "Look."}, "WebFetch": {"url": "https://example.com/x", "prompt": "x"}}.get(name, {"pattern": "part"})
                ev({"type": "assistant", "message": {"id": f"m{cid}", "content": [{"type": "tool_use", "id": f"t{cid}", "name": name, "input": a}]}}); st({"type": "content_block_stop"}); ran.append((f"t{cid}", name, secs, t))
                if name in ("Edit", "Write"): T["files"].add(p)
            lost = m % 11 == 10 and c == 0 or before and T["calls"] == 0; read = 0 if lost else cached; T["misses"] += bool(lost); inp = R.randint(2, 12); write = max(0, ctx - read - inp); total = inp + write + read
            st({"type": "message_delta", "usage": {"input_tokens": inp, "cache_creation_input_tokens": write, "cache_read_input_tokens": read, "output_tokens": out, "cache_creation": {"ephemeral_1h_input_tokens": write, "ephemeral_5m_input_tokens": 0}}}); st({"type": "message_stop"})
            for k, x in dict(calls=1, sent=total, out=out, read=read, write=write, cost=(inp * 4 + write * 8 + read * .4 + out * 20) / 1e6).items(): T[k] += x
            T["context"] = cached = total; ctx = total + out; begin = t
            for i, name, secs, since in ran:
                t = max(t, begin + secs * R.uniform(.5, 1.6) * 1000); bad = name == "Bash" and R.random() < .08; x = T["tools"].setdefault(name, [0, 0, 0.0]); x[0] += 1; x[1] += bad; x[2] += (t - since) / 1000
                ctx += R.randint(40, 5200); ev({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": i, "content": "[exit 1] 2 failed" if bad else "ok", "is_error": False}]}})
        T["working"] += t - t0; ev({"type": "result", "subtype": "success", "session_id": SID, "is_error": False, "result": "ok", "num_turns": n, "duration_ms": t - t0, "total_cost_usd": T["cost"], "modelUsage": {"claude-opus-5-6": {"contextWindow": 1000000}}})
        if m % 5 == 0: ev({"type": "rate_limit_event", "rate_limit_info": {"unifiedWindows": {"five_hour": {"utilization": .11 + m * .01, "resetsAt": 0}, "seven_day": {"utilization": .34}}}})
    T["elapsed"] = t; pathlib.Path(dest).write_text("\n".join(L) + "\n"); return T
def saved(sittings=(45,), how="--resume", cols=120, rows=50, design="cockpit"):
    """The conversation in tazuna's own folder, a recording for each sitting, opened by `how`; and what it adds up to."""
    h, p = home(); d = pathlib.Path(h) / ".local/share/tazuna/sessions"; d.mkdir(parents=True); log, S, now = [], [], int(time.time())
    for k, n in enumerate(sittings):
        rec = d / f"{now - 30000 + k * 14000}-api-gateway-{4242 + k}.jsonl"; S.append(record(rec, n, p, 40 + k, S[-1]["context"] if S else 0)); os.utime(rec, (now - 16000 + k * 9000,) * 2)
        log.append(json.dumps({"ts": now - 16000 + k * 9000, "meta": {"session_id": SID, "cwd": p, "recording": str(rec), "model": "claude-opus-5-6"}, "prompt": f"Step 1 of sitting {k + 1}", "messages": n}))
    (d.parent / "runs.jsonl").write_text("\n".join(log) + "\n")
    t = Term(h, p, *({"--resume": ["--resume", SID], "-c": ["-c"]}.get(how, [])), "--design", design, rows=rows, cols=cols, claude=True)
    t.until(["/ for commands"], 15); time.sleep(.5)
    if how == "/resume": t.say("/resume", .8); t.key("\r", .3)
    t.until(["Done "], 15); time.sleep(.6); t.t1 = time.time(); return t, S
def rail(t):
    """The rows beside the transcript, without their frame."""
    out = []
    for l in t.text().split("\n"):
        m = re.search(r"[│┤╮╯]([╭│├╰])(.*)([╮│┤╯])$", l)
        if m: out.append(m[2] if m[1] == "│" else m[1] + m[2])
    return out
UNIT = {"": 1, "k": 1e3, "M": 1e6, "B": 1e9}
def near(shown, true):
    """"127.1M" for 127,108,566: right to its last digit"""
    m = re.fullmatch(r"([\d.]+)([kMB]?)", shown); return bool(m) and abs(float(m[1]) * UNIT[m[2]] - true) <= UNIT[m[2]] * 10 ** -len(m[1].partition(".")[2]) * .51
def clock(s): x = [int(n) for n in s.split(":")]; return sum(n * 60 ** i for i, n in enumerate(reversed(x)))
def secs(s): m = re.fullmatch(r"<?([\d.]+)( s|m|h)", s); return float(m[1]) * {" s": 1, "m": 60, "h": 3600}[m[2]]
def figures(t, S, n, whole=True):
    """Each figure on screen against the totals."""
    r = rail(t); a = "\n".join(r); f = lambda p: (m := re.search(p, a)) and m.groups(); add = lambda k: sum(x[k] for x in S); now = add("elapsed") / 1000
    x = f(r"elapsed ([\d:]+)  working ([\d:]+)"); ck(f"{n}: elapsed and working {x}", x and -2 < clock(x[0]) - now < 60 and abs(clock(x[1]) - add("working") / 1000) < 2 + len(S), t)
    x = f(r"calls (\d+) "); ck(f"{n}: calls {x}", x and int(x[0]) == add("calls"), t); x = f(r"\$([\d.]+) on Claude plan   \$([\d.]+)/call"); ck(f"{n}: cost {x}", x and abs(float(x[0]) - add("cost")) < .006 and abs(float(x[1]) - add("cost") / add("calls")) < .006, t)
    x = f(r"↑ (\S+) sent  ↓ (\S+) out"); ck(f"{n}: sent and out {x}", x and near(x[0], add("sent")) and near(x[1], add("out")), t)
    x = f(r"context (\d+)%[^\n]*\n (\S+) of 1M"); ck(f"{n}: context {x}", x and near(x[1], S[-1]["context"]) and abs(int(x[0]) - S[-1]["context"] / 1e4) <= .51, t)
    x = f(r"cache read  (\S+) ([\d.]+)%   last (\d+)%"); ck(f"{n}: read from the cache {x}", x and near(x[0], add("read")) and near(x[1], 100 * add("read") / add("sent")), t)
    x = f(r"cache write (\S+)   (\d+) miss"); ck(f"{n}: written, and the misses that are some {x}, {add('misses')}", x and near(x[0], add("write")) and int(x[1]) == add("misses"), t)
    if not whole: return
    tools = {}
    for s in S:
        for k, v in s["tools"].items(): tools[k] = [p + q for p, q in zip(tools.get(k, [0, 0, 0.0]), v)]
    at = next((i for i, l in enumerate(r) if l.startswith("├ tools")), 0); end = next((i for i, l in enumerate(r) if l.startswith("├ files")), len(r)); seen = 0; bad = []; left = None
    for l in r[at + 1:end]:
        if m := re.match(r" \+(\d+) more   (\d+) calls?", l): left = (int(m[1]), int(m[2])); continue
        m = re.match(r" (.+?) +×(\d+) (✓|✗\d+) +(<?[\d.]+(?: s|m|h)) +(<?[\d.]+(?: s|m|h)) *$", l)
        if not m: bad.append(l); continue
        seen += int(m[2]); hit = [v for v in tools.values() if v[0] == int(m[2]) and (m[3] == "✓") == (v[1] == 0) and all(abs(secs(x) - y) <= .051 * {"s": 1, "m": 60, "h": 3600}[x[-1]] for x, y in ((m[4], v[2]), (m[5], v[2] / v[0])))]
        if not hit: bad.append(l)
    ck(f"{n}: each tool's calls, failures, time and average {bad[:2]}", at and not bad, t)
    ck(f"{n}: the tools left out are counted {left}", seen + (left[1] if left else 0) == sum(v[0] for v in tools.values()) and len(tools) == end - at - 1 - (1 if left else 0) + (left[0] if left else 0), t)
    files = set().union(*(s["files"] for s in S)); x = f(r" (\d+) files? \+\d+ −\d+"); shown = sum("src/part_" in l for l in r[end:]); more = f(r"files[\s\S]*\+(\d+) more"); ck(f"{n}: files {x}, {shown} by name, {more}", x and int(x[0]) == len({q.split('/')[-1] for q in files}) == (shown + int(more[0] if more else 0) or int(x[0])), t)
def long():
    def at(c, r):
        t, S = saved(cols=c, rows=r); n = f"400 calls, {c}x{r}"; figures(t, S, n); a = rail(t)
        ck(f"{n}: the parts in their order, each under a rule", [w for l in a if (w := (re.match(r"[╭├] (\w+)", l) or [0, 0])[1])] == ["session", "cost", "context", "tokens", "tools", "files"], t)
        ck(f"{n}: nothing runs into the frame or past it", all(len(l) and (l[0] in "╭├╰" or l[-1] == " ") for l in a) and not any(re.search(r"\d… *$|…$", l) for l in a), t); t.close()
    with concurrent.futures.ThreadPoolExecutor(3) as ex: list(ex.map(lambda a: at(*a), [(120, 26), (110, 34), (120, 44), (160, 44), (220, 64)]))
def sittings():
    def at(how):
        t, S = saved((12, 4), how, rows=46); figures(t, S, f"two sittings, {how}", False); t.close()
    with concurrent.futures.ThreadPoolExecutor(3) as ex: list(ex.map(at, ("--resume", "-c", "/resume")))
def first():     # nothing is known yet; then each part comes under those that are there
    t = X.start("--design", "cockpit", rows=40, cols=120); a = "\n".join(rail(t)); heads = lambda: [(i, m[1]) for i, l in enumerate(rail(t)) if (m := re.match(r"[╭├] (\w+)", l))]
    ck("empty: the session and its cost, no zeros and no \"none yet\"", [h[1] for h in heads()] == ["session", "cost"] and not re.search(r"\b0\b|none yet|no model calls", a), t); ck("empty: it says what comes", "Context, tokens, tools and files" in a, t)
    ck("empty: a model on this machine is no account with a balance", "on this machine" in a and "balance" not in a, t); seen = [heads()]; t.say("do tools", 0); end = time.time() + 12
    while time.time() < end and "All of it ran." not in t.text():
        h = heads()
        if h and h != seen[-1]: seen.append(h)
        time.sleep(.01)
    time.sleep(.3); seen.append(heads()); ck(f"first steps: no part moves as the next one comes {[len(h) for h in seen]}", all(b[:len(a)] == a for a, b in zip(seen, seen[1:])) and [h[1] for h in seen[-1]] == ["session", "cost", "context", "tokens", "tools"], t); t.close()
class Cached(X.Model):
    """"cache": a prompt read from the cache but for the first time; it waits, then writes for two seconds"""
    n = 0
    def do_POST(self):
        body = self.rfile.read(int(self.headers.get("Content-Length", 0))); self.rfile = __import__("io").BytesIO(body)
        if b'"cache ' not in body: return super().do_POST()
        Cached.n += 1; n = Cached.n; self.send_response(200); self.send_header("Content-Type", "text/event-stream"); self.send_header("Connection", "close"); self.end_headers(); sse = lambda o: (self.wfile.write(b"data: " + json.dumps(o).encode() + b"\n\n"), self.wfile.flush()); time.sleep(.8)
        for i in range(20): sse({"choices": [{"delta": {"content": f"word{i} "}}]}); time.sleep(.05)
        sse({"choices": [], "usage": {"prompt_tokens": 9000 + 300 * n, "completion_tokens": 160, "prompt_tokens_details": {"cached_tokens": 8900 + 300 * n if n > 1 else 0}}}); self.wfile.write(b"data: [DONE]\n\n"); self.wfile.flush(); self.close_connection = True
def flight():    # the cache's figures are of calls that ended: one that runs, or was stopped, is no lost cache
    t = X.start("--design", "cockpit", rows=40, cols=120); a = lambda: "\n".join(rail(t)); done = lambda k: [time.sleep(.05) for _ in range(160) if t.text().count("Done") < k]
    t.say("cache one", .1); done(1); time.sleep(.3); t.say("cache two", .1); done(2); time.sleep(.3); s = a(); ck("a call that ended: what it read from the cache", re.search(r"last 9\d%", s) and "miss" not in s.replace("cache miss  none", ""), t)
    t.say("cache three", .5); seen = []
    for _ in range(12): seen.append(a()); time.sleep(.08)
    ck("while a call runs: no miss, and the last one's share stays", all(re.search(r"last 9\d%", s) and not re.search(r"\d miss", s) for s in seen), t); ck("while a call runs: its wait, then its speed", any("waiting for first token" in s for s in seen) and any("t/s" in s for s in seen), t)
    done(3); time.sleep(.2); t.say("cache four", .1); t.until("word5 word6", 4); time.sleep(.2); n = t.text().count("word7"); t.key("\x1b", .7); s = a(); ck("a call that was stopped: no miss", re.search(r"last 9\d%", s) and not re.search(r"\d miss", s), t)
    t.say("cache five", .1); done(4); time.sleep(.5); s = a(); ck("and none after the next one", re.search(r"last 9\d%", s) and not re.search(r"\d miss", s), t); t.close()
def clicks():
    t, S = saved(cols=120, rows=34); lines = lambda: t.text().split("\n"); y = lambda w: next((i + 1 for i, l in enumerate(lines()) if w in l[82:]), 0)
    def click(w):
        if r := y(w): t.key(f"\x1b[<0;95;{r}M", .04); t.key(f"\x1b[<0;95;{r}m", .5)
        return t.text() if r else ""
    shown = [k for k in S[0]["tools"]]; s = click("more   "); ck("a click on \"+N more\" lists every tool", f"tools  {len(shown)}, {sum(v[0] for v in S[0]['tools'].values())} calls" in s and all(re.search(rf"^.*│ +{v[0]} +({v[1]}|-) .*│", s, re.M) for v in S[0]["tools"].values()), t); t.key("\x1b", .3)
    s = click("bash "); ck("a click on a tool lists its calls, in the units beside it", re.search(rf"bash ×{S[0]['tools']['Bash'][0]}  +[\d.]+m in all", s), t); t.key("\x1b", .3)
    s = click("sent  ↓"); ck("a click on the tokens lists the model's calls", f"model calls  {S[0]['calls']}" in s, t); t.key("\x1b", .3); s = click("on Claude plan"); ck("a click on the cost opens /usage", "your accounts" in s, t); t.key("\x1b", .4)
    s = click("files +"); ck("a click on the files opens the changes", "files changed" in s, t); t.key("\x1b", .4); t.key(f"\x1b[<35;112;{y('sent  ↓') + 2}M", .3); ck("the mouse over a bar names its call", re.search(r"#\d+ [\d.]+k? out  .*\d t/s +│", t.text()), t); t.close()
def switch():    # the line read stays through both designs, a narrower window and back
    def at(c, r, design):
        t, _ = saved(cols=c, rows=r, design=design); look = lambda: next((int(m[1]) for l in t.text().split("\n") if (m := re.search(r"Look (\d+):", l))), None)
        for _ in range(6): t.key("\x1b[5~", .12)
        was = look(); got = []
        for _ in range(4): t.key("\x14", .4); got.append(look())
        t.size(90, r, .5); got.append(look()); t.size(c, r, .5); got.append(look()); ck(f"switched while scrolled up, {design} {c}x{r}: {was} stays {got}", was and set(got) == {was}, t); t.close()
    with concurrent.futures.ThreadPoolExecutor(3) as ex: list(ex.map(lambda a: at(*a), [(120, 40, "zen"), (180, 38, "cockpit"), (100, 24, "cockpit")]))
CASES = {f.__name__: f for f in (long, sittings, first, flight, clicks, switch)}
def run(n):
    try: CASES[n]()
    except Exception as e: BAD.append(n); print(f"✗ {n}: {type(e).__name__} {e}", flush=True)
if __name__ == "__main__":
    t0 = time.time(); s = X.Server(("127.0.0.1", 1234), Cached); threading.Thread(target=s.serve_forever, daemon=True).start()
    with concurrent.futures.ThreadPoolExecutor(2) as ex: list(ex.map(run, sys.argv[1:] or CASES))
    print(f"{len(OK)} of {len(OK) + len(BAD)} passed, {time.time() - t0:.0f} s"); sys.exit(bool(BAD))
