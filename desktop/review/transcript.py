#!/usr/bin/env python3
"""The terminal's transcript (review 39): long tables, lists in lists, code in code, long commands, steps opened by a click, a
question about a script, /diff under the user's own git settings, and where the terminal's cursor rests. The real program in a
pty with a home folder of its own and a scripted model (`welcome.py`'s terminal): nothing of the user's is read, no model is paid.

  pip install pyte && cargo build
  BIN=target/debug/tazuna python3 desktop/review/transcript.py [case…]     # all: about half a minute; SHOW=1 prints a failed screen

Holds port 1234 (LM Studio's, where tazuna looks for a local server) while it runs.
"""
import concurrent.futures, http.server, json, os, re, subprocess, sys, threading, time, unicodedata
import welcome
from welcome import Term, ck, home, box, OK, BAD
CELLS = [["Service", "Owner", "Language", "Deploys per week", "Error budget left", "Last incident", "Notes"],
         ["api-gateway", "Platform", "Rust", "14", "62.5%", "2026-11-02", "Rate limits moved to the edge; the old `X-RateLimit` header stays until March"],
         ["billing-worker", "Payments", "Go", "3", "97.1%", "none", "Retries are idempotent since the ledger change"],
         ["search-indexer", "Discovery", "Python", "9", "12.0%", "2026-12-14", "Rebuilds the whole index on schema change, takes 40 min"]]
line = lambda c: "| " + " | ".join(c) + " |"
SHOW = {
    "tables": "Here is how they compare.\n\n" + "\n".join([line(CELLS[0]), "|---|---|---|---:|---:|---|---|", *map(line, CELLS[1:])]) + "\n\n| Command | What it does |\n|---|---|\n| `ps aux \\| grep node` | finds node<br>and itself |\n\nName | Size\n--- | ---\nleft | 10 KB\n\nEnd of it.",
    "lists": "1. Read the config\n   - from `~/.config/app.toml` first, and when it is missing from the environment, where every variable starts with `APP_`\n     - `APP_PORT`\n   - then the defaults\n2. Start the server\n\n   The server binds before it drops its rights, so a low port works.\n\n   ```sh\n   app serve --port 80\n   ```\n\n10) A tenth step\n+ plus bullet\n\t- tab-nested bullet\n\n> - a quoted bullet\n>\n> > a nested quote that is long enough to wrap onto a second row so that the bar has to go on beside it\n\nEnd of it.",
    "code": "````md\n# Title\n\n```js\nlet a = 1;\n```\n````\n\n~~~py\nx = 1\n~~~\n\n***both*** and _it_ and snake_case_name, <https://example.com/x>, https://example.com/a_(b).\n\n![a chart of latency](https://example.com/c.png)\n\nEnd of it."}
SCRIPT = "python3 - <<'PY'\n" + "".join(f"step_{i} = load('part-{i}.json')  # reads part {i} and checks it\n" for i in range(1, 30)) + "import shutil; shutil.rmtree('./build-folder')\nPY"
SHOW["rows"] = "\n\n".join(f"Paragraph {i} says something." for i in range(1, 60)) + "\n\nEnd of it."
sh = lambda c: ["bash", {"command": c}]
DO = {"tools": [[sh("echo one\necho two\necho three")], [sh('for i in $(seq 1 60); do echo "row $i of the output"; done')], [["read", {"path": "f0.rs"}], sh("ls /nope/nope; exit 3")]],
      "one": [[sh("echo said by the only step")]], "script": [[sh(SCRIPT)]]}
