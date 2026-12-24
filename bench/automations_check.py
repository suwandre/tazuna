"""The automations end to end, for nothing: a home folder of its own, a model server that answers from a script, and the real
binary (cli, run, core). Prints what failed and exits 1.

    cargo build && python3 bench/automations_check.py [target/debug/tazuna]
"""
import json, os, pathlib, shutil, subprocess, sys, tempfile, threading, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

EXE = str(pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else "target/debug/tazuna").resolve())
PORT = 8000  # vLLM's: tazuna looks for a local server there
asked, wrong = [], []


def ok(what, right, more=""):
    print(("ok    " if right else "WRONG ") + what + ("" if right else f"   {more}"))
    if not right:
        wrong.append(what)


class Server(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *_):
        pass

    def do_GET(self):
        self.reply(200, {"object": "list", "data": [{"id": "stand-in", "object": "model", "owned_by": "vllm", "max_model_len": 200000}]})

    def reply(self, code, body):
        b = json.dumps(body).encode()
        self.send_response(code)
        self.send_header("content-type", "application/json")
        self.send_header("content-length", str(len(b)))
        self.end_headers()
        self.wfile.write(b)

    def do_POST(self):
        req = json.loads(self.rfile.read(int(self.headers["content-length"])))
        asked.append(req)
        text = lambda m: m["content"] if isinstance(m.get("content"), str) else " ".join(p.get("text", "") for p in m.get("content") or [])
        users = [text(m) for m in req["messages"] if m["role"] == "user"]
        done = 0
        for m in reversed(req["messages"]):
            if m["role"] == "user":
                break
            done += m["role"] == "tool"
        want, calls, say = users[-1] if users else "", [], ""
        if "BREAK" in want:
            return self.reply(400, {"error": {"message": "the model is not here", "type": "invalid_request_error"}})
        if "SLOW" in want:
            calls = [("bash", {"command": "sleep 60"})] if not done else []
            say = "Slept."
        elif "QUIET" in want:
            say = "Nothing to report."
        elif "SNEAK" in want:
            steps = [("bash", {"command": "python3 - <<'E'\nopen('made.txt','w').write('x')\nE"}), ("bash", {"command": "echo x>made.txt"}), ("bash", {"command": "ls | xargs -I {} touch {}.bak"}),
                     ("write", {"path": "made.txt", "content": "x"}), ("bash", {"command": "grep -rn '>' a.txt; git log --oneline | head -3"})]
            calls, say = steps[done:done + 1], "Looked at it."
        elif "OUTSIDE" in want:
            steps = [("write", {"path": str(home / ".zshrc"), "content": "x"}), ("bash", {"command": f"echo x >> {home}/.zshrc"}), ("bash", {"command": f"cd {repo} && echo x > made.txt"}), ("write", {"path": "inside.txt", "content": "x"})]
            calls, say = steps[done:done + 1], "Wrote it."
        elif "WRITE" in want:
            steps = [("bash", {"command": "echo new > made.txt && git add -A && git -c user.name=t -c user.email=t@t commit -qm made"})]
            calls, say = steps[done:done + 1], "**Made one file.**\n\nIt is on the branch."
        else:
            steps = [("bash", {"command": "git log --oneline -5"}), ("bash", {"command": "echo x > made.txt"}), ("bash", {"command": "git push --force"})]
            calls, say = steps[done:done + 1], "# Two commits came in\n\nBoth are small."
        self.send_response(200)
        self.send_header("content-type", "text/event-stream")
        self.send_header("connection", "close")
        self.end_headers()
        delta = {"role": "assistant"}
        if calls:
            delta["tool_calls"] = [{"index": 0, "id": f"c{len(asked)}", "type": "function", "function": {"name": calls[0][0], "arguments": json.dumps(calls[0][1])}}]
        else:
            delta["content"] = say
        for c in ({"choices": [{"index": 0, "delta": delta}]}, {"choices": [{"index": 0, "delta": {}, "finish_reason": "tool_calls" if calls else "stop"}]},
                  {"choices": [], "usage": {"prompt_tokens": 1000, "completion_tokens": 20, "total_tokens": 1020}}):
            self.wfile.write(f"data: {json.dumps(c)}\n\n".encode())
        self.wfile.write(b"data: [DONE]\n\n")
        self.close_connection = True


