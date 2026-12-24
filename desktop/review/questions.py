#!/usr/bin/env python3
"""Claude's own questions in the terminal: choices by number, more than one, own words, back, skip, a message under way when they
come, and a number typed on. The real program in ptys with a home folder of its own and a stand-in `claude` that asks and says back
what it was told. No model.

  pip install pyte && cargo build
  BIN=target/debug/tazuna python3 desktop/review/questions.py [case…]     # ~10 s; SHOW=1 prints a failed screen, SHOTS=folder keeps screens
"""
import concurrent.futures, os, pathlib, re, sys, time
import welcome as W
from welcome import ck, OK, BAD
CLAUDE = r'''#!/usr/bin/env python3
import json, sys, time
if sys.argv[1:2] == ["--version"]: print("2.1.290 (Claude Code)"); sys.exit()
if sys.argv[1:3] == ["auth", "status"]: print('{"loggedIn": true, "authMethod": "claude.ai"}'); sys.exit()
ONE = {"question": "Which clock should the test use?", "header": "Clock", "multiSelect": False, "options": [{"label": "A fake one", "description": "Fast, and the same every time"}, {"label": "The real one", "description": "As it runs in production, with whatever the machine is doing at that moment"}]}
TWO = {"question": "Where else does it wait on the clock?", "header": "Where", "multiSelect": True, "options": [{"label": "The token test", "description": ""}, {"label": "The queue test", "description": ""}, {"label": "The mail test", "description": ""}]}
say = lambda v: print(json.dumps({"session_id": "s-1", **v}), flush=True)
usage = {"input_tokens": 10, "output_tokens": 5}
def reply(text):
    say({"type": "assistant", "message": {"id": "m-2", "role": "assistant", "model": "claude-opus-5-5", "content": [{"type": "text", "text": text}], "usage": usage}})
    say({"type": "result", "subtype": "success", "is_error": False, "result": text, "num_turns": 1, "duration_ms": 10, "total_cost_usd": 0, "usage": usage})
n, open_, later = 0, False, []
def lines():
    for l in sys.stdin:
        yield json.loads(l)
        while later and not open_: yield later.pop(0)
for v in lines():
    if v["type"] == "user" and open_: later.append(v); continue   # (read after this step, as claude does)
    if v["type"] == "control_request": say({"type": "control_response", "response": {"subtype": "success", "request_id": v["request_id"], "response": {}}})
    elif v["type"] == "user":
        c = v["message"]["content"]; t = c if isinstance(c, str) else " ".join(p.get("text", "") for p in c)
        if "ask" not in t: reply("heard: " + t.strip().split("\n")[-1]); continue
        n += 1; open_ = True; qs = [ONE, TWO] if "both" in t else [ONE]; at = {"questions": qs}
        say({"type": "system", "subtype": "init", "model": "claude-opus-5-5", "cwd": ".", "tools": [], "mcp_servers": []})
        if "later" in t: time.sleep(1.5)
        say({"type": "assistant", "message": {"id": f"m-1{n}", "role": "assistant", "model": "claude-opus-5-5", "content": [{"type": "tool_use", "id": f"toolu_{n}", "name": "AskUserQuestion", "input": at}], "usage": usage}})
        say({"type": "control_request", "request_id": f"r-{n}", "request": {"subtype": "can_use_tool", "tool_name": "AskUserQuestion", "tool_use_id": f"toolu_{n}", "input": at}})
    elif v["type"] == "control_response":
        open_ = False; r = v["response"]["response"]; yes = r["behavior"] == "allow"; a = r["updatedInput"].get("answers", {}) if yes else {}
        told = "told: " + (" / ".join(a.get(q["question"], "nothing") for q in qs) if yes else "skipped")
        say({"type": "user", "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": f"toolu_{n}", "content": told, "is_error": not yes}]}}); reply(told)
'''
SHOTS = os.environ.get("SHOTS")
def term(**k):
    hp = W.home(); (pathlib.Path(hp[0]) / "stub").mkdir(); W.stand_in(pathlib.Path(hp[0]) / "stub/claude", CLAUDE)
    return W.start("--model", "claude-opus-5-5", h=hp, **k)
def asked(t, what, wait=.35):   # (keys typed as a question comes are no answer: a moment first)
    t.say(what, 0); t.until("Which clock"); time.sleep(wait + .9); return t.text()
def shot(t, name):
    if SHOTS: pathlib.Path(SHOTS, name + ".txt").write_text(t.text())
