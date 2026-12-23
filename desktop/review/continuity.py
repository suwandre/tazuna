#!/usr/bin/env python3
"""One conversation in more than one place (review 45): two terminals on it at once, one that crashes, one opened from another
folder, a model or level picked after the last message, /desktop, and the start screen's last conversation. The real program in
ptys with a home folder of its own and a scripted model server on a port nobody else uses, which answers with every message it
was sent, so a turn that got lost shows. No real provider, no paid model, no desktop app (a stand-in notes that it was asked).

  pip install pyte && cargo build
  BIN=target/debug/tazuna python3 desktop/review/continuity.py [case…]     # a debug build; all: half a minute; SHOW=1 prints a failed screen
"""
import concurrent.futures, hashlib, http.server, json, os, pathlib, re, signal, sys, threading, time
import welcome
from welcome import Term, ck, home, box, OK, BAD
class Server(http.server.BaseHTTPRequestHandler):
    """Answers "I have: one, two" from the messages it got; "slow" in the last one: over 3 seconds"""
    protocol_version = "HTTP/1.1"
    def log_message(self, *a): pass
    def do_GET(self):
        b = json.dumps({"data": [{"id": "stand-in-1"}, {"id": "stand-in-2"}]}).encode(); self.send_response(200); self.send_header("Content-Length", str(len(b))); self.end_headers(); self.wfile.write(b)
    def do_POST(self):
        q = json.loads(self.rfile.read(int(self.headers.get("Content-Length", 0))) or b"{}"); tx = lambda m: m["content"] if isinstance(m.get("content"), str) else " ".join(p.get("text", "") for p in m.get("content") or [])
        said = [w for m in q.get("messages", []) if m.get("role") == "user" for w in re.findall(r"say (\w+)", tx(m))]; last = tx(q["messages"][-1]); route = "CODE or GENERAL" in last
        self.send_response(200); self.send_header("Content-Type", "text/event-stream"); self.send_header("Connection", "close"); self.end_headers()
        def sse(o): self.wfile.write(b"data: " + json.dumps(o).encode() + b"\n\n"); self.wfile.flush()
        words = "CODE" if route else f"I have: {', '.join(said)}. On {q.get('model')} at {q.get('reasoning_effort', 'no level')}."
        if "slow" in last and not route:
            for _ in range(6): sse({"choices": [{"delta": {"content": "One moment. "}}]}); time.sleep(.5)
        sse({"choices": [{"delta": {"content": words}}]}); sse({"choices": [], "usage": {"prompt_tokens": 900, "completion_tokens": 20}}); self.wfile.write(b"data: [DONE]\n\n"); self.wfile.flush(); self.close_connection = True
class Srv(http.server.ThreadingHTTPServer):
    def handle_error(self, *a): pass
S = Srv(("127.0.0.1", 0), Server); URL = f"http://127.0.0.1:{S.server_address[1]}/v1"; threading.Thread(target=S.serve_forever, daemon=True).start()
VAR = "TAZUNA_MODEL_SERVER_" + hashlib.sha256(URL.encode()).hexdigest().upper()
def place():
    h, p = home(files=1); d = pathlib.Path(h, ".local/share/tazuna/model-servers"); d.mkdir(parents=True)
    d.joinpath(VAR + ".json").write_text(json.dumps({"name": "Stand In", "url": URL, "key": "", "models": ["stand-in-1", "stand-in-2"], "efforts": ["low", "high"]})); os.mkdir(h + "/elsewhere"); return h, p
def term(hp, *a, at=None, rows=32, cols=100, env=None, wait="Stand In", **k):
    t = Term(hp[0], at or hp[1], *a, rows=rows, cols=cols, env={"HTTPS_PROXY": "http://127.0.0.1:9", "NO_PROXY": "127.0.0.1,localhost", **(env or {})}, **k); t.until(wait, 15); time.sleep(.4); return t
def first(hp, *a, **k): return term(hp, "--model", "stand-in-1", "--effort", "low", *a, **k)
def say(t, s, reply=None, s_=12): t.say(s, .1); return t.until(reply, s_) if reply else None
flat = lambda t: re.sub(r"[\s│▎]+", " ", t.text())
def settled(t):   # what is on screen once it has stood still for a moment
    s = None
    while s != (s := t.text()): time.sleep(.3)
    return s
ids = lambda hp: [json.loads(l)["meta"]["session_id"] for l in open(hp[0] + "/.local/share/tazuna/runs.jsonl")]
def quit(t):   # ctrl-d, and what it says as it ends
    t.key("\x04", .1); end = time.time() + 5
    while not t.dead and time.time() < end: time.sleep(.05)
    out = t.raw[-600:].decode("utf8", "ignore"); t.close(); return out
