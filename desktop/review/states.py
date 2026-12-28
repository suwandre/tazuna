#!/usr/bin/env python3
"""What the terminal says when there is nothing yet and when something goes wrong (review 47): a provider's refusals and claude's own,
no way to the network, every list and command with nothing in it. Each says what happened in plain words and what helps. The real program
in ptys with a home folder of its own, a scripted provider on a port nobody else uses and `player.py` for claude. No real provider.

  pip install pyte && cargo build
  BIN=target/debug/tazuna python3 desktop/review/states.py [case…]     # a debug build; all: a quarter of a minute; SHOW=1 prints a failed screen
"""
import concurrent.futures, hashlib, io, json, os, pathlib, re, shutil, subprocess, sys, threading, time
import recovery as R, welcome as W
from recovery import flat, ck, box, OK, BAD
E = lambda msg, **k: json.dumps({"error": {"message": msg, **k}})
SAYS = {  # what a provider answers (the shapes of real ones), what the terminal says, and the line under it
    "401": (401, E("Incorrect API key provided: sk-****-key.", type="invalid_request_error", param=None, code="invalid_api_key"), "Stand In refused the key (HTTP 401: Incorrect API key provided: sk-****-key.)", "/login for its key ↑ your message again /model to switch"),
    "bare": (401, '{"error": "Unauthorized"}', "Stand In refused the key (HTTP 401: Unauthorized)", "/login for its key"),
    "402": (402, E("Insufficient Balance", type="unknown_error", code="invalid_request_error"), "the Stand In account has no balance left (HTTP 402: Insufficient Balance)", "↑ your message again /model to switch"),
    "quota": (429, E("You exceeded your current quota.", type="insufficient_quota", code="insufficient_quota"), "the Stand In account has no balance left (HTTP 429: You exceeded your current quota.)", "/model to switch"),
    "403": (403, E("No access to this model.", type="permission_error"), "Stand In refused this (HTTP 403: No access to this model.)", "/model to switch"),
    "404": (404, E("No endpoints found for stand-in-1.", code=404), "Stand In doesn't serve this model, or not to this account (HTTP 404: No endpoints found for stand-in-1.)", "/model to switch"),
    "page": (400, "<html><head><title>400 Bad Request</title></head><body><h1>nginx</h1></body></html>", "Stand In refused this (HTTP 400: Bad Request)", "/model to switch"),
    "limit": (429, E("Rate limit reached: 3 a minute.", type="requests", code="rate_limit_exceeded"), "Stand In is rate limiting this model", "trying again in"),
    "down": (502, "<html><head><title>502 Bad Gateway</title></head></html>", "Stand In failed (HTTP 502)", "trying again in"),
}
CLAUDE = {"limit": "You've hit your session limit, resets 3pm (Europe/Berlin)", "week": "You've hit your weekly limit, resets Dec 26, 3am", "spend": "You've hit your monthly spend limit: /usage-credits in claude to raise it",
    "login": "Claude Code isn't signed in. Run claude auth login in a terminal, then send your message again.", "offline": "can't reach Claude: check your internet connection (ENOTFOUND)", "balance": "the Anthropic API account claude pays with has no balance left",
    "model": "There's an issue with the selected model (claude-opus-9).", "orgkey": "Your organization doesn't allow API keys for Claude Code. Unset ANTHROPIC_API_KEY", "full": "Claude is overloaded: try again in a moment"}
class H(R.Server):
    """"answer NAME" is answered with that refusal; the rest as recovery.py's server"""
    def do_POST(self):
        raw = self.rfile.read(int(self.headers.get("Content-Length", 0))); t = [m for m in json.loads(raw)["messages"] if m["role"] == "user"][-1]["content"]; t = t if isinstance(t, str) else " ".join(p.get("text", "") for p in t); m = re.search(r"answer (\w+)", t)
        if not m or "CODE or GENERAL" in t: self.rfile = io.BytesIO(raw); return super().do_POST()
        code, body = SAYS[m[1]][:2]; body = body.encode(); self.send_response(code); self.send_header("Content-Length", str(len(body))); self.end_headers(); self.wfile.write(body)
def serve(): s = R.Srv(("127.0.0.1", 0), H); threading.Thread(target=s.serve_forever, daemon=True).start(); return s, f"http://127.0.0.1:{s.server_address[1]}/v1"
R.S, R.URL = serve(); R.VAR = "TAZUNA_MODEL_SERVER_" + hashlib.sha256(R.URL.encode()).hexdigest().upper()
STUB = f"""#!/bin/sh
case "$1 $2" in "--version "*) echo "2.1.354 (Claude Code)";; "auth status") echo '{{"loggedIn": true, "authMethod": "claude.ai"}}';; *) exec "{sys.executable}" "{W.HERE}/player.py" "$@";; esac
"""
def each(f, xs, n=5):
    with concurrent.futures.ThreadPoolExecutor(n) as ex: list(ex.map(f, xs))
def provider():
    def one(k):
        t = R.first(R.place(), rows=24, cols=100); t.say(f"fix the retry, answer {k}", .1); _, _, says, under = SAYS[k]; t.until(under.split(" ↑")[0], 8); time.sleep(.2); s = flat(t); ck(f"{k}: said in words", says in s and '{"' not in s and "<" not in s.split("answer " + k)[1].replace("<0.1 s", ""), t); ck(f"{k}: and what helps", under in s, t); t.close()
    each(one, SAYS)
