#!/usr/bin/env python3
"""While the terminal works (review 43): long waits, retries and what gives up, answers that break off, several questions at once,
messages typed meanwhile, and what a stop leaves. The real program in a pty with a home folder of its own; `player.py` stands in
for claude's stream and a scripted server for a model on tazuna's own loop, so no account is used and nothing is paid.

  pip install pyte && cargo build
  BIN=target/debug/tazuna python3 desktop/review/working.py [case…]     # all: under a minute; SHOW=1 prints a failed screen

The cases `limits`, `breaks`, `held`, `stops` and `behind` hold port 1234 (LM Studio's) while they run.
"""
import concurrent.futures, json, pathlib, re, sys, threading, time
import welcome as W, transcript as X
from welcome import ck, OK, BAD
E, C3 = "\x1b", "\x03"
W.STUB = f"""#!/bin/sh
case "$1 $2" in "--version "*) echo "2.1.354 (Claude Code)";; "auth status") echo '{{"loggedIn": true, "authMethod": "claude.ai"}}';; *) exec "{sys.executable}" "{W.HERE}/player.py" "$@";; esac
"""
def claude(c=96, r=34, design="zen", mode="ask"): t = W.start("--design", design, "--mode", mode, rows=r, cols=c, claude=True); t.until(["for commands", "ready"], 10); time.sleep(.3); return t
def own(*a, c=96, r=30): return X.start(*a, rows=r, cols=c)
flat = lambda t: re.sub(r"\s+", " ", t.text().replace("│", " "))
def sees(t, name, *what, s=6):
    """Each of `what` on screen at once, within `s` seconds (a tuple: any of them)."""
    ok = lambda: all(any(x in flat(t) for x in (w if isinstance(w, tuple) else (w,))) for w in what); end = time.time() + s
    while not ok() and time.time() < end: time.sleep(.04)
    ck(name, ok(), t); return flat(t)
def left(t, name, what, s=2):
    """`what` leaves the screen within `s` seconds (a frame can be read while half of it is drawn)."""
    end = time.time() + s
    while what in t.text() and time.time() < end: time.sleep(.04)
    ck(name, what not in t.text(), t)
def each(f, items, n=6):
    with concurrent.futures.ThreadPoolExecutor(n) as ex: list(ex.map(f, items))
SPIN = re.compile("[⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏]")
def still(t, name): time.sleep(.3); ck(name, not SPIN.search(t.text()), t)
KINDS = [("rate_limit", "Claude is rate limiting this model"), ("overloaded", "Claude is overloaded"), ("server_error", "Claude failed (HTTP 500)"), ("unknown", "Claude did not answer in 1 min 30 s")]
def retries():
    def one(k):
        kind, say = k; t = claude(); t.say(f"retry {kind} 2 1.5", .1); sees(t, f"{kind}: said, the second try too", f"! {say} try 2 of 11 failed", "trying again in", "esc stops"); ck(f"{kind}: said once, not in the status too", flat(t).count("again in") == 1 and "retrying in" not in flat(t), t)
        s = sees(t, f"{kind}: answered", "Answered after 2 tries.", "✓ Done"); ck(f"{kind}: one quiet line is left", f"· {say} 2 tries failed" in s and "trying again" not in s, t); t.close()
    def up(d):
        t = claude(80, 24, d); t.say("fail overloaded 2 .4", .1); s = sees(t, f"gives up, {d}", "Claude is overloaded gave up after 3 tries", ("✗ Failed", "failed")); ck(f"gives up, {d}: no raw error", "API Error" not in s, t)
        t.say("retry overloaded 3 9", .1); sees(t, f"a long wait, {d}", "trying again in 9 s"); t.key(E, .1); s = sees(t, f"stopped in it, {d}", "■ Stopped", "1 try failed"); still(t, f"nothing spins after it, {d}"); t.close()
    def half(_):
        t = claude(); t.say("half", .1); sees(t, "half an answer", "The first half"); sees(t, "it breaks off: the half goes", "the connection to Claude failed try 1 of 11 failed"); ck("no half stays", "The first half" not in t.text(), t); sees(t, "the whole answer once", "The whole answer, once.", "✓ Done"); t.close()
    each(lambda f: f[0](f[1]), [*((one, k) for k in KINDS), (up, "zen"), (up, "cockpit"), (half, 0)])