def twice():
    hp = place(); a = first(hp); say(a, "say one", "I have: one."); b = term(hp, "-c"); ck("a second terminal opens it as it is", "say one" in b.text() and "stand-in-1" in b.text(), b)
    say(b, "say two", "I have: one, two."); t0 = time.time(); a.until("I have: one, two.", 6); ck(f"what ended in the second shows in the first by itself ({time.time() - t0:.1f} s)", "I have: one, two." in a.text() and time.time() - t0 < 3, a)
    ck("and says where from", "The last message came in from another window" in a.text(), a); say(a, "say three", "I have: one, two, three."); ck("the first goes on after it, nothing lost", "I have: one, two, three." in a.text(), a)
    b.until("two, three.", 6); ck("and back", "I have: one, two, three." in b.text(), b)
    for t in (a, b): t.key("\x1b[O", .1)
    a.key("half a thought", .2); say(b, "say four", "three, four."); a.until("three, four.", 6); ck("a draft in the box stays there", "half a thought" in box(a) and "three, four." in a.text(), a)
    a.key("\x15", .1); b.key("\x15", .1); a.say("say five", 0); b.say("say six", 0); time.sleep(5); s = flat(a) + flat(b); ck("two sent in the same moment: neither is lost", all(w in s for w in ("five", "six")) and len(ids(hp)) >= 5, a)
    ck("one conversation all along", len(set(ids(hp))) == 1, a); out = quit(a); ck("leaving counts this sitting from its start", re.search(r"tazuna   [4-6] turns", out), None); b.close()
def busy():
    hp = place(); a = first(hp); say(a, "say one", "I have: one."); b = term(hp, "-c"); b.say("slow, say two", 0); a.until("at work in another window", 4); ck("a reply on its way in the second is said in the first", "This conversation is at work in another window. Its reply shows here when it ends." in flat(a), a)
    a.say("say three", .5); ck("a message there waits in the box, with the reason", "say three" in box(a) and "not sent, back in the box" in flat(a) and "▎ say three" not in a.text(), a)
    a.until("I have: one, two.", 8); ck("the reply comes, the draft stays", "I have: one, two." in a.text() and "say three" in box(a), a); ck("and the lines about waiting are gone", "at work" not in flat(a) and "not sent" not in flat(a), a)
    a.key("\r", .1); a.until("two, three.", 8); ck("enter sends it after that reply", "I have: one, two, three." in a.text(), a); a.close(); b.close()
def reading():
    hp = place(); a = first(hp, rows=16)
    for w in ("one", "two", "three", "four"): say(a, f"say {w}", f"{w}. On")
    b = term(hp, "-c"); a.key("\x1b[5~", .3); a.key("\x1b[5~", .5); was = settled(a); say(b, "say five", "four, five."); time.sleep(2.2); ck("scrolled up, the page under your eyes stays", a.text() == was, a)
    a.key("\x1b[6~", .1); a.key("\x1b[6~", .1); a.key("\x1b[6~", .1); a.until("four, five.", 5); ck("back at the end, it is there", "four, five." in flat(a), a); a.close(); b.close()
def crash():
    hp = place(); a = first(hp); say(a, "say one", "I have: one."); b = term(hp, "-c"); b.say("slow, say two", 1.2); a.until("at work in another window", 4); b.close(); a.until("say two", 8)
    ck("the second killed in the middle of a reply: its message shows in the first", "say two" in a.text() and "at work" not in flat(a), a); say(a, "say three", "say three", 4); a.until("three. On", 8); ck("and the conversation goes on here", "three. On" in flat(a), a); a.close()
def folder():
    hp = place(); a = first(hp); say(a, "say one", "I have: one."); quit(a); sid = ids(hp)[0]
    b = term(hp, "--resume", sid, at=hp[0] + "/elsewhere"); s = flat(b); ck("--resume from another folder: in the conversation's own", "working in ~/api-gateway, this conversation's folder" in s and "I have: one." in s, b); say(b, "say two", "one, two."); cw = json.loads(open(hp[0] + "/.local/share/tazuna/runs.jsonl").readlines()[-1])["meta"]["cwd"]
    ck("and works there", cw == hp[1], b); quit(b); b = term(hp, "--resume", sid[:9], at=hp[0] + "/elsewhere"); ck("by the first letters of its id too", "one, two." in b.text(), b); quit(b)
    b = term(hp, "--resume", "own-nope", at=hp[1], wait="no conversation"); ck("an id nobody knows", "no conversation own-nope: tazuna -c goes on with the last one of a folder, and /resume lists them" in flat(b), b); b.close()
    os.rename(hp[1], hp[0] + "/moved"); b = term(hp, "--resume", sid, at=hp[0] + "/elsewhere"); ck("its folder gone: said, and it goes on", "this conversation's folder is gone (~/api-gateway): working in ~/elsewhere" in flat(b), b); b.close()
    log = pathlib.Path(hp[0], ".local/share/tazuna/runs.jsonl"); r = json.loads(log.read_text().splitlines()[0]); r["meta"].update(session_id="5f0c-claude", model="claude-opus-5-5", provider=None, key_env=None); log.write_text(json.dumps(r) + "\n")
    b = term(hp, "--resume", "5f0c", at=hp[0] + "/elsewhere", wait="Claude goes on"); ck("a Claude conversation whose folder is gone: why it can't", "this conversation ran in ~/api-gateway, which cannot be opened" in flat(b) and "Claude goes on with it only there" in flat(b), b); b.close()
