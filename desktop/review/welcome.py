#!/usr/bin/env python3
"""The terminal's first start (review 38): what a machine with nothing set up, a key nobody allowed yet, a signed-out claude or a
local server started late says and does. The real program in a pty, each time with a home folder of its own, a stand-in
`claude` and stand-in keys: nothing of the user's is read, no browser opens, no model is paid.

  pip install pyte && cargo build
  BIN=target/debug/tazuna python3 desktop/review/welcome.py [case…]     # all of them: about half a minute; SHOW=1 prints a failed screen

The case `local` holds port 1234 (LM Studio's) while it runs.
"""
import os, pty, sys, time, signal, select, tempfile, subprocess, threading, json, struct, fcntl, termios, pathlib
import atexit, concurrent.futures, hashlib, http.server, re, shutil
import pyte
HERE = pathlib.Path(__file__).resolve().parent
BIN = os.path.abspath(os.environ.get("BIN", HERE / "../../target/debug/tazuna"))
STUB = r'''#!/bin/sh
# a stand-in for the claude CLI: signed out or in, never on the network
case "$1 $2" in
  "--version "*) echo "2.1.290 (Claude Code)";;
  "auth status") if [ "@IN@" = 1 ]; then echo '{"loggedIn": true, "authMethod": "claude.ai"}'; else echo '{"loggedIn": false}'; exit 1; fi;;
  *) if [ "@IN@" = 1 ]; then exec cat >/dev/null; fi
     read -r line; echo '{"type":"result","subtype":"success","is_error":true,"result":"Not logged in · Please run /login","session_id":"x","num_turns":1,"duration_ms":10,"total_cost_usd":0,"usage":{"input_tokens":0,"output_tokens":0}}'; exit 1;;
esac
'''
SHARED = pathlib.Path(tempfile.gettempdir()) / f"tazuna-stand-ins-{os.getuid()}"
def stand_in(at, script):
    """`script` as the program `at`: a link to one file kept for all of them, since macOS checks each new program when it first
    runs, which took up to four seconds a terminal on a busy machine and failed checks that wait for one"""
    f = SHARED / hashlib.sha256(script.encode()).hexdigest()[:16]
    if not f.exists():
        SHARED.mkdir(mode=0o700, exist_ok=True); new = f.with_suffix(f".{os.getpid()}.{threading.get_ident()}"); new.write_text(script); new.chmod(0o755); new.rename(f)
        subprocess.run([f], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, env={"PATH": "/usr/bin:/bin"})
    at.unlink(missing_ok=True); at.symlink_to(f)