def questions():
    def at(a):
        d, c, r = a; n = f"{d} {c}x{r}"; t = claude(c, r, d); t.say("ask 4", .1); s = sees(t, f"{n}: four at once", "Allow this command?", "go test ./...", "3 more"); time.sleep(.9)   # (a key in the first 0.6 s of a question does not count)
        t.key("y", .1); s = sees(t, f"{n}: the next, one less", "rm -rf build", "2 more"); time.sleep(1); t.key("n", .1); sees(t, f"{n}: and the next", "git push origin main")
        if r > 24: ck(f"{n}: each answer names its command", "allowed bash: go test ./..." in flat(t) and "declined bash: rm -rf build" in flat(t), t)
        ck(f"{n}: no row runs over", max(X.wide(l) for l in t.text().split("\n")) <= c, t); time.sleep(1); t.key(C3, .1); s = sees(t, f"{n}: ctrl-c stops all", ("■ Stopped", "stopped")); time.sleep(.4); s = flat(t)
        ck(f"{n}: no question is left, none declined by it", "Allow this command?" not in s and "declined bash: git push" not in s and "npm publish" not in s.split("Stopped")[-1], t); still(t, f"{n}: nothing spins"); t.close()
    def always(_):
        t = claude(); t.say("same 3", .1); sees(t, "three about one command", "2 more waiting"); time.sleep(1); t.key("a", .1); s = sees(t, "always answers all three", "Answers: yes, yes, yes.", "✓ Done"); ck("and says so once", s.count("allowed for this session: bash: go test ./... (2 more that waited with it)") == 1, t)
        t.say("gone 1.5", .1); sees(t, "a question", "Allow this command?", "make all"); sees(t, "claude takes it back", "Your hook answered.", "✓ Done"); left(t, "the box is the box again", "Allow this command?"); t.close()
    def agents(_):
        t = claude(); t.say("agent 2", .1); s = sees(t, "whose question it is", ("asked by the agent “look at part 1”", "asked by the agent “look at part 2”"), "1 more waiting", "1 step"); ck("one step, not 1 steps", "1 steps" not in s, t); time.sleep(1); t.key("y", .8); t.key("y", .1); sees(t, "both answered", "Both looked."); t.close()
    each(lambda f: f[0](f[1]), [*((at, a) for a in (("zen", 40, 24), ("zen", 60, 24), ("zen", 100, 34), ("cockpit", 40, 24), ("cockpit", 80, 30), ("cockpit", 120, 36))), (always, 0), (agents, 0)], 8)
def typed():
    def takes(d):
        t = claude(96, 36, d); t.say("tool 3", .5); [t.say(m, .15) for m in ("and the linter", "then the docs")]; s = sees(t, f"{d}: they wait, and it says when they go", "2 queued, Claude reads them after this step", "▎ then the docs"); ck(f"{d}: said once for both", s.count("queued,") == 1, t)
        ck(f"{d}: the command it runs, not thinking", ("running make all" if d == "zen" else "running bash") in s and "thinking" not in s, t); s = sees(t, f"{d}: taken into the turn, in order", "And about “and the linter”: noted.", "✓ Done"); a = [s.find(w) for w in ("▎ tool 3", "▎ and the linter", "▎ then the docs", "The build is through.")]; ck(f"{d}: the answer stands under them", a == sorted(a) and a[0] >= 0 and "queued," not in s, t)
        t.say("wait 1.5", .4); t.say("on its own", .1); sees(t, f"{d}: one waits", "queued, Claude"); sees(t, f"{d}: then its own turn", "You said: on its own"); ck(f"{d}: none left waiting", "queued," not in flat(t), t); t.close()
    def back(_):
        t = claude(); t.say("tool 9", .6); [t.say(m, .15) for m in ("one more", "and another")]; t.key("half typed", .2); t.key(E, .3); t.key(E, .1); s = sees(t, "a stop gives them back", "not sent, back in the box: one more", "■ Stopped"); ck("both in the box", "one more" in W.box(t) and "and another" in t.text().split("›")[-1], t); still(t, "nothing spins under stopped"); ck("the step reads as stopped", "■ stopped make all" in flat(t) and "0 lines" not in flat(t), t); t.close()
    def dies(_):
        t = claude(); t.say("die", .3); t.say("one that waited", .1); sees(t, "claude dies: it comes back", "claude exited (code 3)", "back in the box: one that waited"); time.sleep(.3); ck("in the box", "one that waited" in W.box(t), t); t.close()
    def silence(_):
        t = claude(); t.say("wait 34", 31); s = sees(t, "half a minute without a word is said", "no output for 3", "Working 3", s=4); t.key("hello", .3); sees(t, "typing is no output", "no output for 3"); t.close()
    each(lambda f: f[0](f[1]), [(takes, "zen"), (takes, "cockpit"), (back, 0), (dies, 0), (silence, 0)])