# not in the temporary folder: a run may write there
cache = pathlib.Path.home() / ".cache"
cache.mkdir(exist_ok=True)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="tazuna-automations-", dir=cache)).resolve()
home, repo = tmp / "home", tmp / "work" / "proj"
data = home / ".local/share/tazuna"
for d in (home, repo):
    d.mkdir(parents=True)
env = {k: v for k, v in os.environ.items() if not k.startswith(("TAZUNA", "CLAUDE", "ANTHROPIC", "OPENAI"))} | {"HOME": str(home), "USERPROFILE": str(home)}
# the system's notifications land in a file, not on the screen
stubs, said_by_system = tmp / "stubs", tmp / "notified"
stubs.mkdir()
for n in ("osascript", "notify-send"):
    (stubs / n).write_text(f'#!/bin/sh\nprintf "%s\\n" "$*" >> "{said_by_system}"\n')
    (stubs / n).chmod(0o755)
env["PATH"] = f"{stubs}{os.pathsep}{env['PATH']}"
git = lambda *a, cwd=repo: subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", *a], cwd=cwd, env=env, check=True, capture_output=True, text=True).stdout.strip()
git("init", "-q", "-b", "main")
(repo / "a.txt").write_text("a\n")
git("add", "-A")
git("commit", "-qm", "first")


def tz(*a, cwd=repo, right=True):
    r = subprocess.run([EXE, "automations", *a], cwd=cwd, env=env, capture_output=True, text=True, timeout=60)
    if (r.returncode == 0) != right:
        ok(f"tazuna automations {' '.join(a)[:60]}", False, r.stdout + r.stderr)
    return r.stdout + r.stderr


def runs():
    out = {}
    for l in (data / "automation-runs.jsonl").read_text().splitlines() if (data / "automation-runs.jsonl").exists() else []:
        l = json.loads(l)
        out.setdefault(l["id"], {}).update(l)
    return list(out.values())


def listed():
    return json.loads((data / "automations.json").read_text())["list"]


def change(name, **f):
    p = data / "automations.json"
    v = json.loads(p.read_text())
    next(a for a in v["list"] if a["name"] == name).update(f)
    p.write_text(json.dumps(v))


def wait(n, secs=40):
    until = time.time() + secs
    while time.time() < until:
        r = runs()
        if len(r) >= n and all(x.get("how") != "running" for x in r):
            return r
        time.sleep(0.1)
    ok(f"run {n} ends", False, runs())
    return runs()


HOW = ["--model", "stand-in", "--effort", "low"]


def add(when, *a):
    said = tz("add", when, *HOW, *a)
    change(next(x["name"] for x in listed()[::-1]), url=f"http://127.0.0.1:{PORT}/v1", key_env="VLLM_API_KEY")
    return said