class Term:
    def __init__(self, home, cwd, *args, rows=30, cols=100, claude=None, env=None, theme="dark", bin=None):
        self.screen = pyte.Screen(cols, rows); self.stream = pyte.ByteStream(self.screen); self.raw = b""; self.theme = theme; self.cols, self.rows = cols, rows
        b = pathlib.Path(home) / "stub"; b.mkdir(exist_ok=True)
        # never the user's browser, notifications or clipboard: stand-ins that only note what was asked
        for n in ("open", "xdg-open", "osascript", "pbcopy", "terminal-notifier"): stand_in(b / n, '#!/bin/sh\necho "${0##*/} $*" >> "${0%/*}/asked"\n')
        # (what is on it, for ctrl-v and for the text a selection replaced: `clip.txt` beside them, or nothing)
        for n in ("pbpaste", "wl-paste", "xclip", "xsel"): stand_in(b / n, '#!/bin/sh\n[ -f "${0%/*}/clip.txt" ] && cat "${0%/*}/clip.txt"\nexit 0\n')
        if claude is not None:
            stub(home, claude)
        e = {"HOME": home, "PATH": f"{b}:/usr/bin:/bin:/usr/sbin:/sbin", "TERM": "xterm-256color", "COLORTERM": "truecolor", "LANG": "en_US.UTF-8", "TAZUNA_NO_UPDATE_CHECK": "1", "TMPDIR": tempfile.gettempdir(), "SHELL": "/bin/sh", **(env or {})}
        a = [bin or BIN, *(["--theme", theme] if theme else []), *args]
        self.t0 = time.time(); self.pid, self.fd = pty.fork()
        if self.pid == 0: os.chdir(cwd); os.execve(a[0], a, e)
        fcntl.ioctl(self.fd, termios.TIOCSWINSZ, struct.pack("HHHH", rows, cols, 0, 0))
        self.dead = self.closing = False; self.lock = threading.Lock(); threading.Thread(target=self.pump, daemon=True).start()
    def pump(self):
        while not self.closing:
            if not select.select([self.fd], [], [], 0.03)[0]: continue
            try: d = os.read(self.fd, 65536)
            except OSError: break
            if not d: break
            self.raw += d
            with self.lock:
                try: self.stream.feed(d)
                except Exception: pass
        self.dead = True
    def key(self, s, wait=0.25): os.write(self.fd, s.encode()); time.sleep(wait)
    def say(self, s, wait=0.6): self.key(s, 0.25); self.key("\r", wait)
    def size(self, w, h, wait=0.35):
        with self.lock: self.screen.resize(h, w); self.screen.reset()
        self.cols, self.rows = w, h; fcntl.ioctl(self.fd, termios.TIOCSWINSZ, struct.pack("HHHH", h, w, 0, 0)); os.kill(self.pid, signal.SIGWINCH); time.sleep(wait)
    def text(self):
        with self.lock: return "\n".join(l.rstrip() for l in self.screen.display)
    def until(self, what, s=10):
        end = time.time() + s
        while time.time() < end:
            if any(w in self.text() for w in ([what] if isinstance(what, str) else what)): return round(time.time() - self.t0, 2)
            time.sleep(0.03)
        return None
    def close(self):
        # (read on until it is gone: macOS holds a process that ends until its last output was read, for ever once in a while)
        try: os.kill(self.pid, signal.SIGKILL); os.waitpid(self.pid, 0)
        except (ProcessLookupError, ChildProcessError): pass
        self.closing = True; time.sleep(0.05); os.close(self.fd)
def home(git=True, files=3):
    h = os.path.realpath(tempfile.mkdtemp(prefix="tz-c1-")); atexit.register(shutil.rmtree, h, True); p = h + "/api-gateway"; os.mkdir(p)
    if git:
        for i in range(files): open(f"{p}/f{i}.rs", "w").write("fn main() {}\n")
        for a in (["init", "-q", "-b", "main"], ["add", "-A"], ["commit", "-qm", "init"]): subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", *a], cwd=p, env={"HOME": h, "PATH": "/usr/bin:/bin"}, capture_output=True)
    return h, p
def stub(h, on):
    stand_in(pathlib.Path(h) / "stub/claude", STUB.replace("@IN@", "1" if on else "0"))
OK, BAD = [], []
def ck(name, good, t=None):
    (OK if good else BAD).append(name)
    if not good: print(f"✗ {name}" + (("\n" + "\n".join("    " + l for l in t.text().split("\n") if l.strip())) if t and os.environ.get("SHOW") else ""), flush=True)
def start(*a, h=None, wait=.7, **k):
    hp = h or home(k.pop("git", True)); t = Term(hp[0], hp[1], *a, **k); t.h = hp[0]; t.p = hp[1]; t.until(["tazuna 0", "tazuna  0"]); time.sleep(wait); return t
row = lambda t, what: next((l for l in t.text().split("\n") if what in l), "")
box = lambda t: next((l for l in reversed(t.text().split("\n")) if re.search(r"^[│\s]*›", l)), "")
def back(t, what):   # the terminal loses the focus and gets it again; then what should show by itself
    t.key("\x1b[O", .1); t.key("\x1b[I", .1); t.until(what, 6); time.sleep(.15)
def down(t, what, most=40):   # ↓ until the row is the selected one, each step seen before the next
    for _ in range(most):
        if what in t.text(): return
        was = t.text(); t.key("\x1b[B", 0); end = time.time() + 2
        while t.text() == was and time.time() < end: time.sleep(.01)
        time.sleep(.03)