class Model(http.server.BaseHTTPRequestHandler):
    """"show NAME" streams a reply, "slow NAME" slowly; "do NAME" makes its calls, a list for each turn"""
    protocol_version = "HTTP/1.1"
    def log_message(self, *a): pass
    def do_GET(self):
        b = json.dumps({"data": [{"id": "mock-coder-7b"}, {"id": "mock-chat-3b"}]}).encode(); self.send_response(200); self.send_header("Content-Length", str(len(b))); self.end_headers(); self.wfile.write(b)
    def do_POST(self):
        ms = json.loads(self.rfile.read(int(self.headers.get("Content-Length", 0))) or b"{}").get("messages", []); n = 0
        last = next((m["content"] for m in reversed(ms) if m.get("role") == "user"), ""); last = last if isinstance(last, str) else json.dumps(last)
        for m in reversed(ms):
            if m.get("role") == "user": break
            n += m.get("role") == "assistant"
        self.send_response(200); self.send_header("Content-Type", "text/event-stream"); self.send_header("Connection", "close"); self.end_headers()
        def sse(o): self.wfile.write(b"data: " + json.dumps(o).encode() + b"\n\n"); self.wfile.flush()
        def say(s, k=60, dt=.002):
            for i in range(0, len(s), k): sse({"choices": [{"delta": {"content": s[i:i + k]}}]}); time.sleep(dt)
        do, show = re.search(r"\bdo (\w+)", last), re.search(r"\b(show|slow) (\w+)", last)
        if "code or general" in last.lower(): say("CODE")
        elif do and n < len(DO[do[1]]):
            for i, (name, args) in enumerate(DO[do[1]][n]): sse({"choices": [{"delta": {"tool_calls": [{"index": i, "id": f"c{n}_{i}", "type": "function", "function": {"name": name, "arguments": json.dumps(args)}}]}}]})
        elif show: say(SHOW[show[2]], *((int(os.environ.get("CHUNK", 12)), .1) if show[1] == "slow" else ()))
        else: say("All of it ran.")
        sse({"choices": [], "usage": {"prompt_tokens": 1800, "completion_tokens": 80}}); self.wfile.write(b"data: [DONE]\n\n"); self.wfile.flush(); self.close_connection = True
class Server(http.server.ThreadingHTTPServer):
    def handle_error(self, *a): pass
def start(*a, h=None, cwd=None, **k):
    h, p = h or home(); t = Term(h, cwd or p, "--model", "mock-coder-7b", *a, **k); t.h, t.p = h, p; t.until(["Mock Coder", "mock-coder"], 15); time.sleep(.3); return t
def say(t, what, end="End of it."): t.say(what, .1); t.until("Done", 15); t.until(end, 3); time.sleep(.25); return t.text()
def top(t):
    for _ in range(20):
        if " above (wheel" not in t.text(): return
        t.key("\x1b[5~", .12)
def click(t, what, wait=.4):
    y = next((i + 1 for i, l in enumerate(t.text().split("\n")) if what in l), None)
    if y: t.key(f"\x1b[<0;12;{y}M", .04); t.key(f"\x1b[<0;12;{y}m", wait)
    return bool(y)
wide = lambda s: sum(2 if unicodedata.east_asian_width(c) in "WF" else 1 for c in s)
rest = lambda t: (t.screen.cursor.x, t.screen.cursor.y, "".join(t.screen.buffer[t.screen.cursor.y][x].data for x in range(t.screen.cursor.x, t.cols)).rstrip())
def tables():
    words = {w for r in CELLS for c in r for w in c.replace("`", "").split()}
    def at(design, w):
        t = start("--design", design, rows=100, cols=w); s = say(t, "show tables"); got = set(s.replace("│", " ").split()); n = f"tables, {design} at {w}"
        ck(f"{n}: no word is cut {sorted(words - got)[:4]}", words <= got, t); ck(f"{n}: no rule or mark as written", "---|" not in s and "`" not in s and "<br>" not in s and "\\|" not in s, t)
        ck(f"{n}: a pipe in code, a line break, no outer pipes", "ps aux | grep node" in s and re.search(r"and itself", s) and re.search(r"left +10 KB", s), t)
        ck(f"{n}: columns where they fit, else a block a row", bool(re.search(r"api-gateway +Platform", s)) == (w >= 100) and bool(re.search(r"Service +api-gateway", s)) == (w < 100), t); t.close()
    with concurrent.futures.ThreadPoolExecutor(3) as ex: list(ex.map(lambda a: at(*a), [("zen", 40), ("zen", 60), ("zen", 100), ("zen", 200), ("cockpit", 50), ("cockpit", 80)]))
