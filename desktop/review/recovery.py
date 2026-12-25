#!/usr/bin/env python3
"""What is left when something breaks off (review 46): tazuna killed, closed or left while a model works or keeps it waiting, a
message that could not be sent, and the ways out. The real program in ptys with a home folder of its own and a scripted model
server on a port nobody else uses, which answers with what the conversation it was sent holds. No real provider, no paid model.

  pip install pyte && cargo build
  BIN=target/debug/tazuna python3 desktop/review/recovery.py [case…]     # a debug build; all: half a minute; SHOW=1 prints a failed screen
"""
import concurrent.futures, hashlib, http.server, json, os, pathlib, re, signal, sys, threading, time
import welcome
from welcome import Term, ck, home, box, OK, BAD
LAST, TRIED, LOCK = {}, {}, threading.Lock()   # by model: what the last request held; the messages that have been asked once
class Server(http.server.BaseHTTPRequestHandler):
    """"steps N": N commands, one a request, then an answer; "steps N hang": no answer after them; "hang": none at all; "first try": none the first time;
    "long": 60 paragraphs; "refuse": HTTP 400; else what the conversation holds"""
    protocol_version = "HTTP/1.1"
    def log_message(self, *a): pass
    def do_GET(self):
        b = json.dumps({"data": [{"id": "stand-in-1"}, {"id": "stand-in-2"}]}).encode(); self.send_response(200); self.send_header("Content-Length", str(len(b))); self.end_headers(); self.wfile.write(b)
    def do_POST(self):
        q = json.loads(self.rfile.read(int(self.headers.get("Content-Length", 0))) or b"{}"); ms = q.get("messages", []); tx = lambda m: m["content"] if isinstance(m.get("content"), str) else " ".join(p.get("text", "") for p in m.get("content") or [])
        us = [i for i, m in enumerate(ms) if m.get("role") == "user"]; last = tx(ms[us[-1]]) if us else ""; route = "CODE or GENERAL" in last; ran = sum(m.get("role") == "tool" for m in ms[us[-1] if us else 0:])
        with LOCK: LAST[q.get("model")] = ms
        if "refuse" in last and not route: self.send_response(400); b = b'{"error":{"message":"no such thing"}}'; self.send_header("Content-Length", str(len(b))); self.end_headers(); self.wfile.write(b); return
        n = re.search(r"steps (\d+)", last); more = n and not route and ran < int(n[1])
        with LOCK: new = "first try" in last and not route and not TRIED.get(last) and TRIED.setdefault(last, True)
        if ("hang" in last or new) and not route and not more:
            try: self.connection.settimeout(30); self.connection.recv(1)
            except OSError: pass
            self.close_connection = True; return
        self.send_response(200); self.send_header("Content-Type", "text/event-stream"); self.send_header("Connection", "close"); self.end_headers()
        def sse(o): self.wfile.write(b"data: " + json.dumps(o).encode() + b"\n\n"); self.wfile.flush()
        if more: sse({"choices": [{"delta": {"tool_calls": [{"index": 0, "id": f"c{time.time_ns()}", "type": "function", "function": {"name": "bash", "arguments": json.dumps({"command": f"echo step {ran + 1} >> made.txt && echo did step {ran + 1}"})}}]}}]})
        else:
            if "long" in last and not route: [sse({"choices": [{"delta": {"content": f"Paragraph {i}: what a reader is in the middle of, some lines of it so that it wraps at the column's edge as an answer does.\n\n"}}]}) for i in range(60)]
            said = [tx(ms[i]).strip().split("\n")[0][:40] for i in us]; tools = sum(m.get("role") == "tool" for m in ms)
            sse({"choices": [{"delta": {"content": "CODE" if route else f"I know of {tools} steps and: {' / '.join(said)}."}}]})
        sse({"choices": [], "usage": {"prompt_tokens": 900, "completion_tokens": 20}}); self.wfile.write(b"data: [DONE]\n\n"); self.wfile.flush(); self.close_connection = True
class Srv(http.server.ThreadingHTTPServer):
    def handle_error(self, *a): pass
S = Srv(("127.0.0.1", 0), Server); URL = f"http://127.0.0.1:{S.server_address[1]}/v1"; threading.Thread(target=S.serve_forever, daemon=True).start()
VAR = "TAZUNA_MODEL_SERVER_" + hashlib.sha256(URL.encode()).hexdigest().upper()
def place():
    h, p = home(files=1); d = pathlib.Path(h, ".local/share/tazuna/model-servers"); d.mkdir(parents=True)
    d.joinpath(VAR + ".json").write_text(json.dumps({"name": "Stand In", "url": URL, "key": "", "models": ["stand-in-1", "stand-in-2"], "efforts": ["low", "high"]})); return h, p
def term(hp, *a, at=None, rows=34, cols=100, env=None, wait="Stand In", **k):
    t = Term(hp[0], at or hp[1], *a, rows=rows, cols=cols, env={"HTTPS_PROXY": "http://127.0.0.1:9", "NO_PROXY": "127.0.0.1,localhost", **(env or {})}, **k); t.until(wait, 15); time.sleep(.4); return t
