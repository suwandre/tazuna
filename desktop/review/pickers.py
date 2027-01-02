#!/usr/bin/env python3
"""The terminal's pickers (review 41): /model, /effort, /login, /resume and /rewind by keys, by mouse and by both, from 40x12 to
200x50: what is marked is what the keys move, a click is on what it shows, a price is whole before it is confirmed, a key is
asked about before it is saved and can be taken out, and nothing typed lands somewhere else. The real program in a pty with a
home folder of its own (`welcome.py`'s terminal): no key or conversation of the user's is read, no model is paid.

  pip install pyte && cargo build
  BIN=target/debug/tazuna python3 desktop/review/pickers.py [case…]     # all: about half a minute; SHOW=1 prints a failed screen

A debug build only: it asks the stand-in here about every key (TAZUNA_TRY_KEY_AT). Holds port 1234 for the case `rewind`.
"""
import concurrent.futures, http.server, json, os, pathlib, re, sys, threading, time
import cockpit as K, transcript as X
from welcome import Term, ck, home, OK, BAD
SIZES = [(40, 12), (60, 20), (69, 24), (80, 24), (100, 30), (200, 50)]
BACK, UP, DOWN, RIGHT, LEFT, ESC, ENTER, CUT = "\x7f", "\x1b[A", "\x1b[B", "\x1b[C", "\x1b[D", "\x1b", "\r", "\x18"
ASKED = []
class Provider(http.server.BaseHTTPRequestHandler):
    """Every provider's list: sk-good is a key, sk-slow too after a second, sk-mute never hears; else 401. `Open`: anyone's."""
    anyone = False
    def log_message(self, *a): pass
    def do_GET(self):
        k = (self.headers.get("Authorization") or self.headers.get("x-api-key") or "").removeprefix("Bearer "); ASKED.append(k); time.sleep(1.2 if "slow" in k else .15)
        if "mute" in k: self.connection.close(); return
        self.send_response(200 if self.anyone or re.match("sk-(good|slow)", k) else 401); self.send_header("Content-Length", "2"); self.end_headers(); self.wfile.write(b"{}")
class Open(Provider): anyone = True
def serve(what): srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), what); srv.handle_error = lambda *a: None; threading.Thread(target=srv.serve_forever, daemon=True).start(); return f"http://127.0.0.1:{srv.server_port}"
AT, OPEN = serve(Provider), serve(Open)
def term(c, r, hp=None, design="zen", keys=None, **k):
    h, p = hp or home(); cfg = pathlib.Path(h) / ".config/tazuna"; cfg.mkdir(parents=True, exist_ok=True)
    if keys: (cfg / "keys.json").write_text(json.dumps(keys)); (cfg / "trusted-providers").write_text("api.deepseek.com\n")
    t = Term(h, p, "--design", design, *k.pop("args", ()), rows=r, cols=c, claude=True, env={"TAZUNA_TRY_KEY_AT": AT, **k.pop("env", {})}); t.h, t.p, t.cfg = h, p, cfg; t.until(["for commands"], 15); time.sleep(.4); return t
def opened(t, what, frame):
    t.say(what, .1); ok = t.until("╭ " + frame, 6); time.sleep(.45); return ok
rows = lambda t: t.text().split("\n")
def spot(t, what, nth=0, after=0):
    """Where `what` is on screen: column and row, from 1."""
    hits = [(l.index(what) + 1 + (sum(ord(c) > 0x2e80 for c in l[:l.index(what)])), y + 1) for y, l in enumerate(rows(t)) if what in l[after:] and l.index(what, after) >= 0]
    return hits[nth] if len(hits) > nth else None
def mouse(t, at, kind=0, up=True, wait=.3):
    if not at: return False
    x, y = at; t.key(f"\x1b[<{kind};{x};{y}M", .03)
    if up and kind == 0: t.key(f"\x1b[<{kind};{x};{y}m", wait)
    else: time.sleep(wait)
    return True
wheel = lambda t, at, down=True: mouse(t, at, 65 if down else 64, wait=.2)
def marked(t):
    """The rows marked as the picked one (both panes'), without the frame."""
    return [re.sub(r"\s+", " ", m).strip() for l in rows(t)[:-2] for m in re.findall(r"›([^│▍]*?)(?=│|$)", l) if "▍" not in l.split("›")[-1] and m.strip()]