def nothing():
    t = start(); s = t.text(); top = s.split("\n")[0]
    ck("nothing set up: the header names no model", "no model yet" in top and "Sonnet" not in top, t); ck("nothing set up: no cost", "$" not in top, t)
    ck("nothing set up: the welcome says what is missing", "One model is all it takes to start." in s, t)
    ck("nothing set up: Claude, other models and this computer", all(w in s for w in ("Claude on your subscription", "https://claude.com/claude-code", "Other models", "some are free", "LM Studio or Ollama")), t)
    ck("nothing set up: the status leads to /login", "add a model with /login" in s, t)
    t.key("hello", .1); t.key("\r", .1); t.until("╭ login"); ck("enter: the message is kept", "hello" in box(t), t); ck("enter: the list that helps opens, on Claude", "› Claude" in t.text() and "╭ login" in t.text(), t); ck("enter: no error", "not on PATH" not in t.text() and "Failed" not in t.text(), t)
    ck("enter: says it is kept", "kept here until a model is ready" in t.text(), t)
    t.key("\r", .5); ck("enter on Claude says how to get it", "get it at https://claude.com/claude-code" in t.text() and "pick another model" not in t.text(), t); ck("and the message is still there", "hello" in box(t), t)
    t.key("\r", .1); t.until("╭ login"); t.key("\x1b", .3); ck("again: still there", "hello" in box(t) and "▎ hello" not in t.text(), t)
    stub(t.h, True); t.key("\r", .1); t.until("▎ hello"); ck("Claude there by now: the same enter sends it", "▎ hello" in t.text() and "hello" not in box(t), t); t.close()
def shell():
    t = start(); t.key("!touch made-it", .1); t.key("\r", .1); t.until("╭ login"); t.key("\x1b", .3); ck("a ! command is kept, not run", "!touch made-it" in box(t) and not (pathlib.Path(t.p) / "made-it").exists(), t)
    t.key("\x15", .1); t.say("/keys", .5); ck("commands of tazuna's own still run", "╭ keys" in t.text(), t); t.close()
def early():   # typed before the first screen, as soon as tazuna has the keyboard (its first bytes)
    hp = home(); t = Term(*hp, theme=None); end = time.time() + 5
    while not t.raw and time.time() < end: time.sleep(.005)
    t.key("typed early\r", 0); t.until("╭ login"); t.key("\x1b", .3); ck("a message typed while it starts is kept too", "typed early" in box(t), t); t.close()
def focus():
    t = start(); stub(t.h, True); back(t, "Sonnet 5.5"); s = t.text(); ck("Claude installed meanwhile: seen on coming back", "Sonnet 5.5" in s.split("\n")[0] and "One model" not in s and "for commands" in box(t), t); t.close()
def signsin():
    t = start(claude=False, wait=1.2); s = t.text(); ck("signed out: the welcome says what to run", "run `claude auth login` in another terminal" in s and "no model yet" in s, t); ck("signed out: said once", "Claude isn't signed in" not in s, t)
    t.key("hello", .1); t.key("\r", .1); t.until("╭ login"); ck("signed out: the message is kept", "hello" in box(t) and "╭ login" in t.text(), t); t.key("\x1b", .3)
    stub(t.h, True); back(t, "Sonnet 5.5"); s = t.text(); ck("signed in meanwhile: seen on coming back", "Sonnet 5.5" in s.split("\n")[0] and "claude auth login" not in s, t); ck("and the message waits", "hello" in box(t), t); t.key("\r", .1); t.until("▎ hello"); ck("and goes", "▎ hello" in t.text(), t); t.close()
def envkey():
    t = start(env={"DEEPSEEK_API_KEY": "sk-stand-in-000"}); ck("a key in the environment is named", "DeepSeek key found: /login to allow it" in t.text(), t); t.say("/login", .5); ck("/login opens on it", "› DeepSeek" in t.text(), t)
    asked = pathlib.Path(t.h) / "stub/asked"; t.key("\r", .5); ck("its page opens no browser", "open it in your browser" in t.text() and not asked.exists(), t); t.key("\r", 1.0); s = t.text()
    ck("allowed: its models at once", "╭ model" in s and "›● DeepSeek" in s and "› DeepSeek Flash" in s, t); t.key("\x1b", .4); s = t.text(); ck("closed: says DeepSeek is ready", "DeepSeek is ready: pick a model with /model." in s and "pick a model with /model" in box(t), t)
    ck("the key's place in short", "~/.config/tazuna/keys.json" in s and t.h not in s, t)
    t.key("hi", .1); t.key("\r", .1); t.until("╭ model"); ck("a message then opens /model on it, kept", "›● DeepSeek" in t.text() and "hi" in box(t), t); t.close()
    t = start(h=(t.h, t.p), env={}); ck("the next start knows it", "DeepSeek is ready" in t.text(), t); t.close()
    t = start("--model", "claude-opus-5-5", h=(t.h, t.p)); ck("--model claude: its name stays", "Opus 5.5" in t.text().split("\n")[0], t); t.key("hi", .1); t.key("\r", .1); t.until("╭ model"); ck("--model claude, not there: kept, /model on what runs", "›● DeepSeek" in t.text() and "hi" in box(t), t); t.close()