def first(hp, *a, **k): return term(hp, "--model", "stand-in-1", "--mode", "full", *a, **k)
def say(t, s, reply=None, s_=12): t.say(s, .1); return t.until(reply, s_) if reply else None
flat = lambda t: re.sub(r"[\s│▎]+", " ", t.text())
def ends(t, s=5):   # until the program is gone; what it said as it ended, after its last screen
    t0 = time.time()
    while not t.dead and time.time() - t0 < s: time.sleep(.02)
    d = time.time() - t0; out = re.sub(r"\x1b\[[0-9;?]*[a-zA-Z]|\x1b\][^\x07\x1b]*(\x07|\x1b\\)", "", t.raw[-900:].decode("utf8", "ignore")); t.close(); return d, out
def shut(t, s=5):   # its window closed for real, the terminal's other side gone: how it ended (below 0: by that signal; None: it did not)
    t.closing = True; time.sleep(.1); os.close(t.fd); t0 = time.time()
    while time.time() - t0 < s:
        p, st = os.waitpid(t.pid, os.WNOHANG)
        if p: return os.waitstatus_to_exitcode(st)
        time.sleep(.02)
    os.kill(t.pid, signal.SIGKILL); os.waitpid(t.pid, 0); return None
def family(pid):   # it and everything it started
    ps = [tuple(map(int, l.split())) for l in os.popen("ps -Ao pid=,ppid=")]; out = [pid]
    for p in out: out += [c for c, up in ps if up == p]
    return out
def all_gone(t):   # the power gone: nothing of it gets to say goodbye
    for p in family(t.pid):
        try: os.kill(p, signal.SIGKILL)
        except ProcessLookupError: pass
    t.close()
def again(hp, *a, **k): t = term(hp, "-c", *a, **k); t.until("continued from here", 10); time.sleep(.3); return t
def power():
    hp = place(); a = first(hp); say(a, "say one", "I know of"); a.say("steps 3 hang", .1); a.until("did step 3", 8); time.sleep(.5); all_gone(a)
    b = again(hp); s = flat(b); ck("everything killed after three steps: the run is cut off, not failed", "✗ Cut off" in s and "✗ Failed" not in s, b); ck("nothing in the box: it had begun", "steps 3" not in box(b), b)
    b.say("go on", .1); b.until("I know of 3 steps", 6); ck("go on: the model knows what it had done", "I know of 3 steps and: say one / steps 3 hang / go on" in flat(b), b); ck("the files are as it left them", open(hp[1] + "/made.txt").read().split("\n")[:3] == ["step 1", "step 2", "step 3"], b); b.close()
def waits():
    def one(how):
        hp = place(); a = first(hp); say(a, "say one", "I know of"); a.say("hang on this, please", 1); a.key("half a thought", .2)
        if how == "ctrl-d": a.key("\x15", .1); a.key("\x04", .1); d, out = ends(a); ck(f"{how} while it waits for the model: left at once ({d:.1f} s)", d < 2); ck(f"{how}: it says the message comes back", "your last message was not answered: back in the box when you resume" in out)
        elif how == "/exit": a.key("\x15", .1); a.say("/exit", .1); d, out = ends(a); ck("/exit while it waits: left at once", d < 2 and "tazuna -c" in out)
        elif how == "closed": os.kill(a.pid, signal.SIGHUP); ck("the terminal closed: it ends", ends(a)[0] < 3)
        elif how == "window": code = shut(a); ck(f"its window closed: it ends, and not as a crash ({code})", code is not None and code >= 0); how = "closed"
        else: a.close()
        b = again(hp); b.until("back in the box", 5); time.sleep(.2); s = flat(b); ck(f"{how}: the message is in the box again", "hang on this, please" in box(b) or "hang on this, please" in s.split("continued from here")[-1], b)
        ck(f"{how}: and why", ("your last message was not answered: it is back in the box" if how != "closed" else "what was not answered or not sent is back in the box") in s, b)
        if how == "closed": ck("closed: the draft with it", "half a thought" in s.split("continued from here")[-1], b)
        ck(f"{how}: how it ended", ("■ Stopped" if how != "killed" else "✗ Cut off") in s, b); b.key("\x15" * 3, .2); b.say("say two", .1); b.until("one / say two", 6); ck(f"{how}: and it goes on", "say one / say two" in flat(b), b); b.close()
        c = again(hp); ck(f"{how}: once", "hang on" not in box(c) and "back in the box" not in flat(c), c); c.close()
    with concurrent.futures.ThreadPoolExecutor(5) as ex: list(ex.map(one, ("ctrl-d", "/exit", "closed", "window", "killed")))