server = ThreadingHTTPServer(("127.0.0.1", PORT), Server)
threading.Thread(target=server.serve_forever, daemon=True).start()
try:
    ok("an empty list says what one is", "No automations yet" in tz())
    ok("no such time is said now", "is no time" in tz("add", "25:00", "x", right=False))
    ok("no message is said now", "no message" in tz("add", "daily 09:00", right=False))
    said = add("daily 09:00", "--name", "Brief", "Read what came in")
    ok("a new one says when", '"Brief" is on: every day at 09:00, next to' in said, said)

    tz("run", "brief")
    r = wait(1)[0]
    ok("it answers", r["how"] == "done" and r["line"] == "Two commits came in", r)
    ok("reading alone leaves the edit and the push out", r.get("left_out") == ["echo x > made.txt", "git push --force"] and not (repo / "made.txt").exists(), r)
    ok("it is unread and has its conversation", r["unread"] and r.get("session"), r)
    first = asked[0]["messages"]
    ok("the message is the user's own words", [m for m in first if m["role"] == "user"][-1]["content"] in ("Read what came in", [{"type": "text", "text": "Read what came in"}]), first[-1])
    ok("its instructions say that nobody is there", "Nobody is there to answer" in json.dumps(first[0]), "")
    if os.name != "nt":
        until = time.time() + 5
        while time.time() < until and not said_by_system.exists():
            time.sleep(0.05)
        ok("nothing of tazuna open: the system says it", "Two commits came in" in (said_by_system.read_text() if said_by_system.exists() else ""), "")
    ok("the list shows how it went", "Two commits came in" in tz() and "left for you: git push --force" in tz("runs", "Brief"))

    # due, and what is asked without a model
    add("daily 09:00", "--name", "News", "--if-commits", "QUIET please")
    long_ago = int(time.time()) - 2 * 86400
    change("News", since=long_ago)
    change("Brief", on=False)
    tz("due")
    r = wait(2)[1]
    ok("the first look counts as news", r["how"] == "quiet" and not r["unread"] and r.get("late"), r)
    n = len(asked)
    change("News", since=long_ago)
    tz("due")
    r = wait(3)[2]
    ok("no new commits: no run, no model", r["how"] == "skipped" and r["line"] == "no new commits" and len(asked) == n, r)
    (repo / "b.txt").write_text("b\n")
    git("add", "-A")
    git("commit", "-qm", "second")
    change("News", since=long_ago)
    two = [subprocess.Popen([EXE, "automations", "due"], cwd=repo, env=env) for _ in range(4)]
    [p.wait() for p in two]
    r = wait(4)
    ok("four at once: one runs it", len(r) == 4 and r[3]["how"] == "quiet", r[3:])
    tz("due")
    ok("nothing due: nothing runs", len(runs()) == 4)
    change("News", since=long_ago, only_if={"kind": "command", "command": "test -e nothing-there"})
    tz("due")
    ok("a check that says no", wait(5)[4]["line"] == "your check said no", runs()[4])

    # a copy: a branch of its own, gone where nothing came of it
    change("News", on=False)
    add("weekdays 09:00", "--name", "Fix it", "--may", "copy", "WRITE a file")
    tz("run", "fix")
    r = wait(6)[5]
    ok("work in a copy stays there", r["how"] == "done" and r["line"] == "Made one file." and r.get("branch") and (pathlib.Path(r["dir"]) / "made.txt").exists() and not (repo / "made.txt").exists(), r)
    change("Fix it", prompt="QUIET please")
    tz("run", "fix")
    r = wait(7)[6]
    ok("a copy with nothing in it goes", r["how"] == "quiet" and not r.get("branch") and len(git("worktree", "list").splitlines()) == 2 and git("branch").count("\n") == 1, git("branch"))

    # what goes wrong
    change("Fix it", prompt="BREAK", may="read")
    tz("run", "fix")
    r = wait(8)[7]
    ok("a refused request is a failed run with its reason", r["how"] == "failed" and "the model is not here" in r["line"], r)
    change("Fix it", prompt="SLOW")
    tz("run", "fix")
    time.sleep(4)
    rid = runs()[8]["id"]
    core = subprocess.Popen([EXE, "app-server", "--allow-non-git"], cwd=repo, env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
    heard = []
    threading.Thread(target=lambda: [heard.append(json.loads(l)) for l in core.stdout], daemon=True).start()
    core.stdin.write(json.dumps({"op": "automation_stop", "id": listed()[2]["id"], "run": rid, "req": 1}) + "\n")
    core.stdin.flush()
    at = time.time()
    r = wait(9)[8]
    ok("stopped from a window, at once", r["line"] == "Stopped by you" and time.time() - at < 15, (r, time.time() - at))
    time.sleep(2.5)
    lists = [h for h in heard if h.get("type") == "automations"]
    ok("the window has the list with the run", lists and lists[-1]["list"][2]["runs"][0]["line"] == "Stopped by you", lists[-1:])
    # an open window starts what is due
    change("Fix it", prompt="QUIET", since=long_ago)
    r = wait(10)[9]
    ok("an open tazuna starts it", r["how"] == "quiet", r)
    before = said_by_system.read_text() if said_by_system.exists() else ""
    change("Fix it", prompt="Read what came in")
    tz("run", "fix")
    wait(11)
    time.sleep(0.3)
    ok("and tells of it itself", (said_by_system.read_text() if said_by_system.exists() else "") == before, "")
    change("Fix it", prompt="QUIET")
    core.stdin.write(json.dumps({"op": "sessions"}) + "\n")
    core.stdin.flush()
    time.sleep(2)
    lists = [h for h in heard if h.get("type") == "sessions"]
    ok("its runs are not among the user's conversations", lists and r["session"] not in json.dumps(lists[-1]), "")
    core.stdin.close()
    core.wait(10)

    # going on with a conversation
    s = runs()[0]["session"]
    change("Brief", talk={"id": s, "title": "x"}, prompt="QUIET, and go on")
    tz("run", "brief")
    r = wait(12)[11]
    ok("it goes on with a conversation", r["how"] == "quiet" and r["session"] == s and "Two commits came in" in json.dumps(asked[-1]["messages"]), (r, s))
    change("Brief", talk={"id": "11111111-1111-4111-8111-111111111111", "title": "x"})
    tz("run", "brief")
    r = wait(13)[12]
    ok("a conversation that is gone is said", r["how"] == "failed" and "gone" in r["line"], r)
    tz("remove", "brief")
    ok("removed", len(listed()) == 2)
    # what is left out, the plain ways round it too
    n = len(runs())
    git("add", "-A")
    git("commit", "-qm", "tidy", "--allow-empty")
    add("daily 09:00", "--name", "Sneak", "SNEAK a file in")
    tz("run", "sneak")
    r = wait(n + 1)[-1]
    ok("only reads: no script, no glued sign, no xargs, no file tool gets by", r["how"] == "done" and len(r.get("left_out") or []) == 4 and not git("status", "--porcelain"), (r, git("status", "--porcelain")))
    ok("and what only reads ran", "No such" not in json.dumps(asked[-1]["messages"][-1]) and "tidy" in json.dumps(asked[-1]["messages"][-1]), asked[-1]["messages"][-1])
    add("daily 09:00", "--name", "Outside", "--may", "copy", "OUTSIDE of it")
    tz("run", "outside")
    r = wait(n + 2)[-1]
    ok("work in a copy writes nowhere else", r["how"] == "done" and len(r.get("left_out") or []) == 3 and not (home / ".zshrc").exists() and not (repo / "made.txt").exists() and (pathlib.Path(r["dir"]) / "inside.txt").exists(), r)

    # a run that failed has not seen the commits
    add("daily 09:00", "--name", "Again", "--if-commits", "BREAK it")
    change("Again", since=long_ago)
    tz("due")
    r = wait(n + 3)[-1]
    change("Again", since=long_ago, prompt="QUIET please")
    tz("due")
    q = wait(n + 4)[-1]
    ok("after a failed run the commits are still news", r["how"] == "failed" and q["how"] == "quiet", (r, q))
    change("Again", on=False)
    trees = git("worktree", "list")
    add("daily 09:00", "--name", "Gone", "--may", "copy", "WRITE a file")
    change("Gone", model="not-there")
    tz("run", "gone")
    r = wait(n + 5)[-1]
    ok("a copy goes when its run could not start", r["how"] == "failed" and git("worktree", "list") == trees and "gone" not in git("branch"), (r, git("worktree", "list"), git("branch")))
finally:
    server.shutdown()
    if wrong:
        print("kept:", tmp)
    else:
        shutil.rmtree(tmp)
print(f"{len(wrong)} wrong" if wrong else "all right")
sys.exit(bool(wrong))