def claude():
    def one(k):
        t = W.start("--mode", "ask", rows=24, cols=100, claude=True); t.until(["for commands", "ready"], 10); time.sleep(.3); t.say("error " + k, .1); t.until("✗ Failed", 8); time.sleep(.2); s = flat(t); ck(f"claude, {k}: in tazuna's words", CLAUDE[k] in s, t); ck(f"claude, {k}: once, no JSON, no command of claude's own screen", s.count(CLAUDE[k][:30]) == 1 and '{"' not in s and "Please run /login" not in s and " · /" not in s, t); ck(f"claude, {k}: nothing about tazuna's own model", "is not in the model list" not in s, t); t.close()
    W.STUB = STUB; each(one, CLAUDE)
def offline():
    hp = R.place(); s, url = serve(); var = "TAZUNA_MODEL_SERVER_" + hashlib.sha256(url.encode()).hexdigest().upper(); d = pathlib.Path(hp[0], ".local/share/tazuna/model-servers"); [f.unlink() for f in d.iterdir()]; d.joinpath(var + ".json").write_text(json.dumps({"name": "Stand In", "url": url, "key": "", "models": ["stand-in-1"], "efforts": []}))
    t = R.first(hp, rows=22); s.shutdown(); s.server_close(); t.say("fix the retry", .1); t.until("✗ Failed", 15); x = flat(t); ck("a model server that is off: which one and what to check", "! Model server http://127.0.0.1:" in x and "Check that it is running and reachable, then retry" in x, t); t.close()
    t = W.Term(*R.place(), "--provider", "https://api.nowhere-stand-in.invalid/v1", "--key-env", "K", "--price", "0,0,0", "--model", "stand-in-1", "--data", "any", rows=22, env={"K": "sk-stand-in"}); t.until("Stand In", 15); time.sleep(.5); t.say("fix the retry", .1); t.until("trying again", 15); x = flat(t); ck("no network: in words, and it goes on trying", "can't reach the provider: check your internet connection" in x and "nodename" not in x, t); t.close()
    # (a copy: one in its own build folder says how it is built again, and asks nobody)
    hp = R.place(); b = shutil.copy2(W.BIN, pathlib.Path(hp[0], "tazuna")); t = R.first(hp, rows=22, bin=str(b)); t.say("/update", .1); t.until("no new version", 10); ck("/update without a network", "no new version could be looked for: check your internet connection" in flat(t), t); t.close()
NOTHING = {"/resume": "Nothing here yet: your conversations in this folder will be listed here.", "/usage": ("Nothing to read yet: Claude Code isn't installed.", "/login adds one."), "/compact": "nothing to compact yet: no message sent in this conversation", "/rewind": "nothing to rewind yet: no message sent",
    "/diff": "no file changed in this conversation yet", "/copy": "no reply yet", "/jira": "which ticket? /jira ABC-123", "/agent": "/agent MESSAGE sends it to the coding agent", "/loop status": "no loop started: no preset status", "/good": "no finished run to rate yet", "/hook": "no hook"}
def empty():
    def one(c):
        want = NOTHING[c]; want = want if isinstance(want, tuple) else (want,); t = R.first(R.place(), rows=24, cols=100); [t.key(ch, .01) for ch in c]; t.key("\r", .1); t.until(want[0], 5); s = flat(t); ck(f"{c} with nothing: says so", all(w in s for w in want), t); ck(f"{c}: nothing was sent to the model", "I know of" not in s and "▎" not in t.text(), t); t.close()
    each(one, NOTHING)
    t = R.first(R.place(), rows=24); R.say(t, "say one", "I know of"); t.say("/model", .8); t.key("stand-in-2", .4); t.key("\r", .5); t.key("\r", .1); t.until("continues on Stand In 2", 4); time.sleep(.2); ck("another free model: the header still says free", re.search(r"Stand In 2.*free", t.text().split("\n")[0]), t); t.close()
def outside():
    h, p = W.home(files=1); e = {"HOME": h, "PATH": "/usr/bin:/bin", "TERM": "xterm-256color", "TAZUNA_NO_UPDATE_CHECK": "1"}
    def run(*a): r = subprocess.run([W.BIN, *a], cwd=p, env=e, capture_output=True, text=True, timeout=20, stdin=subprocess.DEVNULL); return r.returncode, r.stdout + r.stderr
    c, o = run(); ck("no terminal: said, no panic", c == 1 and "needs a terminal" in o and "panicked" not in o)
    hp = R.place(); a = R.first(hp); R.say(a, "say one", "I know of"); a.key("\x04", .2); R.ends(a); b = R.first(hp); R.say(b, "say two", "I know of"); b.key("\x04", .2); R.ends(b)
    f = pathlib.Path(hp[0], ".local/share/tazuna"); ids = [json.loads(l)["meta"]["session_id"] for l in f.joinpath("runs.jsonl").read_text().splitlines()]; n = json.loads(f.joinpath("conversations.json").read_text()) if f.joinpath("conversations.json").exists() else {}; n.setdefault(ids[-1], {})["hidden"] = True; f.joinpath("conversations.json").write_text(json.dumps(n))
    t = R.again(hp); s = flat(t); ck("-c: not the one taken off the list", "say one" in s and "say two" not in s, t); t.close()
CASES = {f.__name__: f for f in (provider, claude, offline, empty, outside)}
if __name__ == "__main__":
    t0 = time.time(); names = sys.argv[1:]
    for n in names or CASES: CASES[n]()
    print(f"states: {len(OK)} of {len(OK) + len(BAD)} passed, {time.time() - t0:.0f} s"); sys.exit(bool(BAD))