def begun():
    hp = place(); a = first(hp); say(a, "say one", "I know of"); a.say("steps 2 hang", .1); a.until("did step 2", 8); time.sleep(.3); a.key("\x04", .1); d, out = ends(a); ck("left after two steps: nothing comes back", "back in the box" not in out)
    b = again(hp); ck("and the box is empty", "steps 2" not in box(b) and "back in the box" not in flat(b), b); b.close()
    hp = place(); a = first(hp); a.say("hang from the start", 1); all_gone(a); b = first(hp); b.key("\x1b[A", .3); ck("killed in the very first message: ↑ has it", "hang from the start" in box(b), b); b.close()
def beside():
    hp = place(); a = first(hp); say(a, "say one", "I know of"); a.say("hang on this, please", 1); a.say("then the docs", .5); b = again(hp); time.sleep(1.2); s = flat(b)
    ck("opened beside a window that waits: its messages stay its own", "hang on this" not in box(b) and "then the docs" not in box(b) and "back in the box" not in s, b); ck("its run is no failure here", "Cut off" not in s and "Failed" not in s and "at work in another window" in s, b)
    sid = json.loads(open(hp[0] + "/.local/share/tazuna/runs.jsonl").readline())["meta"]["session_id"]; task = pathlib.Path(hp[0], "task.md"); task.write_text("say two"); c = Term(hp[0], hp[1], "--run", str(task), "--resume", sid, "--model", "stand-in-1", rows=20, cols=100, env={"NO_PROXY": "127.0.0.1,localhost"}, theme=None); d, _ = ends(c, 10)
    ck("--run on it at the same time: refused, and why", "at work in another window: run this when its reply is done" in flat(c), c); a.close(); b.close()
def refused():
    hp = place(); a = first(hp); a.say("/jira T-1 and then fix it", .8); ck("a ticket that can't be read: the message is still in the box", "/jira T-1 and then fix it" in box(a), a); a.close()
    hp = place(); c = pathlib.Path(hp[0], ".config/tazuna"); c.mkdir(parents=True, exist_ok=True); c.joinpath("spend-cap").write_text("1"); d = pathlib.Path(hp[0], ".local/share/tazuna"); d.joinpath("runs.jsonl").write_text(json.dumps({"ts": int(time.time()), "cost_usd": 5, "prompt": "x", "meta": {"claude_version": None, "session_id": "own-x", "cwd": "/x"}}) + "\n")
    a = Term(hp[0], hp[1], "--provider", URL, "--key-env", "STAND_IN_KEY", "--price", "1,0.1,4", "--model", "stand-in-1", "--data", "any", rows=30, cols=100, env={"STAND_IN_KEY": "sk-stand-in-x", "HTTPS_PROXY": "http://127.0.0.1:9", "NO_PROXY": "127.0.0.1,localhost"}); a.until("Stand In", 15); time.sleep(.5); a.say("main.rs: say one of these", 1); s = flat(a)
    ck("at the spend cap: not sent, and the message is still in the box", "at your cap" in s and "main.rs: say one of these" in box(a), a); a.key("\x15", .1); a.key("\x1b[A", .2); ck("and in ↑ once", "main.rs: say one of these" in box(a), a); a.close()
def esc(t):   # and until what it closes is gone (the next key right behind it would read as Alt with that key)
    t.key("\x1b", .3); end = time.time() + 4
    while ("╭ " in t.text() or "for commands" not in box(t)) and time.time() < end: time.sleep(.05)
def ways_out():
    def one(w):
        hp = place(); a = first(hp); a.key(w, .3)
        if w == "/exit": ck("/exit is in the menu, with what it does", "Leave tazuna" in a.text(), a)
        a.key("\r", .1); d, out = ends(a, 3); ck(f"“{w}” leaves", a.dead and d < 2)
    with concurrent.futures.ThreadPoolExecutor(4) as ex: list(ex.map(one, ("/exit", "/quit", "exit", "quit")))
    hp = place(); a = first(hp); a.key("/ex", .3); s = a.text(); ck("/ex and enter is still /explorer", s.find("/explorer") < s.find("/exit"), a); esc(a); a.say("/keys", .1); a.until("╭ keys", 5); ck("/keys says how to leave", "ctrl-d, /exit" in a.text() or a.key("\x1b[6~", .4) or "ctrl-d, /exit" in a.text(), a)
    esc(a); say(a, "how do I exit vim", "I know of"); ck("the word in a message is no way out", "how do I exit vim" in a.text() and not a.dead, a); a.close()
CASES = {f.__name__: f for f in (power, waits, begun, beside, refused, ways_out)}
if __name__ == "__main__":
    pick = [CASES[a] for a in sys.argv[1:]] or list(CASES.values()); t0 = time.time()
    def one(f):
        try: f()
        except Exception as e: ck(f"{f.__name__}: ran to its end ({type(e).__name__}: {e})", False)
    with concurrent.futures.ThreadPoolExecutor(5) as ex: list(ex.map(one, pick))
    print(f"recovery: {len(OK)} of {len(OK) + len(BAD)} passed, {time.time() - t0:.0f} s"); sys.exit(bool(BAD))