def lists():
    t = start(rows=70, cols=80); s = say(t, "show lists"); l = [x[2:] for x in s.split("\n")]; has = lambda *w: all(any(x == y for x in l) for y in w)
    ck("lists: each level under its text", has("1. Read the config", "     • APP_PORT", "   • then the defaults", "2. Start the server", "10) A tenth step", "• plus bullet", "    • tab-nested bullet"), t)
    ck("lists: a wrapped row starts under its first", has("     environment, where every variable starts with APP_"), t); ck("lists: more of an item, and its code, stand in it", has("   The server binds before it drops its rights, so a low port works.", "    app serve --port 80"), t)
    ck("lists: quotes hold lists and quotes", has("▎ • a quoted bullet") and sum(x.startswith("▎ ▎ ") for x in l) == 2, t); t.close()
def code():
    t = start(rows=60, cols=80); s = say(t, "show code"); l = [x[2:] for x in s.split("\n")]
    ck("code: a fence in a fence stays one block", " ```js" in l and " let a = 1;" in l and s.count("── md") == 1 and "── js" not in s, t); ck("code: tildes are a fence", "── py" in s and "~~~" not in s, t)
    ck("marks: none left as written", "both and it and snake_case_name, https://example.com/x, https://example.com/a_(b)." in " ".join(s.split()) and "a chart of latency" in s and "![" not in s and "!a chart" not in s, t); t.close()
def tools():
    t = start(rows=44, cols=100); shut = say(t, "do tools", "All of it ran."); ck("steps: each by its file or command, shut, the failure marked", all(re.search(w, shut) for w in (r"✓ ran +echo one", r"✓ ran +for i in", r"⌁ read +f0\.rs", r"✗ ran +ls /nope/nope")) and "row 1 of" not in shut and "echo two" not in shut, t)
    click(t, "echo one"); s = t.text(); ck("steps: a click on one shows its other lines and what it said, where it stands", "echo two" in s and "echo three" in s and re.search(r"▎ three", s) and "row 1 of" not in s, t); click(t, "echo one"); ck("steps: a second click shuts it", "echo two" not in t.text(), t)
    click(t, "for i in"); t.key("\x1b[5~", .2); t.key("\x1b[5~", .2); a = t.text(); t.key("\x1b[6~", .3); b = t.text(); t.key("\x1b[6~", .3); c = t.text()
    ck("steps: a long output is there to its last row", "row 1 of the output" in a + b and "row 60 of the output" in b + c and "click to show" not in a + b + c, t)
    top(t); click(t, "for i in"); ck("steps: and shuts again", "row 60" not in t.text() and "for i in" in t.text(), t)
    t.key("\x0f", .4); top(t); s = t.text(); ck("ctrl-o: every step, twenty rows of an output, and where the rest is", "echo three" in s and "row 20 of" in s and "+40 lines, click to show" in s and "row 21 of" not in s, t); t.close()
    t = start(rows=30, cols=100); say(t, "do one", "All of it ran."); click(t, "echo said"); ck("steps: a run of one opens to what it said", re.search(r"▎ said by the only step", t.text()), t); t.close()
def question():
    def at(design, w, r):
        t = start("--mode", "ask", "--design", design, rows=r, cols=w); t.say("do script", .1); t.until("Allow this command?", 10); time.sleep(.4); s = t.text(); n = f"question, {design} {w}x{r}"
        ck(f"{n}: the script's last line is on screen", "shutil.rmtree(" in s.replace("\n", ""), t); ck(f"{n}: the box says that it goes on", "all of it is above" in s, t); ck(f"{n}: each line on a row of its own", "<<'PY'⏎" in s and "⏎ step" not in s.split("Allow this command?")[-1], t)
        ck(f"{n}: the cursor is at the question", rest(t)[2].startswith("? Allow this command?"), t)
        seen = s
        for _ in range(40):
            t.key("\x1b[5~", .08); seen += t.text()
            if "do script" in t.text(): break
        ck(f"{n}: every line can be read before the answer", all(f"part-{i}.json" in seen for i in range(1, 30)), t)
        t.key("\x1b[6~" * 40, .3); t.key("n", .5); s = t.text(); ck(f"{n}: declined, the step folds to its first line", "Allow this command?" not in s and "rmtree" not in s, t); t.close()
    with concurrent.futures.ThreadPoolExecutor(3) as ex: list(ex.map(lambda a: at(*a), [("zen", 90, 34), ("zen", 60, 20), ("cockpit", 110, 34)]))