def pane(t):
    """A picker's text without its frame; of /model's two panes the right one."""
    return [re.sub(r"│\s*$", "", l).split("│")[-1] for l in rows(t)]
squash = lambda t: re.sub(r"\s+", " ", " ".join(re.sub(r"[│╭╮╰╯]", " ", l) for l in rows(t)))
def each(f, what=SIZES, n=3):
    with concurrent.futures.ThreadPoolExecutor(n) as ex: list(ex.map(lambda a: f(*a), what))
def model():
    def at(c, r):
        n = f"/model {c}x{r}"; t = term(c, r, keys={"DEEPSEEK_API_KEY": "sk-stand-in"}); opened(t, "/model", "model"); two = c >= 74
        ck(f"{n}: opens on the provider in use", marked(t)[:1] and "Claude" in marked(t)[0], t); was = marked(t); t.key(DOWN, .25); now = marked(t)
        ck(f"{n}: ↓ moves what is marked {was[:1]} {now[:1]}", now and now[0].startswith("●") and now[0] != was[0], t); t.key(UP, .25); ck(f"{n}: ↑ moves it back", marked(t)[:1] == was[:1], t)
        t.key(RIGHT, .3); m = marked(t); ck(f"{n}: → goes to its models {m}", any(re.match(r"(Opus|Sonnet|Haiku|Fable)", x) for x in m), t); t.key(LEFT, .3); ck(f"{n}: ← back to the providers", any("Claude" in x for x in marked(t)), t)
        # a long search: its end in sight; every row names its provider, one model's under its name, no two rows alike
        t.key("deepseek v4 flash", .5); s = t.text(); ck(f"{n}: the search shows", "flash▍" in s, t); L = pane(t); heads = [i for i, l in enumerate(L) if re.search(r"^ +DeepSeek V4.*  \d+( providers)?\s*$", l)]
        ck(f"{n}: one model's providers stand under its name", heads, t); a = heads[0] + 1 if heads else 0; b = next((i for i in range(a, len(L)) if not L[i].strip() or i in heads), a); names = [re.split(r"\s{2,}", l.replace("›", " ").strip())[0] for l in L[a:b]]
        ck(f"{n}: at least {max(2, r // 5)} of them show: {len(names)}", len(names) >= max(2, r // 5), t); ck(f"{n}: each named, none twice {names}", names and all(names) and len(set(names)) == len(names), t); ck(f"{n}: the one that runs first", names[:1] == ["DeepSeek"], t)
        ck(f"{n}: its levels before it is picked", c < 60 or "effort low, high, max" in re.sub(r"\s+", " ", " ".join(L)), t); ck(f"{n}: the way out is told", "esc clears" in s, t); t.close()
    each(at)
def modelmouse():
    def at(c, r):
        n = f"/model by mouse {c}x{r}"; t = term(c, r, keys={"DEEPSEEK_API_KEY": "sk-stand-in"}); opened(t, "/model", "model"); two = c >= 74
        for _ in range(12):     # by the wheel over the providers until DeepSeek shows
            if spot(t, "● DeepSeek"): break
            wheel(t, spot(t, "providers") and (spot(t, "providers")[0], spot(t, "providers")[1] + 2))
        mouse(t, spot(t, "DeepSeek"), 35); mouse(t, spot(t, "● DeepSeek")); ck(f"{n}: a click marks a provider", any("DeepSeek" in x for x in marked(t)), t)
        if two: mouse(t, spot(t, "DeepSeek V4 Pro"))
        else: mouse(t, spot(t, "● DeepSeek")); ck(f"{n}: a second one goes into its models", bool(spot(t, "DeepSeek V4")) and not spot(t, "● DeepSeek"), t); mouse(t, spot(t, "DeepSeek V4 Pro"))
        m = [x for x in marked(t) if x.startswith("DeepSeek V4")]; ck(f"{n}: a click marks a model {m}", len(m) == 1, t); ck(f"{n}: and picks nothing yet", "╭ model" in t.text(), t)
        name = " ".join(m[0].split()[:4]) if m else ""; y = next((y for y, l in enumerate(rows(t)) if re.search(r"› DeepSeek V4 Pro", l)), None); at_ = y is not None and (rows(t)[y].index("› DeepSeek V4 Pro") + 4, y + 1)
        mouse(t, at_); ck(f"{n}: a click on the marked one goes on to its effort", "effort" in t.text() and "enter uses it" in t.text(), t); mouse(t, spot(t, "  max")); ck(f"{n}: a click marks a level", any(x.startswith("max") for x in marked(t)), t)
        mouse(t, spot(t, "› max")); time.sleep(.5); ck(f"{n}: and a second one takes it", "╭ model" not in t.text() and "DeepSeek" in rows(t)[0] + rows(t)[1], t)
        opened(t, "/model", "model"); mouse(t, (1, 1) if c > 44 else None); ck(f"{n}: a click outside closes it", c <= 44 or "╭ model" not in t.text(), t); t.close()
    each(at)
def effort():   # (Opus 5.6 starts at low since 0.15: the level below it is the first to pick)
    def at(c, r):
        n = f"/effort {c}x{r}"; t, _ = K.saved((20,), cols=c, rows=r, design="zen"); opened(t, "/effort", "model"); t.key(DOWN, .2); t.key(ENTER, .4); s = re.sub(r"\s+", " ", " ".join(pane(t))); price = re.search(r"≈\$[\d.]+ of plan usage", s)
        ck(f"{n}: the price is whole before the second enter", "Enter again to switch" in s and price, t); ck(f"{n}: every level is there", all(re.search(rf"[› ] {l}\b", t.text()) for l in ("low", "medium", "high", "xhigh", "max")), t)
        t.key(DOWN, .2); ck(f"{n}: another level takes the question back", "Enter again" not in squash(t), t); t.key(ESC, .3); ck(f"{n}: esc changes nothing", " low " in t.text().split("\n")[0] + " " and "╭ model" not in t.text(), t); t.close()
    each(at, [(40, 12), (60, 20), (80, 24), (100, 30)])
def listen():
    """/listen: who can listen to recordings, by the providers there are a key for; off and on are kept; a number names one of the
    list that was shown. (A pick plays a real test sound: bench/hearing does that.)"""
    def at(c, r, keys):
        n = f"/listen {c}x{r}{' keys' if keys else ''}"; t = term(c, r, keys=keys); kept = lambda: json.loads((t.cfg / "ears.json").read_text()) if (t.cfg / "ears.json").exists() else None
        opened(t, "/listen 1", "listen"); ck(f"{n}: no number counts before the list was seen", "This is the list" in squash(t) and kept() is None, t); t.key(ESC, .4)
        opened(t, "/listen", "listen"); s = squash(t); ck(f"{n}: what it is for", "Claude and most other models cannot hear." in s, t)
        if keys: ck(f"{n}: who can, how well, for how much", re.search(r"1 GPT-6\.3 Astra through \w+ 31 of 32 details right, (about|under) \$[\d.]+ a recording", s), t)
        else: ck(f"{n}: nobody can: how to get one", "/login adds one" in s, t)
        t.key(ESC, .4); ck(f"{n}: esc closes it", "╭ listen" not in t.text(), t)
        opened(t, "/listen on", "listen"); ck(f"{n}: on is kept, and nobody listens yet", kept() == {"on": True} and "Nobody listens to recordings yet" in squash(t), t); t.key(ESC, .4)
        opened(t, "/listen 99", "listen"); ck(f"{n}: a number that is not there", "There is no 99 in the list." in squash(t), t); t.key(ESC, .4)
        opened(t, "/listen off", "listen"); ck(f"{n}: off is kept", kept() == {"on": False} and "cannot hear" in squash(t), t); t.close()
    each(at, [(40, 24, None), (80, 24, None), (100, 34, {"OPENROUTER_API_KEY": "sk-stand-in"}), (200, 50, {"OPENROUTER_API_KEY": "sk-stand-in"})])
def login():
    kept = lambda t: json.loads((t.cfg / "keys.json").read_text()) if (t.cfg / "keys.json").exists() else {}
    trusts = lambda t: (t.cfg / "trusted-providers").read_text().split() if (t.cfg / "trusted-providers").exists() else []
    def page(t, key=None):
        opened(t, "/login", "login"); t.key("deepseek", .3); t.key(ENTER, .4)
        if key: t.key(key, .15); t.key(ENTER, .05)
    def at(c, r):
        n = f"/login {c}x{r}"; t = term(c, r); page(t); s = squash(t); ck(f"{n}: what a key allows is said before it is typed", "will see the code" in s and "api.deepseek.com" in s and re.search(r"readable by you only|for you only", s), t)
        t.key("sk-bad-stand-in", .15); t.key(ENTER, .05); t.until("refused", 4); time.sleep(.1); s = squash(t); ck(f"{n}: a refused key is not saved, and it says so", "refused this key: not saved" in s and not kept(t) and not trusts(t), t); ck(f"{n}: the page stays, its field empty", "log in to DeepSeek" in s and "•" not in s, t)
        t.key("sk-good-stand-in", .15); t.key(ENTER, .05); t.until("accepted the key", 4); ck(f"{n}: a key that is accepted is saved, and it says so", kept(t).get("DEEPSEEK_API_KEY") == "sk-good-stand-in" and "accepted the key" in squash(t) and trusts(t) == ["api.deepseek.com"], t)
        opened(t, "/login", "login"); s = t.text(); ck(f"{n}: the provider stands under yours, marked", s.index("yours") < s.index("› DeepSeek") < s.index("more providers"), t)
        t.key(CUT, .3); ck(f"{n}: ctrl-x asks first", "Remove DeepSeek's key" in squash(t) and "enter removes it" in t.text() and kept(t), t); t.key(ESC, .3); ck(f"{n}: esc keeps it", kept(t) and "╭ login" in t.text(), t)
        t.key(CUT, .3); mouse(t, spot(t, "DeepSeek ")); ck(f"{n}: a click is no yes", kept(t) and "Remove DeepSeek" not in squash(t), t); t.key(CUT, .3); t.key(ENTER, .4)
        ck(f"{n}: enter removes it, and its host is trusted no more", not kept(t) and not trusts(t) and "no longer sees your code" in squash(t), t); ck(f"{n}: the row says so", re.search(r"› DeepSeek +not log", t.text()), t)
        ck(f"{n}: no key was ever on screen", b"stand-in" not in t.raw, t); t.close()
    each(at)
    def more(what):
        t = term(100, 30, env={"OPENAI_API_KEY": "sk-env"} if what == "env" else {"TAZUNA_TRY_KEY_AT": OPEN} if what == "open" else {})
        if what == "slow":
            page(t, "sk-slow-one"); t.until("asking DeepSeek", 2); ck("/login: while it is asked, it says so", "asking DeepSeek" in t.text(), t); t.key(ENTER, .05); t.key(ESC, .1); time.sleep(1.6); ck("/login: esc while it is asked: nothing saved", not kept(t) and "accepted" not in t.text(), t)
            t.key(ESC, .2); t.key(ESC, .2); page(t, "sk-slow-one"); time.sleep(.2); t.key("-more", .1); time.sleep(1.6); ck("/login: a key that changed since is not saved by the first one's answer", not kept(t) and "log in to DeepSeek" in t.text(), t)
        if what == "mute": page(t, "sk-mute"); t.until("not checked", 5); ck("/login: nobody answers: saved, and said", kept(t) and "didn't answer" in squash(t), t)
        if what == "open": page(t, "sk-open-list"); t.until("logged in", 5); ck("/login: a list anyone may read says nothing about the key: saved, no word of it", kept(t) and "accepted" not in t.text() and "not checked" not in t.text(), t)
        if what == "odd":
            for key, why in (("two words", "no spaces"), ("https://x.example", "an address")):
                page(t, key); time.sleep(.4); ck(f"/login: {why}: said on the page, nobody asked", why in squash(t) and "log in to DeepSeek" in t.text() and key not in ASKED and not kept(t), t); t.key(ESC, .2); t.key(ESC, .1); t.key(ESC, .2)
            page(t); t.key(ENTER, .3); ck("/login: enter with no key: said on the page", "paste the key" in squash(t).split("╰")[0] and "log in to DeepSeek" in t.text(), t)
        if what == "env": opened(t, "/login", "login"); t.key("openai", .3); t.key(CUT, .3); ck("/login: a key of the environment is not ours to remove", "Remove" not in t.text(), t); ck("/login: it is among yours", t.text().index("yours") < t.text().index("› OpenAI"), t)
        if what == "link": page(t); (pathlib.Path(t.h) / "stub/asked").unlink(missing_ok=True); mouse(t, spot(t, "https://platform")); f = pathlib.Path(t.h) / "stub/asked"; any(f.exists() or time.sleep(.1) for _ in range(30)); ck("/login: a click on the address opens it", f.exists() and "platform.deepseek.com" in f.read_text(), t); mouse(t, (1, 1)); ck("/login: a click outside keeps a page", "log in to DeepSeek" in t.text(), t); t.key(ESC, .3); mouse(t, (1, 1)); ck("/login: and closes the list", "╭ login" not in t.text(), t)
        if what == "mouse":
            opened(t, "/login", "login"); mouse(t, spot(t, "OpenRouter")); ck("/login: a click marks a provider", any(x.startswith("OpenRouter") for x in marked(t)), t); mouse(t, spot(t, "OpenRouter")); ck("/login: a second one opens its page", "log in to OpenRouter" in t.text(), t); t.key(ESC, .2)
            wheel(t, spot(t, "OpenRouter")); ck("/login: the wheel moves on", marked(t) and "OpenRouter" not in marked(t)[0], t)
        t.close()
    each(lambda w: more(w), [("slow",), ("mute",), ("open",), ("odd",), ("env",), ("link",), ("mouse",)], 4)
TITLES = ["Move the retry limit", "Why does the login test fail?", "Add a dark theme", "Rename the queue worker", "Look at the upload test", "Write the release notes", "Search without accents", "設定ページの説明", "Split the billing module", "Remove old flags", "Speed up the start page", "Fix the time zone"]
SID = lambda i: f"{i:08x}-0000-4222-8333-444455556666"
def many(h, p, pins=(), projects=()):
    d = pathlib.Path(h) / ".local/share/tazuna"; (d / "sessions").mkdir(parents=True, exist_ok=True); now, log, names = int(time.time()), [], {}
    for i in reversed(range(len(TITLES))):
        sid = SID(i); rec = d / f"sessions/{now - i * 5000}-{i}.jsonl"; rec.write_text("\n".join(json.dumps(x) for x in ({"t": 0, "prompt": "", "effort": "medium", "model": "claude-opus-5-6", "cwd": p}, {"t": 5, "e": {"type": "harness_user", "text": TITLES[i]}})) + "\n")
        log.append(json.dumps({"ts": now - i * 5000 - 60, "meta": {"session_id": sid, "cwd": p, "recording": str(rec), "model": "claude-opus-5-6"}, "prompt": TITLES[i]}))
        if i in pins: names[sid] = {"folder": p, "pinned": (now - 100 + pins.index(i)) * 1000}
        for name, ids in projects:
            if i in ids: names.setdefault(sid, {}).update(project=name, folder=p)
    (d / "runs.jsonl").write_text("\n".join(log) + "\n"); (d / "conversations.json").write_text(json.dumps(names)); return d
def resume():
    names = lambda t: json.loads((t.d / "conversations.json").read_text())
    def go(c, r, pins=(8, 4), projects=(), design="zen"):
        h, p = home(); d = many(h, p, pins, projects); t = term(c, r, (h, p), design); t.d = d; opened(t, "/resume", "resume"); return t
    def at(c, r):
        n = f"/resume {c}x{r}"; t = go(c, r); s = t.text(); g = lambda w: s.index(w) if w in s else 10**6
        ck(f"{n}: the pinned ones on top, in the order they were pinned", g("pinned") < g("Split the") < g("Look at the") < g("newest first") < g("Move the"), t); ck(f"{n}: every key is told", all(w in squash(t) for w in ("remove", "rename", "move", "find", "fresh", "enter opens", "esc closes")) and re.search(r"p (un)?pin", squash(t)), t)
        t.key(DOWN, .15); t.key(DOWN, .15); t.key("p", .4); sid = SID(0); ck(f"{n}: p pins, and the mark goes with it", names(t).get(sid, {}).get("pinned", 0) > 0 and any("Move the" in x for x in marked(t)) and t.text().index("› ") < t.text().index("newest first"), t)
        t.key("p", .4); ck(f"{n}: p again takes it off", names(t)[sid]["pinned"] == 0 and any("Move the" in x for x in marked(t)) and t.text().index("› ") > t.text().index("newest first"), t); t.close()
    each(at)
    def more(what):
        t = go(100, 30, projects=[("billing", (2, 8)), ("search", (6,))] if what == "projects" else ())
        if what == "projects": s = t.text(); ck("/resume: pinned, then its projects, then the rest", s.index("pinned") < s.index("│ billing") < s.index("Add a dark") < s.index("│ search") < s.index("not in a project"), t); ck("/resume: a pinned one stands once", s.count("Split the billing") == 1, t)
        if what == "naming":
            t.key("r", .2); t.key("New name", .2); was = marked(t); wheel(t, spot(t, "Move the")); mouse(t, spot(t, "Move the")); mouse(t, (1, 1)); ck("/resume: a name being typed: the wheel and a click change nothing", marked(t) == was and "New name" in t.text(), t); t.key(ENTER, .3)
            ck("/resume: the name lands on the one it was typed for", names(t)[SID(8)].get("title") == "New name" and sum("title" in v for v in names(t).values()) == 1, t)
        if what == "filing": t.key("m", .2); t.key("\x1b[200~Invoices\x1b[201~", .3); ck("/resume: a paste goes into the project being typed", "project: Invoices" in t.text(), t); t.key(ENTER, .3); ck("/resume: and it is filed there", names(t)[SID(8)].get("project") == "Invoices", t)
        if what == "mouse":
            mouse(t, spot(t, "Rename the queue")); ck("/resume: a click marks a conversation", any("Rename the queue" in x for x in marked(t)) and "╭ resume" in t.text(), t); wheel(t, spot(t, "Rename the queue")); ck("/resume: the wheel moves on", not any("Rename the queue" in x for x in marked(t)), t)
            mouse(t, spot(t, "設定")); mouse(t, spot(t, "設定")); time.sleep(.5); ck("/resume: a second click opens it", f"resumed session {SID(7)[:8]}" in t.text(), t); opened(t, "/resume", "resume"); mouse(t, (1, 1)); ck("/resume: a click outside closes it", "╭ resume" not in t.text(), t)
        if what == "drag": a, b = spot(t, "Rename the queue"), spot(t, "Add a dark"); was = marked(t); mouse(t, a, up=False); t.key(f"\x1b[<0;{b[0]};{b[1]}m", .3); ck("/resume: let go on another row: no click", marked(t) == was, t)
        if what == "find": t.key("/", .2); t.key("the", .3); ck("/resume: a search keeps the pinned ones first", t.text().index("pinned") < t.text().index("newest first"), t); t.key("zzz", .3); ck("/resume: nothing found is said", "no conversation matches" in t.text(), t)
        if what == "remove": t.key("d", .4); ck("/resume: d removes, u is offered", "Split the billing module" not in "".join(rows(t)[:-3]) and "u puts it back" in t.text(), t); t.key("u", .4); ck("/resume: u puts it back on top", "Split the" in marked(t)[0], t)
        t.close()
    each(lambda w: more(w), [("projects",), ("naming",), ("filing",), ("mouse",), ("drag",), ("find",), ("remove",)], 4)
def rewind():
    def at(c, r):
        n = f"/rewind {c}x{r}"; t = X.start(rows=r, cols=c)
        for i in range(3): t.say(f"message number {i}", .1); t.until("Done", 10); time.sleep(.5)
        if not opened(t, "/rewind", "rewind"): ck(f"{n}: opens", False, t); return t.close()
        s = squash(t); ck(f"{n}: what each key undoes is told", all(w in s for w in ("files + conversation", "f files", "c conversation", "esc closes")), t); mouse(t, spot(t, "1. message")); m = marked(t); ck(f"{n}: a click marks a message", any("message number 0" in x for x in m), t)
        mouse(t, spot(t, "1. message")); ck(f"{n}: a second click undoes nothing", "╭ rewind" in t.text() and any("message number 0" in x for x in marked(t)), t); t.key(ESC, .3); ck(f"{n}: esc leaves it all", "╭ rewind" not in t.text() and "message number 2" in t.text(), t); t.close()
    each(at, [(40, 14), (60, 20), (100, 30)])
CASES = {f.__name__: f for f in (model, modelmouse, effort, listen, login, resume, rewind)}
def run(n):
    try: CASES[n]()
    except Exception as e: BAD.append(n); print(f"✗ {n}: {type(e).__name__} {e} line {e.__traceback__.tb_next and e.__traceback__.tb_next.tb_lineno}", flush=True)
if __name__ == "__main__":
    t0 = time.time()
    names = sys.argv[1:] or list(CASES); first = [n for n in names if n != "rewind"]
    with concurrent.futures.ThreadPoolExecutor(2) as ex: list(ex.map(run, first))
    if "rewind" in names:       # alone: any other start would find its server
        s = X.Server(("127.0.0.1", 1234), X.Model); threading.Thread(target=s.serve_forever, daemon=True).start(); run("rewind"); s.shutdown(); s.server_close()
    print(f"{len(OK)} of {len(OK) + len(BAD)} passed, {time.time() - t0:.0f} s"); sys.exit(bool(BAD))