def many():
    t = start(env={"DEEPSEEK_API_KEY": "sk-stand-in-0", "OPENAI_API_KEY": "sk-stand-in-1", "MISTRAL_API_KEY": "stand-in-2"}); ck("three keys: counted", "3 keys found: /login to allow one" in t.text(), t); t.close()
def picker():   # (a saved key is asked about first: of nobody here)
    t = start(env={"TAZUNA_TRY_KEY_AT": "http://127.0.0.1:9"}); t.say("/model", .8); ck("/model opens on Claude with nothing set up", "›○ Claude" in t.text(), t); t.key("\x1b[C", .2); t.key("\r", .5); ck("enter on Claude's model says why, no effort", "claude not installed" in t.text() and "effort" not in t.text(), t)
    t.say("/model", .8); t.key("deepseek v4 pro", .3); s = t.text(); ck("the list says enter logs in", "enter logs in" in s, t); sel = row(t, "› DeepSeek"); t.key("\r", .5); s = t.text(); ck("enter on a model without a key: its provider's page", "╭ log in to" in s and "effort" not in s, t)
    who = (re.search(r"log in to ([^─]+?) ─", s) or [0, ""])[1]; ck("the page opens no browser by itself", not (pathlib.Path(t.h) / "stub/asked").exists(), t); t.key("\x1b", .4); ck("esc: back in the list, the search kept", "╭ model" in t.text() and "deepseek v4 pro" in t.text(), t)
    t.key("\x15", .1); t.key("\x1b", .3); t.say("/model", .6); down(t, "›○ DeepSeek"); t.key("\x1b[C", .2); t.key("\x1b[B", .2); t.key("\r", .5); t.key("sk-stand-in-000\r", 1.0); s = t.text()
    ck("the key saved: back at that model", "╭ model" in s and "›● DeepSeek" in s and "› DeepSeek V4 Flash" in s, t); t.key("\r", .4); t.key("\r", .6); s = t.text(); ck("picked: the header names it", "DeepSeek V4 Flash" in s.split("\n")[0] and "no model yet" not in s and "for commands" in box(t), t); ck("picked: the welcome is the usual one", "One model" not in s and "/resume" in s, t); t.close()
def sizes():
    t = start(cols=100, rows=30)
    for w, r in ((40, 12), (40, 24), (60, 20), (60, 24), (80, 24), (79, 23), (130, 36), (200, 50), (30, 20)):
        t.size(w, r, .35); s = t.text(); L = s.split("\n"); ck(f"{w}x{r}: the message box is there", "›" in box(t) and "/login" in box(t), t); ck(f"{w}x{r}: the welcome starts whole", "tazuna" in s and ("▄▄▄" in s or w < 40 or r < 22), t); ck(f"{w}x{r}: nothing cut", "…" not in "".join(l for l in L if "gateway" not in l) or w < 40, t)
        if r >= 24 and w >= 40: ck(f"{w}x{r}: the ways are there whole or not at all", ("Claude on your" in s) == ("On this computer" in s), t)
    t.close()
def cockpit():
    for w, r in ((130, 36), (80, 24), (40, 12)):
        t = start("--design", "cockpit", cols=w, rows=r); s = t.text(); ck(f"cockpit {w}x{r}: no model named, no cost", "no model yet" in s.split("\n")[0] and "Sonnet" not in s and "≈$" not in s.split("\n")[0], t); ck(f"cockpit {w}x{r}: the way there", "/login" in s, t); t.close()
def edge():
    for th in ("light", "dark"):
        t = start(theme=th); y = next(i for i, l in enumerate(t.text().split("\n")) if "▄▄▄" in l); b = t.screen.buffer; ink = next(x for x in range(100) if b[y][x].bg == "2a2824"); rule = next(l for l in t.text().split("\n") if "────" in l).index("─")
        ck(f"{th}: the mark stands on the column's edge", ink == rule, t); t.close()