SEEN, TRIED, LOCK = [], {}, threading.Lock()
class Model(X.Model):
    """"err 429 2 [9]" refuses twice (Retry-After 9), "drop 2" hangs up twice, "cut 1" breaks off mid-answer, "end 1" ends it with no
    word that it is the end, "alive 32" sends keep-alives; "run a && b" calls bash for each, "then PATH" after a sleep writes a file"""
    def do_POST(self):
        ms = json.loads(self.rfile.read(int(self.headers.get("Content-Length", 0))) or b"{}").get("messages", []); last = next((m["content"] for m in reversed(ms) if m.get("role") == "user"), ""); last = last if isinstance(last, str) else " ".join(p.get("text", "") for p in last)
        routed, last = "code or general" in last.lower(), last.strip().split("\n")[-1]; w = last.split(); done = ms and ms[-1].get("role") == "tool"
        if routed: w = []
        with LOCK: SEEN.append(ms); k = TRIED[last] = TRIED.get(last, 0) + (not routed)
        def hang_up(): self.close_connection = True; self.connection.close()
        if w[:1] == ["err"] and k <= int(w[2]):
            d = json.dumps({"error": {"message": {429: "Rate limit reached", 503: "The server is overloaded"}.get(int(w[1]), "failed"), "type": "x"}}).encode(); self.send_response(int(w[1])); [self.send_header("Retry-After", w[3])] if len(w) > 3 else None
            self.send_header("Content-Type", "application/json"); self.send_header("Content-Length", str(len(d))); self.end_headers(); self.wfile.write(d); return
        if w[:1] == ["drop"] and k <= int(w[1]): return hang_up()
        self.send_response(200); self.send_header("Content-Type", "text/event-stream"); self.send_header("Connection", "close"); self.end_headers()
        def sse(o): self.wfile.write(b"data: " + json.dumps(o).encode() + b"\n\n"); self.wfile.flush()
        def call(i, name, a): sse({"choices": [{"delta": {"tool_calls": [{"index": i, "id": f"c{k}_{i}", "type": "function", "function": {"name": name, "arguments": json.dumps(a)}}]}}]})
        try:
            if routed: sse({"choices": [{"delta": {"content": "CODE"}}]})
            elif w[:1] in (["cut"], ["end"]) and k <= int(w[1]): sse({"choices": [{"delta": {"content": "This is the first half of an"}}]}); time.sleep(.5); self.wfile.flush(); return hang_up() if w[0] == "cut" else setattr(self, "close_connection", True)
            elif w[:1] == ["alive"]: [(self.wfile.write(b": processing\n\n"), self.wfile.flush(), time.sleep(.5)) for _ in range(int(w[1]) * 2)]; sse({"choices": [{"delta": {"content": "Here after all."}}]})
            elif w[:1] == ["run"] and not done: [call(i, "bash", {"command": c}) for i, c in enumerate(last[4:].split(" && "))]
            elif w[:1] == ["then"] and not done: call(0, "bash", {"command": "sleep 20"}); call(1, "write", {"path": w[1], "content": "after the stop"}); call(2, "bash", {"command": f"touch {w[1]}.2"})
            else: sse({"choices": [{"delta": {"content": f"All of it ran: {last}."}}]})
            sse({"choices": [], "usage": {"prompt_tokens": 1800, "completion_tokens": 80}}); self.wfile.write(b"data: [DONE]\n\n"); self.wfile.flush(); self.close_connection = True
        except OSError: pass