def diffs():
    def at(name, cfg, sub):
        hp = home(); h, p = hp; body = "".join(f"line {i}\n" for i in range(1, 30)); w = lambda f, b: open(f"{p}/{f}", "w").write(b)
        ext = h + "/ext.sh"; open(ext, "w").write("#!/bin/sh\necho EXTERNAL\n"); os.chmod(ext, 0o755); open(h + "/.gitconfig", "w").write(cfg.replace("@EXT@", ext))
        os.mkdir(p + "/src"); w("src/old_name.rs", body); w("src/keep.rs", body); w("über name.txt", "a\n"); w("gone.txt", "x\ny\n"); e = {"HOME": h, "PATH": "/usr/bin:/bin"}
        g = lambda *a: subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", *a], cwd=p, env=e, capture_output=True); g("add", "-A"); g("commit", "-qm", "two")
        t = start(h=hp, cwd=p + ("/src" if sub else ""), rows=30, cols=110); say(t, "hi", "All of it ran.")
        g("mv", "src/old_name.rs", "src/new_name.rs"); w("src/new_name.rs", body + "one more\n"); w("src/keep.rs", body.replace("line 5\n", "line five\n")); w("über name.txt", "a\nb\n"); os.remove(p + "/gone.txt"); w("fresh.md", "# new\ntext\n"); open(p + "/pic.png", "wb").write(bytes(range(256)))
        t.say("/diff", .1); t.until("files changed", 8); time.sleep(.3); s = t.text(); n = f"/diff, {name}"
        ck(f"{n}: a rename is one file, names are whole", "6 files changed" in s and "+5 −3" in s and "über name.txt" in s and "src/new_name.rs" in s and not re.search(r"│[› ]+ src/old_name", s), t)
        seen = [s]
        for f in ("gone.txt", "pic.png", "src/keep.rs", "src/new_name.rs", "über name.txt"): t.key("\x1b[B", .1); t.until(f"› {f}", 3); time.sleep(.12); seen.append(t.text())
        want = [("new file", "+ # new"), ("deleted", "− y"), ("new file, binary file",), ("5 + line five", "2 2   line 2"), ("renamed from src/old_name.rs", "30 + one more"), ("2 + b",)]
        ck(f"{n}: each file says what it is and shows its lines", all(x in s for s, ws in zip(seen, want) for x in ws) and "EXTERNAL" not in "".join(seen) and "[m" not in "".join(seen), t)
        t.key("o", .1); note, end = h + "/stub/asked", time.time() + 8
        while not os.path.exists(note) and time.time() < end: time.sleep(.05)   # a new script's first launch is slow
        got = open(note).read() if os.path.exists(note) else ""; ck(f"{n}: o opens the file where it is ({got.strip()[-40:]})", p + "/über name.txt" in got, t); t.close()
    with concurrent.futures.ThreadPoolExecutor(3) as ex: list(ex.map(lambda a: at(*a), [("as git comes", "", False), ("from a folder in it", "", True), ("an external tool", "[diff]\n\texternal = @EXT@\n", False), ("forced colours, no prefix, no context", "[color]\n\tui = always\n[diff]\n\tnoprefix = true\n\tcontext = 0\n\trenames = false\n", True)]))