def outside():
    t = start(git=False, claude=True, wait=1.2); s = t.text(); ck("a chat outside git: no note that is not true", "edits ask first" not in s and "chat" in s and "auto" in box(t), t); t.close()
    t = start("--profile", "repo", git=False, claude=True, wait=1.2); s = t.text(); ck("the agent outside git: the note, in ask", "edits ask first" in s and "ask" in box(t), t); t.close()
class Local(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def do_GET(self):
        b = json.dumps({"object": "list", "data": [{"id": "stand-in-coder", "object": "model", "owned_by": "me"}]}).encode(); self.send_response(200); self.send_header("Content-Type", "application/json"); self.send_header("Content-Length", str(len(b))); self.end_headers(); self.wfile.write(b)
def local():
    t = start(); ck("no local server yet", "One model" in t.text() or "pick a model" in t.text(), t); t.key("hold on", .1)
    s = http.server.ThreadingHTTPServer(("127.0.0.1", 1234), Local); threading.Thread(target=s.serve_forever, daemon=True).start()
    try:
        back(t, "tand"); x = t.text(); ck("a local server started: its model by itself", "tand" in x.split("\n")[0] and "no model yet" not in x.split("\n")[0] and "Sonnet" not in x.split("\n")[0], t); ck("the draft is untouched", "hold on" in box(t), t); ck("and nothing was sent", "▎ hold on" not in x, t); t.close()
        t = start(); ck("the next start takes it at once", "no model yet" not in t.text() and "Sonnet" not in t.text().split("\n")[0], t); t.close()
    finally: s.shutdown(); s.server_close()
    t = start(); t.key("haiku", .1); t.key("\r", .1); t.until("╭ login"); t.key("\x1b", .3); ck("held with no server", "haiku" in box(t), t)
    m = subprocess.Popen([sys.executable, str(HERE / "model.py")], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try: time.sleep(.6); t.key("\r", .1); t.until("▎ haiku"); s = t.text(); ck("a server by now: the same enter sends it there", "▎ haiku" in s and "haiku" not in box(t) and "Mock" in s.split("\n")[0], t); ck("and the answer comes", bool(t.until("✓ Done", 8)) and "Failed" not in t.text(), t); os.environ.get("SHOW") and print(t.text()); t.close()
    finally: m.terminate(); m.wait()
def headless():
    hp = home(); e = {"HOME": hp[0], "PATH": "/usr/bin:/bin", "TERM": "dumb"}; pathlib.Path(hp[1], "task.md").write_text("say hi"); r = subprocess.run([BIN, "--run", "task.md"], cwd=hp[1], env=e, capture_output=True, text=True, timeout=30); o = r.stdout + r.stderr; ck("--run with nothing set up: fails and says why", r.returncode != 0 and "claude.com/claude-code" in o); os.environ.get("SHOW") and print(r.returncode, o[-600:])
def plainterm():
    t = start(env={"NO_COLOR": "1"}); ck("NO_COLOR: the same words", "One model is all it takes" in t.text(), t); t.close(); t = start(env={"TERM": "dumb", "COLORTERM": ""}); ck("TERM=dumb: the same words", "One model is all it takes" in t.text(), t); t.close()
CASES = {f.__name__: f for f in (nothing, shell, early, focus, signsin, envkey, many, picker, sizes, cockpit, edge, outside, headless, plainterm)}
def run(n):
    try: ({**CASES, "local": local})[n]()
    except Exception as e: BAD.append(f"{n}: {type(e).__name__} {e}"); print(f"✗ {n}: {type(e).__name__} {e}", flush=True)
if __name__ == "__main__":
    t0 = time.time(); names = sys.argv[1:] or list(CASES)
    with concurrent.futures.ThreadPoolExecutor(5) as ex: list(ex.map(run, [n for n in names if n != "local"]))
    if not sys.argv[1:] or "local" in names: run("local")   # alone: any other start would find its server
    print(f"{len(OK)} of {len(OK) + len(BAD)} passed, {time.time() - t0:.0f} s"); sys.exit(bool(BAD))