def limits():
    def slow(_): t = own(); t.say("err 429 2", .1); sees(t, "429: said and counted down", "the provider is rate limiting this model try 1 failed", "trying again in"); sees(t, "429: the second try", "try 2 failed"); sees(t, "429: answered", "All of it ran", "2 tries failed", s=14); t.close()
    def asked(_): t = own(); t.say("err 429 1 9", .1); sees(t, "Retry-After is kept to", "trying again in 9 s"); t.key(E, .1); sees(t, "stopped in the wait", "■ Stopped"); t.say("go on", .1); sees(t, "and on", "All of it ran: go on"); t.close()
    each(lambda f: f(0), [slow, asked])
def breaks():
    def one(m): t = own(); t.say(m, .1); s = sees(t, f"{m}: said in words", "the connection to the provider broke off try 1 failed"); ck(f"{m}: no system's words, no half", not re.search("Peer|io:|os error|first half", s), t); s = sees(t, f"{m}: the whole answer", "All of it ran", "✓ Done", s=9); ck(f"{m}: once", "first half" not in s, t); t.close()
    each(one, ["cut 1", "drop 1", "end 1"])
    # a server that never says its end is taken at its word the second time, and from there on at once
    t = own(); t.say("end 9", .1); sees(t, "a server that never says its end: believed", "This is the first half of an", "✓ Done", s=9); t.say("end 8", .1); s = sees(t, "and from then on", "✓ Done", s=9); ck("without another try", flat(t).count("1 try failed") == 1, t); t.close()
def held():
    t = own(); t.say("alive 33", 4); sees(t, "keep-alives: at work", "Working"); time.sleep(27); s = sees(t, "half a minute of them: the clock stays, and why", "Working 3", "waiting for the provider", "no output for 3", "esc stops"); sees(t, "then the answer", "Here after all.", s=8); t.close()
def stops():
    t = own("--mode", "full"); t.say("then after.txt", .1); sees(t, "the step at work and those behind it", "running sleep 20", "2 more"); time.sleep(.5); t.key(E, .1); sees(t, "stopped", "■ Stopped", "stopped sleep 20"); time.sleep(2.5); left = [f.name for f in pathlib.Path(t.p).iterdir() if "after" in f.name]; ck(f"no step starts after a stop: {left}", not left, t)
    t.say("go on", .1); sees(t, "on after a stop", "All of it ran: go on"); said = next((d for d in map(json.dumps, reversed(SEEN)) if "go on" in d), ""); ck("the model still knows the task and where it was stopped", "then after.txt" in said and "not run: the user stopped" in said and "The user stopped you here" in said, t); t.close()
    t = own("--mode", "ask"); t.say("run rm -rf a && rm -rf b", .1); sees(t, "it asks", "rm -rf a", "Allow this command?"); time.sleep(1); t.key(C3, .1); sees(t, "ctrl-c at a question", "■ Stopped"); time.sleep(.6); ck("the next call asks no more", "Allow this command?" not in t.text(), t); still(t, "nothing spins under it"); t.close()
def behind():
    t = own("--mode", "full"); t.say("run sleep 3", .6); [t.say(m, .15) for m in ("first after", "second after")]; s = sees(t, "own loop: they wait for the reply's end", "2 queued, they go after this reply"); ck("said once", s.count("queued,") == 1, t); s = sees(t, "each its own turn", "All of it ran: first after.", "All of it ran: second after.", s=9); t.close()
SERVED = ("limits", "breaks", "held", "stops", "behind"); CASES = {f.__name__: f for f in (retries, questions, typed, limits, breaks, held, stops, behind)}
def run(n):
    try: CASES[n]()
    except Exception as e: BAD.append(n); print(f"✗ {n}: {type(e).__name__} {e} line {e.__traceback__.tb_next and e.__traceback__.tb_next.tb_lineno}", flush=True)
if __name__ == "__main__":
    t0 = time.time(); names = sys.argv[1:] or list(CASES)
    if set(names) & set(SERVED): s = X.Server(("127.0.0.1", 1234), Model); threading.Thread(target=s.serve_forever, daemon=True).start()
    # (the two that wait half a minute beside the rest)
    long = [n for n in names if n in ("held", "typed")]; rest = threading.Thread(target=each, args=(run, long, 2)); rest.start(); each(run, [n for n in names if n not in long], 2); rest.join()
    print(f"{len(OK)} of {len(OK) + len(BAD)} passed, {time.time() - t0:.0f} s"); sys.exit(bool(BAD))