def place():   # scrolled up, what is read stays there while the reply goes on; what is clicked stays where it is
    for design in ("zen", "cockpit"):
        t = start("--design", design, rows=24, cols=90); first = lambda: next((l.strip(" │") for l in t.text().split("\n") if "Paragraph" in l), ""); n = f"place, {design}"
        t.say("slow rows", .1); t.until("Paragraph 16 ", 15); t.key("\x1b[5~", .4); was = first(); seen = set()
        for _ in range(12): seen.add(first()); time.sleep(.1)
        ck(f"{n}: a reply that goes on moves nothing {sorted(seen)[:3]}", seen == {was} and was, t); t.key("\x1b[6~\x1b[6~\x1b[6~\x1b[6~\x1b[6~\x1b[6~", .5); a = first(); time.sleep(.5); ck(f"{n}: at the end it follows again", first() != a and not re.search(r"↓ \d+ lines", t.text()), t); t.close()
        t = start("--design", design, rows=24, cols=90); say(t, "show rows"); say(t, "do tools", "All of it ran."); y = lambda w: next((i for i, l in enumerate(t.text().split("\n")) if w in l), None)
        if design == "zen": at = y("echo one"); click(t, "echo one"); ck(f"{n}: a step that opens keeps its line", y("echo one") == at, t); click(t, "echo one")
        at = y("for i in"); click(t, "for i in"); ck(f"{n}: a long output opens under its step, from its first row", y("for i in") == at and y("row 1 of") in (at + 1, at + 2), t); click(t, "for i in"); ck(f"{n}: and shuts there", y("for i in") == at and "row 1 of" not in t.text(), t)
        for _ in range(30): t.key("\x1b[5~", .02)
        time.sleep(.2); top = t.text(); t.key("\x1b[6~", .3); ck(f"{n}: past the start, the way down answers at once", t.text() != top, t); t.close()
def cursor():
    for design in ("zen", "cockpit"):
        t = start("--design", design, rows=26, cols=90); time.sleep(.6); n = f"cursor, {design}"; ck(f"{n}: at the empty box", rest(t)[2].startswith("▍"), t); t.key("hello wor", .3); ck(f"{n}: at what is typed", rest(t)[2].startswith("▍") and "hello wor▍" in box(t), t)
        t.key("\x1b[D\x1b[D", .3); ck(f"{n}: it follows the arrows", rest(t)[2].startswith("▍or"), t); time.sleep(.5); k = len(t.raw); time.sleep(1.5); ck(f"{n}: a screen that stands still sends nothing ({len(t.raw) - k} bytes)", len(t.raw) - k == 0, t); ck(f"{n}: hidden, tazuna draws its own", t.screen.cursor.hidden, t)
        t.key("\x15\x0b", .2); t.key("\x05\x15", .2); t.say("/model", .8); ck(f"{n}: in a list, at the row picked", rest(t)[2].startswith("›● LM Studio"), t); t.key("\x1b", .3); t.say("slow lists", 1); ck(f"{n}: at the box while a reply comes", rest(t)[1] >= 23 and rest(t)[2].startswith("▍"), t); t.close()
    t = start(rows=30, cols=90, env={"NO_COLOR": "1"}); say(t, "show lists"); ck("NO_COLOR: no colour, the same words", not re.search(rb"[34]8;[25]", t.raw) and "• APP_PORT" in t.text() + t.text(), t); t.close()
CASES = {f.__name__: f for f in (tables, lists, code, tools, question, diffs, place, cursor)}
def run(n):
    try: CASES[n]()
    except Exception as e: BAD.append(n); print(f"✗ {n}: {type(e).__name__} {e}", flush=True)
if __name__ == "__main__":
    t0 = time.time(); s = Server(("127.0.0.1", 1234), Model); threading.Thread(target=s.serve_forever, daemon=True).start()
    with concurrent.futures.ThreadPoolExecutor(3) as ex: list(ex.map(run, sys.argv[1:] or CASES))
    print(f"{len(OK)} of {len(OK) + len(BAD)} passed, {time.time() - t0:.0f} s"); sys.exit(bool(BAD))