def one():
    t = term(); s = asked(t, "ask me"); shot(t, "one-100"); ck("the question with its choices, no JSON", all(w in s for w in ("? Which clock should the test use?", "1  A fake one", "2  The real one", "Fast, and the same every time", "1-2 answers")) and '{"' not in s and "multiSelect" not in s, t)
    t.key("2", .1); t.until("told:"); ck("its number answers", "told: The real one" in t.text(), t); ck("and the box is a message box again", "answers" not in t.text(), t); t.say("hello", .1); ck("which sends", t.until("heard: hello") is not None, t); t.close()
def both():
    t = term(); s = asked(t, "ask both"); ck("the first of two", "1 of 2" in s and "Where else" not in s, t)
    t.key("1", .3); s = t.text(); shot(t, "both-100"); ck("then the second", "Where else does it wait on the clock?" in s and "2 of 2" in s and "1-3 picks" in s and "told:" not in s, t)
    t.key("\x7f", .3); ck("backspace: the first again", "1 of 2" in t.text(), t); t.key("2", .3); t.key("3", .2); t.key("1", .2); ck("picked ones are ticked", "1 ✓" in t.text() and "3 ✓" in t.text() and "2 ✓" not in t.text() and "enter goes on" in t.text(), t); shot(t, "picked-100")
    t.key("\r", .1); t.until("told:"); ck("enter answers both", "told: The real one / The token test, The mail test" in t.text(), t); t.close()
def words():
    t = term(); asked(t, "ask me"); t.key("both, 1 by 1", .3); shot(t, "words-100"); ck("own words, a number in them too", "enter answers with this" in t.text() and "told:" not in t.text(), t); t.key("\r", .1); t.until("told:"); ck("are the answer", "told: both, 1 by 1" in t.text(), t); t.close()
def skip():
    t = term(); asked(t, "ask me"); t.key("\x1b", .1); t.until("told:"); ck("esc skips it", "told: skipped" in t.text(), t); t.close()
def nothing():
    t = term(); asked(t, "ask me"); t.key("\r", .4); ck("enter on nothing answers nothing", "told:" not in t.text() and "Which clock" in t.text(), t); t.key("y", .3); ck("y is a letter", "told:" not in t.text() and "› y" in t.text(), t); t.close()
def typing():
    t = term(); t.say("ask me later", .4); t.key("and the docs", 0); t.until("Which clock"); time.sleep(1); s = t.text(); shot(t, "typing-100"); ck("a message being written stays one", "and the docs" in s and "enter answers with this" not in s and "answer with an empty box" in s, t)
    t.key("\r", .5); ck("enter sends it, and answers nothing", "told: and the docs" not in t.text() and "Which clock" in t.text(), t); time.sleep(.5); t.key("1", .1); t.until("told:"); ck("then the number answers", "told: A fake one" in t.text(), t); t.close()
def moment():
    t = term(); t.say("ask me later", .4); t.key("2", 0)
    end = time.time() + 4
    while "Which clock" not in t.text() and time.time() < end: t.key("\x7f", 0); t.key("2", .02)
    time.sleep(.6); ck("a number typed on as it comes is no answer", "told:" not in t.text(), t); t.close()
def small():
    for w, h in ((80, 24), (56, 24), (40, 30), (40, 14)):
        t = term(cols=w, rows=h); s = asked(t, "ask both"); shot(t, f"small-{w}x{h}"); ck(f"{w}x{h}: whole", "Which clock" in s and re.search(r"1  A fake one", s) and re.search(r"2  The real one", s) and "1-2 answers" in s, t); t.key("1", .3); t.key("2", .3); shot(t, f"small2-{w}x{h}"); ck(f"{w}x{h}: ticks", "2 ✓" in t.text(), t); t.close()
CASES = {f.__name__: f for f in (one, both, words, skip, nothing, typing, moment, small)}
if __name__ == "__main__":
    pick = [CASES[a] for a in sys.argv[1:]] or list(CASES.values()); t0 = time.time()
    def run(f):
        try: f()
        except Exception as e: ck(f"{f.__name__}: ran to its end ({type(e).__name__}: {e})", False)
    with concurrent.futures.ThreadPoolExecutor(4) as ex: list(ex.map(run, pick))
    print(f"questions: {len(OK)} of {len(OK) + len(BAD)} passed, {time.time() - t0:.0f} s"); sys.exit(bool(BAD))