def picks():
    hp = place(); a = first(hp); say(a, "say one", "at low"); a.say("/effort high", .5); quit(a); a = term(hp, "-c"); say(a, "say two", "one, two."); ck("a level picked after the last message is kept", "one, two. On stand-in-1 at high" in flat(a), a)
    a.say("/model", .8); a.key("stand-in-2", .4); a.key("\r", .5); a.key("\r", .1); ck("(another model picked)", a.until("continues on Stand In 2", 4), a); quit(a); a = term(hp, "-c"); say(a, "say three", "three. On"); ck("so is another model, the conversation with it", "one, two, three. On stand-in-2" in flat(a), a); a.close()
def start():
    hp = place(); a = first(hp); ck("a folder's first start names no last conversation", "Last here" not in a.text(), a); say(a, "say one and fix the parser", "I have: one."); quit(a)
    a = first(hp); a.until("Last here", 3); s = a.text(); ck("the next one says what was going on", "Last here, just now: say one and fix the parser" in s, a); rows = [i for i, l in enumerate(s.split("\n")) if "/resume" in l or "Last here" in l]; ck("under the commands that go on with it", len(rows) == 2 and rows[0] < rows[1], a)
    a.key("hello", .2); ck("typing leaves it", "Last here" in a.text(), a); a.key("\x15", .1); say(a, "say two", "I have: two."); ck("gone with the first message", "Last here" not in a.text(), a); a.close()
    a = first(hp, rows=14); ck("not where it doesn't fit", "Last here" not in a.text(), a); a.close(); a = first(hp, cols=60, rows=30); a.until("Last here", 3); ck("60 columns: one line", sum("Last here" in l for l in a.text().split("\n")) == 1, a); a.close()
def desktop():
    hp = place(); app = pathlib.Path(hp[0], "app"); welcome.stand_in(app, "#!/bin/sh\necho asked >> \"$HOME/app-asked\"\n"); at = pathlib.Path(hp[0], ".config/tazuna/desktop/open.json"); env = {"TAZUNA_DESKTOP_APP": str(app)}; 
    def got():
        try: return json.loads(at.read_text())
        except OSError: return dict.fromkeys(("id", "dir", "mode", "model", "effort", "url", "key_env"), "nothing handed over")
    asked = lambda: pathlib.Path(hp[0], "app-asked").read_text().count("asked") if pathlib.Path(hp[0], "app-asked").exists() else 0
    def hand(n, want):   # the n-th /desktop: the app asked, then what it says (the last one's words are still on screen as it begins)
        a.say("/desktop", .1); end = time.time() + 6
        while asked() < n and time.time() < end: time.sleep(.03)
        a.until(want, 3); return got()
    a = first(hp, env=env); a.say("/mode", .4); a.say("/copy", .4); ck("no command of tazuna's own is unknown before the first message", "unknown command" not in a.text(), a); v = hand(1, "opened the desktop app in this folder"); ck("/desktop before the first message: a new one there, on this model", v["id"] is None and (v["dir"], v["model"], v["effort"], v["url"], v["key_env"]) == (hp[1], "stand-in-1", "low", URL, VAR) and "opened the desktop app in this folder" in a.text(), a)
    say(a, "say one", "I have: one."); a.say("/mode plan", .9); v = hand(2, "what you send there shows here too"); ck("after it: this conversation, its folder and mode", (v["id"], v["dir"], v["mode"]) == (ids(hp)[0], hp[1], "plan") and "opened in the desktop app: what you send there shows here too" in a.text(), a)
    a.say("/mode full", .9); v = hand(3, "what you send there shows here too"); ck("full access isn't handed over", v["mode"] == "auto", a); ck("the app was asked each time", asked() == 3, a); a.close()
    a = term(hp, "-c", env={"TAZUNA_DESKTOP_APP": "/usr/bin/false"}); at.unlink(); a.say("/desktop", .1); a.until("not found", 5); ck("no app: said, and nothing left behind", "not found" in a.text() and not at.exists(), a); a.close()
CASES = {f.__name__: f for f in (twice, busy, reading, crash, folder, picks, start, desktop)}
if __name__ == "__main__":
    pick = [CASES[a] for a in sys.argv[1:]] or list(CASES.values()); t0 = time.time()
    def one(f):
        try: f()
        except Exception as e: ck(f"{f.__name__}: ran to its end ({type(e).__name__}: {e})", False)
    with concurrent.futures.ThreadPoolExecutor(5) as ex: list(ex.map(one, pick))
    print(f"continuity: {len(OK)} of {len(OK) + len(BAD)} passed, {time.time() - t0:.0f} s"); sys.exit(bool(BAD))
