#!/usr/bin/env python3
"""bench/earlier: how a new conversation picks up an earlier one (src/recap.rs), arm against arm.

Arms (TAZUNA_EARLIER_TOOL):
  none     no earlier conversation picked (the floor: what the repo alone tells)
  summary  the summary alone (today's default)
  with     the summary and the `earlier` tool (TAZUNA_EARLIER_TOOL=1)
  pointer  a brief naming the conversation, and the tool (TAZUNA_EARLIER_TOOL=pointer)
Nothing picked, the user only refers to earlier work (cases r-*; the project has other conversations too):
  today    no tool: the agent may look wherever it can (claude's own transcripts are in its HOME, as on a real machine)
  search   the `earlier` tool searches the project's conversations (TAZUNA_RECALL=1, src/recall.rs)

Every run gets a HOME and a repo of its own: the fixture repo (cases.py) and the same synthetic earlier session in its
run log, then `tazuna --run PROMPT --earlier earlier-ledger-1`. Scored by the facts the answer must state (cases.py
`must`) or a hidden check of the change, with tokens, cost and the `earlier` calls from the run's recording.

  python3 bench/earlier/run.py --offline                      # no model call: wiring and where each fact is reachable
  python3 bench/earlier/run.py --dry-run --model claude-opus-5-5 --effort medium --runs 2
  python3 bench/guard.py &  python3 bench/earlier/run.py --model claude-opus-5-5 --effort medium --runs 2
  python3 bench/earlier/run.py --report [--round NAME]
"""

import argparse
import concurrent.futures
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
BENCH = HERE.parent
sys.path.insert(0, str(HERE))
import cases  # noqa: E402

ARMS = {"none": None, "summary": "off", "with": "1", "pointer": "pointer", "today": None, "search": None}
UNPICKED = ("none", "today", "search")  # nothing picked
RESULTS = HERE / "results.jsonl"
# the user's time to notice a bad result and redo it (docs/WORKING.md): answers about code, code changes
REDO = {"answer": 6.67, "change": 10.0}


def kind(case):
    return "change" if "check" in cases.CASES[case] else "answer"


# ---- the fixture ---------------------------------------------------------------------------------------------------

def build_repo(repo):
    for rel, text in cases.REPO.items():
        p = repo / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(text)
    env = {**os.environ, "GIT_AUTHOR_NAME": "bench", "GIT_AUTHOR_EMAIL": "bench@example.invalid", "GIT_COMMITTER_NAME": "bench",
           "GIT_COMMITTER_EMAIL": "bench@example.invalid", "GIT_AUTHOR_DATE": "2026-12-01T10:00:00", "GIT_COMMITTER_DATE": "2026-12-01T10:00:00"}
    for cmd in (["git", "init", "-q", "-b", "main"], ["git", "add", "-A"], ["git", "commit", "-q", "-m", "ledger as of December"]):
        subprocess.run(cmd, cwd=repo, env=env, check=True, capture_output=True)


def recording(repo, session, messages=None):
    """The earlier session as tazuna records one: claude's stream events, the user's messages as tazuna's own."""
    messages = messages or cases.SESSIONS[session]
    t, n, lines = 0, 0, [{"t": 0, "prompt": cases.TITLE, "effort": "medium", "model": cases.MODEL, "cwd": str(repo)}]

    def ev(e):
        nonlocal t
        t += 1500
        lines.append({"t": t, "e": e})

    ev({"type": "system", "subtype": "init", "session_id": session, "model": cases.MODEL})
    for asked, steps, answer in messages:
        ev({"type": "harness_user", "text": asked})
        for tool, args, out in steps:
            n += 1
            ev({"type": "assistant", "session_id": session, "message": {"role": "assistant", "content": [
                {"type": "tool_use", "id": f"toolu_{n:03d}", "name": f"mcp__lean__{tool}", "input": args}]}})
            ev({"type": "user", "session_id": session, "message": {"role": "user", "content": [
                {"type": "tool_result", "tool_use_id": f"toolu_{n:03d}", "content": out}]}})
        ev({"type": "assistant", "session_id": session, "message": {"role": "assistant", "content": [{"type": "text", "text": answer}]}})
        ev({"type": "result", "subtype": "success", "is_error": False, "result": answer, "session_id": session, "num_turns": len(steps) + 1,
            "duration_ms": 1000 * (len(steps) + 1), "total_cost_usd": 0.05, "usage": {}})
    return lines


def build_history(home, repo):
    """The project's other conversations, and for every one the transcript claude keeps of it (~/.claude/projects)."""
    data, now = home / ".local/share/tazuna", int(time.time())
    log = data / "runs.jsonl"
    folder = home / ".claude/projects" / re.sub(r"[^A-Za-z0-9]", "-", str(repo))
    folder.mkdir(parents=True, exist_ok=True)
    rows = log.read_text()
    for i, (session, days, messages) in enumerate([(cases.SESSION, 2, cases.MESSAGES), *cases.OTHERS]):
        ts = now - days * 86400
        lines = recording(repo, session, messages)
        if session != cases.SESSION:
            rec = data / "sessions" / f"{ts}-repo-{i + 1}.jsonl"
            rec.write_text("".join(json.dumps(line) + "\n" for line in lines))
            rows += json.dumps({"ts": ts, "prompt": messages[0][0], "cost_usd": 0.1, "meta": {"session_id": session, "cwd": str(repo), "recording": str(rec), "model": cases.MODEL}}) + "\n"
        out, last = [], None
        for n, line in enumerate(lines):
            e = line.get("e") or {}
            kind = {"harness_user": "user"}.get(e.get("type"), e.get("type"))
            if kind not in ("user", "assistant"):
                continue
            uuid = f"{session}-{n:04d}"
            message = e.get("message") or {"role": "user", "content": e["text"]}
            out.append({"parentUuid": last, "type": kind, "uuid": uuid, "sessionId": session, "cwd": str(repo), "message": message,
                        "timestamp": time.strftime("%Y-%m-%dT%H:%M:%S.000Z", time.gmtime(ts + line["t"] // 1000))})
            last = uuid
        (folder / f"{session}.jsonl").write_text("".join(json.dumps(line) + "\n" for line in out))
    log.write_text(rows)


def build_home(home, repo, claude_home, session):
    data = home / ".local/share/tazuna"
    (data / "sessions").mkdir(parents=True, exist_ok=True)
    # a claude home's state (no credentials: claude's login is in the keychain), so claude starts as in the other benches
    if claude_home and (Path(claude_home) / ".claude.json").exists():
        shutil.copy(Path(claude_home) / ".claude.json", home / ".claude.json")
    ts = int(time.time()) - 2 * 86400
    rec = data / "sessions" / f"{ts}-repo-1.jsonl"
    rec.write_text("".join(json.dumps(line) + "\n" for line in recording(repo, session)))
    row = {"ts": ts, "prompt": cases.TITLE, "cost_usd": 0.7, "meta": {"session_id": session, "cwd": str(repo), "recording": str(rec), "model": cases.MODEL}}
    (data / "runs.jsonl").write_text(json.dumps(row) + "\n")


def devin_login(home, model):
    """A run's HOME signed in to Devin as tazuna is: a record of its own (the sign-in confirmed, the model's entry from the
    user's record; no email, no key) and the Devin CLI's credentials.toml linked, never copied (devin.rs reads the key from
    it at each call)."""
    real = json.loads((Path.home() / ".config/tazuna/logins/devin.json").read_text())
    entry = [m for m in real.get("models", []) if m.get("id") == model]
    if not entry:
        sys.exit(f"{model} is not in your Devin sign-in's model list")
    logins = home / ".config/tazuna/logins"
    logins.mkdir(parents=True, exist_ok=True)
    (logins / "devin.json").write_text(json.dumps({"cli": True, "confirmed": True, "models": entry}))
    os.chmod(logins / "devin.json", 0o600)
    creds = next((c for c in (Path.home() / ".local/share/devin/credentials.toml", Path.home() / "Library/Application Support/devin/credentials.toml") if c.exists()), None)
    if not creds:
        sys.exit("no Devin CLI sign-in (devin auth login)")
    link = home / "Library/Application Support/devin/credentials.toml"
    link.parent.mkdir(parents=True, exist_ok=True)
    link.symlink_to(creds)


def prepare(work, claude_home, session=cases.SESSION, signin=None, model=None, history=False):
    """A run's own folder: HOME, repo (canonical path: tazuna keys conversations by it) and the prompt outside the repo."""
    shutil.rmtree(work, ignore_errors=True)
    (work / "repo").mkdir(parents=True)
    (work / "home").mkdir()
    repo = Path(os.path.realpath(work / "repo"))
    build_repo(repo)
    build_home(work / "home", repo, claude_home, session)
    if history:
        build_history(work / "home", repo)
    if signin == "devin":
        devin_login(work / "home", model)
    return repo


# ---- one run -------------------------------------------------------------------------------------------------------

def bench_login():
    """The claude CLI's own bench login (`claude setup-token`, in ~/.bench-token as guard.py reads it): a run's HOME of its
    own has no login of its own."""
    out = {}
    if os.environ.get("CLAUDE_CODE_OAUTH_TOKEN"):
        return out
    f = Path.home() / ".bench-token"
    for line in f.read_text().splitlines() if f.exists() else []:
        if line.startswith("export ") and "=" in line:
            k, v = line[7:].split("=", 1)
            out[k] = v.strip().strip('"')
    return out


def env_for(home, arm, extra=None):
    env = {**os.environ, "HOME": str(home), "TAZUNA_NO_WEB": "1", **(extra or {})}
    env.pop("TAZUNA_EARLIER_TOOL", None)
    env["TAZUNA_RECALL"] = "1" if arm == "search" else "0"
    if ARMS[arm]:
        env["TAZUNA_EARLIER_TOOL"] = ARMS[arm]
    return env


def follow_up(home):
    """The follow-up run's recording, from its HOME's run log (the earlier session's line is the first)."""
    rows = [json.loads(line) for line in (home / ".local/share/tazuna/runs.jsonl").read_text().splitlines() if line.strip()]
    planted = {*cases.SESSIONS, *(session for session, _, _ in cases.OTHERS)}
    rows = [r for r in rows if r.get("meta", {}).get("session_id") not in planted]
    recs = [r["meta"]["recording"] for r in rows if r.get("meta", {}).get("recording")]
    return rows, recs


def _text(content):
    """A tool result's content as text (a string, or a list of text blocks)."""
    if isinstance(content, str):
        return content
    return "\n".join(b.get("text", "") if isinstance(b, dict) else str(b) for b in content or [])


# The earlier session's recording seen from a tool: its folder named, or its lines (each starts {"t": N, "e": {...})
RECORDING = re.compile(r'\.local/share/tazuna|\.claude/projects|"e": \{"type"')


def trace(rows, recs):
    """From the follow-up's run log rows and recordings: the card (what went, tool offered), and tool calls by name as
    tazuna counts them (the lead's and its subagents', with the failed ones: a boss hook once refused the lead's)."""
    card, calls, failed, leak = None, {}, {}, None
    seen = {"tools": [], "first": None}  # the tools claude started with, and its first call's whole prompt in tokens
    lookups = set()  # the earlier tool's own calls: its output is the earlier conversation, which may name the folder
    for rec in dict.fromkeys(recs):
        for line in Path(rec).read_text().splitlines():
            e = json.loads(line).get("e") or {}
            if e.get("type") == "harness_earlier":
                card = e
            if e.get("type") == "system" and e.get("subtype") == "init":
                seen["tools"] = seen["tools"] or e.get("tools") or []
            if e.get("type") == "assistant" and seen["first"] is None and (u := (e.get("message") or {}).get("usage")):
                seen["first"] = sum(u.get(k) or 0 for k in ("input_tokens", "cache_creation_input_tokens", "cache_read_input_tokens"))
            # a run that reads tazuna's own data folder finds the earlier session's recording there (the no-pick arm did,
            # 2026-12-21): a leak, left out of the report
            # (the input check alone missed `grep -r 81731 ..`, 2026-12-21: its output has the lines, not its input)
            for b in (e.get("message") or {}).get("content") or [] if e.get("type") in ("assistant", "user") else []:
                if not isinstance(b, dict) or leak:
                    continue
                if b.get("type") == "tool_use" and str(b.get("name", "")).endswith("earlier"):
                    lookups.add(b.get("id"))
                elif b.get("type") == "tool_use" and RECORDING.search(json.dumps(b.get("input"))):
                    leak = f"{b.get('name')} {json.dumps(b.get('input'))[:200]}"
                elif b.get("type") == "tool_result" and b.get("tool_use_id") not in lookups and RECORDING.search(_text(b.get("content"))):
                    leak = f"a tool's output: {_text(b.get('content'))[:200]}"
    for r in rows:
        for name, c in (r.get("tools") or {}).items():
            name = re.sub(r"^mcp__(lean|tazuna_history)__", "", name)
            calls[name] = calls.get(name, 0) + c.get("calls", 0)
            failed[name] = failed.get(name, 0) + c.get("failed", 0)
    return card, calls, failed, leak, seen


def score(case, answer, repo):
    c = cases.CASES[case]
    if "check" in c:
        p = subprocess.run([sys.executable, "-c", c["check"]], cwd=repo, capture_output=True, text=True, timeout=60)
        return p.returncode == 0, {"check": (p.stdout + p.stderr)[-400:]}
    hits = [bool(re.search(m, answer or "", re.I)) for m in c["must"]]
    if "mustnt" in c:
        hits.append(not re.search(c["mustnt"], answer or "", re.I))
    return all(hits), {"must": hits}


def run_one(a, case, arm, rep):
    work = Path(a.root) / a.round / f"{case}-{arm}-{rep}"
    session = cases.session_of(case)
    unpicked = case.startswith("r-")
    repo = prepare(work, a.claude_home, session, a.signin, a.model, history=unpicked)
    prompt = work / "prompt.md"
    prompt.write_text(cases.CASES[case]["prompt"] + "\n")
    cmd = [a.bin, "--run", str(prompt), "--model", a.model, "--effort", a.effort, *a.extra.split()]
    if arm not in UNPICKED:
        cmd += ["--earlier", session]
    t0 = time.time()
    row = {"round": a.round, "case": case, "kind": kind(case), "arm": arm, "rep": rep, "model": a.model, "effort": a.effort, "extra": a.extra}
    try:
        p = subprocess.run(cmd, cwd=repo, env={**env_for(work / "home", arm, a.login), "PWD": str(repo)}, capture_output=True, text=True,
                           timeout=a.timeout, start_new_session=True)
        r = json.loads(p.stdout.strip().splitlines()[-1]) if p.stdout.strip() else {}
        if not r:
            row["error"] = (p.stderr or "no output")[-600:]
        elif r.get("is_error") or not r.get("num_turns"):
            # it never reached the model (a login, a refused flag): an error to rerun, not a failed answer
            row["error"] = f"no model turn: {(r.get('result') or '')[:300]}"
    except subprocess.TimeoutExpired:
        r, row["error"] = {}, "timeout"
    except ValueError as e:
        r, row["error"] = {}, f"unreadable result: {e}"
    row["secs"] = round(time.time() - t0, 1)
    answer = r.get("result") or ""
    u = r.get("usage") or {}
    row.update(answer=answer, inp=u.get("input_tokens"), cache_w=u.get("cache_creation_input_tokens"), cache_r=u.get("cache_read_input_tokens"),
               out=u.get("output_tokens"), turns=r.get("num_turns"), cost=r.get("total_cost_usd"))
    rows, recs = follow_up(work / "home")
    card, calls, failed, leak, seen = trace(rows, recs)
    if leak:
        # (where nothing is picked, looking there is what an agent does today: no leak, but said)
        row["dug" if unpicked else "leak"] = leak
    row.update(sent_chars=len(card["text"]) if card else 0, tool_offered=bool(card and card.get("tool")), earlier_calls=calls.get("earlier", 0),
               earlier_failed=failed.get("earlier", 0), tool_calls=sum(calls.values()), tools=calls,
               profile=next((r["meta"].get("profile") for r in rows if r.get("meta", {}).get("profile")), None))
    # the arm ran as planned: a pick went (or none), the tool offered where the arm has it
    offered = any(str(t).endswith("earlier") for t in seen["tools"])
    row.update(first_prompt=seen["first"], search_offered=offered, misnamed=sum(n for t, n in calls.items() if t.startswith("mcp__") and t.endswith("__earlier")))
    row["arm_ok"] = (card is None and offered == (arm == "search")) if arm in UNPICKED else (card is not None and row["tool_offered"] == (arm in ("with", "pointer")))
    row["ok"], detail = score(case, answer, repo)
    row.update(detail)
    if not unpicked and row["ok"] and not row.get("leak") and ((arm == "none" and case not in cases.WITHOUT_PICK) or (arm == "summary" and cases.IN_SUMMARY.get(case) is False)):
        row["leak"] = "passed with no way to the fact: the recording read by a way the trace does not see"
    if not a.keep:
        shutil.rmtree(work, ignore_errors=True)
    return row


# ---- the guard -----------------------------------------------------------------------------------------------------

def guard_state():
    """go, pause or stop: from bench/guard.py's files (its state fresh within 10 minutes)."""
    if (BENCH / "ABORT").exists():
        return "stop"
    try:
        fresh = time.time() - json.loads((BENCH / "guard.state.json").read_text())["at"] < 600
    except (OSError, ValueError, KeyError):
        fresh = False
    if not fresh:
        return "stop"
    return "pause" if (BENCH / "PAUSE").exists() else "go"


# ---- offline: no model -----------------------------------------------------------------------------------------------

def mcp_call(a, home, repo, env_extra, calls):
    """The tool server as claude starts it, asked directly: tools/list, then each call."""
    msgs = [{"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {"protocolVersion": "2025-06-18"}},
            {"jsonrpc": "2.0", "id": 1, "method": "tools/list"}]
    msgs += [{"jsonrpc": "2.0", "id": 2 + i, "method": "tools/call", "params": {"name": "earlier", "arguments": args}} for i, args in enumerate(calls)]
    p = subprocess.run([a.bin, "mcp"], cwd=repo, env={**os.environ, "HOME": str(home), **env_extra}, input="".join(json.dumps(m) + "\n" for m in msgs),
                       capture_output=True, text=True, timeout=60)
    out = {r["id"]: r for r in (json.loads(line) for line in p.stdout.splitlines() if line.strip())}
    tools = [t["name"] for t in out[1]["result"]["tools"]]
    texts = [out[2 + i].get("result", {}).get("content", [{}])[0].get("text", "") for i in range(len(calls))]
    return tools, texts


def own_loop(a, arm, n):
    """The own loop against a loopback Chat Completions stand-in (no upstream, no key): the tools it was offered, and what
    `earlier` returned when the stand-in asked for message `n`."""
    import http.server
    import threading

    seen = {"tools": None, "result": None}

    class Stand(http.server.BaseHTTPRequestHandler):
        def log_message(self, *_):
            pass

        def do_GET(self):
            self.send_error(404)

        def do_POST(self):
            if not self.path.endswith("/chat/completions"):
                self.send_error(404)
                return
            body = json.loads(self.rfile.read(int(self.headers.get("Content-Length") or 0)) or b"{}")
            names = [t.get("function", {}).get("name") for t in body.get("tools") or []]
            if seen["tools"] is None:
                seen["tools"] = names
            told = [m for m in body.get("messages", []) if m.get("role") == "tool"]
            if told:
                c = told[-1].get("content")
                seen["result"] = c if isinstance(c, str) else json.dumps(c)
            if not told and "earlier" in names:
                msg, finish = {"role": "assistant", "content": None, "tool_calls": [{"id": "call_1", "type": "function", "function": {"name": "earlier", "arguments": json.dumps({"message": n})}}]}, "tool_calls"
            else:
                msg, finish = {"role": "assistant", "content": "done"}, "stop"
            usage = {"prompt_tokens": 10, "completion_tokens": 1, "total_tokens": 11}
            base = {"id": "chatcmpl-earlier", "model": body.get("model"), "created": 1}
            self.send_response(200)
            if not body.get("stream"):
                self.send_header("Content-Type", "application/json")
                self.end_headers()
                self.wfile.write(json.dumps({**base, "object": "chat.completion", "usage": usage, "choices": [{"index": 0, "message": msg, "finish_reason": finish}]}).encode())
                return
            self.send_header("Content-Type", "text/event-stream")
            self.end_headers()
            delta = {"tool_calls": [dict(msg["tool_calls"][0], index=0)]} if finish == "tool_calls" else {"content": msg["content"]}
            for chunk in ({"role": "assistant"}, delta):
                self.wfile.write(f"data: {json.dumps({**base, 'object': 'chat.completion.chunk', 'choices': [{'index': 0, 'delta': chunk, 'finish_reason': None}]})}\n\n".encode())
            self.wfile.write(f"data: {json.dumps({**base, 'object': 'chat.completion.chunk', 'choices': [{'index': 0, 'delta': {}, 'finish_reason': finish}], 'usage': usage})}\n\n".encode())
            self.wfile.write(b"data: [DONE]\n\n")

    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Stand)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    work = Path(tempfile.mkdtemp(prefix=f"earlier-own-{arm}-"))
    try:
        repo = prepare(work, None)
        (work / "prompt.md").write_text("go on\n")
        url = f"http://127.0.0.1:{server.server_address[1]}/v1"
        cmd = [a.bin, "--run", str(work / "prompt.md"), "--earlier", cases.SESSION, "--provider", url, "--data", "any", "--price", "0,0,0",
               "--model", "stand-in", "--effort", "high", "--no-verify"]
        env = {**env_for(work / "home", arm, {"OPENAI_API_KEY": "sk-offline", "TAZUNA_CONTEXT_WINDOW": "200000"}), "PWD": str(repo)}
        p = subprocess.run(cmd, cwd=repo, env=env, capture_output=True, text=True, timeout=120)
        if seen["tools"] is None:
            seen["error"] = p.stderr.strip()[-300:] or p.stdout.strip()[-300:]
    finally:
        server.shutdown()
        shutil.rmtree(work, ignore_errors=True)
    return seen


def offline_search(a, fake):
    """Nothing picked: the tool offered in the search arm alone, the prompt the same in both, and each case's fact found by
    words an agent would search for, then read in full."""
    failures, sent = [], {}
    print("== nothing picked, the project's own history")
    for arm in ("today", "search"):
        work = Path(tempfile.mkdtemp(prefix=f"earlier-{arm}-"))
        repo = prepare(work, None, history=True)
        (work / "prompt.md").write_text("go on\n")
        out = work / "fake"
        out.mkdir()
        env = {**env_for(work / "home", arm, {"EARLIER_FAKE_DIR": str(out)}), "PATH": f"{fake}:{os.environ['PATH']}", "PWD": str(repo)}
        subprocess.run([a.bin, "--run", str(work / "prompt.md"), "--model", "claude-opus-5-5", "--effort", "medium", "--no-verify"], cwd=repo, env=env, capture_output=True, text=True, timeout=120)
        args = json.loads((out / "args.json").read_text())
        sent[arm] = json.loads((out / "sent.json").read_text())
        offered = any("LEAN_RECALL" in x for x in args) and any(t.endswith("__earlier") for t in next((args[i + 1] for i, x in enumerate(args[:-1]) if x == "--allowedTools"), "").split(","))
        print(f"{arm:8} earlier tool offered: {'yes' if offered else 'no'}")
        if offered != (arm == "search"):
            failures.append(f"{arm}: tool offered {offered}")
        shutil.rmtree(work, ignore_errors=True)
    if sent["today"] != sent["search"]:
        failures.append("the two arms send different messages")
    work = Path(tempfile.mkdtemp(prefix="earlier-search-"))
    repo = prepare(work, None, history=True)
    env = {"LEAN_RECALL": "1", "LEAN_TOOLS": "earlier"}
    for case, (fact, query) in cases.SEARCHES.items():
        _, (found,) = mcp_call(a, work / "home", repo, env, [{"query": query}])
        if fact is None:
            print(f"{case:10} “{query}”: {found.splitlines()[0][:90]}")
            continue
        n, pat = cases.planted()[fact]
        talk = next((m[1] for m in re.finditer(r"^\[(\w+)\] “(.+?)”", found, re.M) if m[2][:40] == cases.TITLE[:40]), None)
        named = talk is not None and bool(re.search(rf"^  message {n}\b", found.split(f"[{talk}]")[1].split("\n[")[0], re.M))
        _, (read,) = mcp_call(a, work / "home", repo, env, [{"conversation": talk or "", "message": n}])
        there = bool(re.search(pat, read))
        print(f"{case:10} “{query}”: {len(found):,} chars, message {n} named: {'yes' if named else 'no'}; the fact in it: {'yes' if there else 'no'}, read in full {len(read):,} chars")
        if not there or not named:
            failures.append(f"{case}: named {named}, fact in the message {there}")
    shutil.rmtree(work, ignore_errors=True)
    print()
    return failures


def offline(a):
    fake = Path(tempfile.mkdtemp(prefix="earlier-fake-"))
    shutil.copy(HERE / "fake-claude", fake / "claude")
    os.chmod(fake / "claude", 0o755)
    failures = []
    planted = cases.planted()
    for session, messages in cases.SESSIONS.items():
        print(f"== earlier session {session} ({len(messages)} messages)")
        # 1. what each arm sends, through the real headless path to a stand-in claude
        sent = {}
        for arm in (x for x in ARMS if x not in ("today", "search")):
            work = Path(tempfile.mkdtemp(prefix=f"earlier-{arm}-"))
            repo = prepare(work, None, session)
            (work / "prompt.md").write_text("go on\n")
            out = work / "fake"
            out.mkdir()
            cmd = [a.bin, "--run", str(work / "prompt.md"), "--model", "claude-opus-5-5", "--effort", "medium", "--no-verify"]
            if arm != "none":
                cmd += ["--earlier", session]
            env = {**env_for(work / "home", arm, {"EARLIER_FAKE_DIR": str(out)}), "PATH": f"{fake}:{os.environ['PATH']}", "PWD": str(repo)}
            p = subprocess.run(cmd, cwd=repo, env=env, capture_output=True, text=True, timeout=120)
            try:
                content = json.loads((out / "sent.json").read_text())
                text = content if isinstance(content, str) else "\n".join(b.get("text", "") for b in content if isinstance(b, dict))
                args = json.loads((out / "args.json").read_text())
            except OSError:
                failures.append(f"{session} {arm}: claude got no message ({p.stderr.strip()[-300:]})")
                continue
            mcp = next((args[i + 1] for i, x in enumerate(args[:-1]) if x == "--mcp-config" and "LEAN_EARLIER" in args[i + 1]), None)
            allowed = next((args[i + 1] for i, x in enumerate(args[:-1]) if x == "--allowedTools"), "")
            sent[arm] = text
            tool = mcp is not None and any(t.endswith("__earlier") for t in allowed.split(","))
            want = arm in ("with", "pointer")
            print(f"{arm:8} sent {len(text):6,} chars   earlier tool offered: {'yes' if tool else 'no'}")
            if tool != want:
                failures.append(f"{session} {arm}: tool offered {tool}, want {want}")
            shutil.rmtree(work, ignore_errors=True)
        # 2. the tool itself, as the agent would call it
        work = Path(tempfile.mkdtemp(prefix="earlier-mcp-"))
        repo = prepare(work, None, session)
        mine = {c: v for c, v in planted.items() if cases.session_of(c) == session}
        ns = sorted({n for n, _ in mine.values()})
        tools, texts = mcp_call(a, work / "home", repo, {"LEAN_EARLIER": session}, [{}] + [{"message": n} for n in ns])
        index, by_n = texts[0], dict(zip(ns, texts[1:]))
        only, _ = mcp_call(a, work / "home", repo, {"LEAN_EARLIER": session, "LEAN_TOOLS": "earlier"}, [])
        none, _ = mcp_call(a, work / "home", repo, {}, [])
        print(f"tool server lists: {tools}; repo profiles' server: {only}; without a pick: {none}")
        for want, got in ((True, "earlier" in tools), (["earlier"], only), (False, "earlier" in none)):
            if want != got:
                failures.append(f"{session} tool listing: want {want}, got {got}")
        print(f"index: {len(index):,} chars, {index.count(chr(10))} lines; message sizes: " + ", ".join(f"{n}: {len(t):,}" for n, t in by_n.items()))
        shutil.rmtree(work, ignore_errors=True)
        # 3. where each case's fact can be found
        summary = sent.get("summary", "")
        print(f"summary keeps messages {', '.join(re.findall(r'^Message (\d+)$', summary, re.M))} of {len(messages)}")
        print(f"{'case':16} {'msg':>3}  {'message':8}  in summary  in brief  via tool")
        for case, (n, pat) in mine.items():
            in_sum = bool(re.search(pat, summary))
            in_brief = bool(re.search(pat, sent.get("pointer", "")))
            via = bool(re.search(pat, by_n.get(n, "")))
            kept = "kept" if re.search(rf"^Message {n}$", summary, re.M) else "left out"
            print(f"{case:16} {n:>3}  {kept:8}  {'yes' if in_sum else 'no':10}  {'yes' if in_brief else 'no':8}  {'yes' if via else 'no'}")
            if not via:
                failures.append(f"{case}: fact not in the tool's message {n}")
            if in_sum != cases.IN_SUMMARY[case]:
                failures.append(f"{case}: fact {'in' if in_sum else 'not in'} the summary, so the case does not test what it says")
        print()
    failures += offline_search(a, fake)
    shutil.rmtree(fake, ignore_errors=True)
    # 4. the own loop: offered the tool only in the tool arms, and the call goes through to the recording
    n, pat = planted["middle"]
    for arm in ("summary", "with"):
        seen = own_loop(a, arm, n)
        offered = "earlier" in (seen["tools"] or [])
        got = bool(seen["result"] and re.search(pat, seen["result"]))
        print(f"own loop {arm:8} earlier offered: {'yes' if offered else 'no'}; its call returned the fact: {'yes' if got else 'no'}"
              + (f" ({seen['error']})" if seen.get("error") else ""))
        if offered != (arm == "with") or got != (arm == "with"):
            failures.append(f"own loop {arm}: offered {offered}, returned the fact {got}")
    print("\n" + ("offline check passed" if not failures else "FAILED:\n  " + "\n  ".join(failures)))
    return 1 if failures else 0


# ---- report --------------------------------------------------------------------------------------------------------

def report(a):
    rows = [json.loads(line) for line in RESULTS.read_text().splitlines() if line.strip()] if RESULTS.exists() else []
    if a.round:
        rows = [r for r in rows if r["round"] == a.round]
    if not rows:
        print("no rows")
        return 0
    bad = [r for r in rows if not r.get("arm_ok") or r.get("error") or r.get("leak")]
    mean = lambda xs: sum(xs) / len(xs) if xs else float("nan")  # noqa: E731
    arms = [x for x in ARMS if any(r["arm"] == x for r in rows)]
    print(f"{len(rows)} runs ({len(bad)} with an error, a leak or an arm that did not run as planned, left out)\n")
    print(f"{'case':12}" + "".join(f"{x:>22}" for x in arms))
    good = [r for r in rows if r not in bad]
    for case in [c for c in cases.CASES if any(r["case"] == c for r in rows)]:
        cells = []
        for x in arms:
            rs = [r for r in good if r["case"] == case and r["arm"] == x]
            cells.append(f"{sum(r['ok'] for r in rs)}/{len(rs)} ${mean([r['cost'] or 0 for r in rs]):.3f} e{mean([r['earlier_calls'] for r in rs]):.1f}" if rs else "-")
        print(f"{case:12}" + "".join(f"{c:>22}" for c in cells))
    print("\n(per cell: passed/runs, mean cost, mean `earlier` calls)\n")
    if dug := [r for r in good if r.get("dug")]:
        print("looked into tazuna's or claude's own files: " + ", ".join(f"{x} {sum(r['arm'] == x for r in dug)}/{sum(r['arm'] == x for r in good)}" for x in arms) + "\n")
    print(f"{'arm':8} {'pass':>6} {'cost':>8} {'effective':>10} {'input':>8} {'cache w':>8} {'cache r':>9} {'output':>7} {'calls':>6} {'secs':>6}")
    for x in arms:
        rs = [r for r in good if r["arm"] == x]
        eff = mean([(r["cost"] or 0) + (0 if r["ok"] else REDO[r["kind"]]) for r in rs])
        print(f"{x:8} {mean([r['ok'] for r in rs]):6.0%} {mean([r['cost'] or 0 for r in rs]):8.4f} {eff:10.3f} {mean([r['inp'] or 0 for r in rs]):8.0f} "
              f"{mean([r['cache_w'] or 0 for r in rs]):8.0f} {mean([r['cache_r'] or 0 for r in rs]):9.0f} {mean([r['out'] or 0 for r in rs]):7.0f} {mean([r['tool_calls'] for r in rs]):6.1f} {mean([r['secs'] for r in rs]):6.0f}")
    return 0


# ---- main ----------------------------------------------------------------------------------------------------------

def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--offline", action="store_true", help="no model call: wiring, and where each fact is reachable")
    ap.add_argument("--report", action="store_true")
    ap.add_argument("--dry-run", action="store_true", help="list the runs and stop")
    ap.add_argument("--bin", default=str(BENCH.parent / "target/release/tazuna"))
    ap.add_argument("--model", default="claude-opus-5-5")
    ap.add_argument("--effort", default="medium")
    ap.add_argument("--extra", default="", help="more tazuna flags, as --extra='--no-boss' (with =: they start with --)")
    ap.add_argument("--arms", default="none,summary,with,pointer", help="today,search for the r-* cases")
    ap.add_argument("--cases", default=",".join(c for c in cases.CASES if not c.startswith("r-")))
    ap.add_argument("--runs", type=int, default=2)
    ap.add_argument("--workers", type=int, default=4)
    ap.add_argument("--timeout", type=int, default=900)
    ap.add_argument("--round", default="")
    ap.add_argument("--root", default=str(Path.home() / "bench-homes/earlier"))
    ap.add_argument("--claude-home", default=str(Path.home() / "bench-homes/cc"), help="a claude home whose .claude.json each run starts with")
    ap.add_argument("--cap-usd", type=float, default=None, help="own-loop providers (no plan meter): stop once the rows' cost passes this")
    ap.add_argument("--keep", action="store_true", help="keep each run's folder")
    ap.add_argument("--signin", choices=["devin"], help="the own loop on a sign-in: each run's HOME signed in as yours is (with "
                    "--extra='--data any --provider https://server.codeium.com --key-env TAZUNA_SIGNIN_DEVIN --no-escalate')")
    a = ap.parse_args()
    a.bin = os.path.abspath(a.bin)  # runs start in their own repo
    if a.offline:
        return offline(a)
    if a.report:
        return report(a)
    a.round = a.round or time.strftime("r%m%d-%H%M")
    arms = a.arms.split(",")
    unknown = [x for x in arms if x not in ARMS] + [c for c in a.cases.split(",") if c not in cases.CASES]
    if unknown:
        sys.exit(f"unknown arm or case: {unknown}")
    done = set()
    if RESULTS.exists():
        done = {(r["round"], r["case"], r["arm"], r["rep"]) for r in map(json.loads, RESULTS.read_text().splitlines()) if not r.get("error")}
    # balanced order: each repeat runs every case's arms together, the arms' order turned each repeat
    jobs = [(c, arms[(i + rep) % len(arms)], rep) for rep in range(a.runs) for c in a.cases.split(",") for i in range(len(arms))]
    jobs = [j for j in jobs if (a.round, *j) not in done]
    own_loop = "--provider" in a.extra
    a.login = {} if own_loop else bench_login()
    if not own_loop and not (a.login or os.environ.get("CLAUDE_CODE_OAUTH_TOKEN")) and not a.dry_run:
        sys.exit("no claude login for the runs' own HOMEs: CLAUDE_CODE_OAUTH_TOKEN, or ~/.bench-token (`claude setup-token`)")
    print(f"round {a.round}: {len(jobs)} runs ({a.runs} per case and arm), {a.model} at {a.effort}{' ' + a.extra if a.extra else ''}")
    if a.dry_run:
        return 0
    if not Path(a.bin).exists():
        sys.exit(f"no binary at {a.bin}: cargo build --release first")
    if own_loop and a.cap_usd is None:
        sys.exit("an own-loop provider has no plan meter here: give --cap-usd")
    if not own_loop and guard_state() != "go":
        sys.exit("the usage guard is not running or says stop: start `python3 bench/guard.py &` first (bench/README.md)")
    spent, stop = 0.0, False
    with concurrent.futures.ThreadPoolExecutor(a.workers) as pool, RESULTS.open("a") as f:
        pending = set()
        for job in jobs:
            while not own_loop and (g := guard_state()) != "go":
                if g == "stop":
                    stop = True
                    break
                time.sleep(30)
            if stop or (a.cap_usd is not None and spent >= a.cap_usd):
                print("stopping: guard or cap")
                break
            pending.add(pool.submit(run_one, a, *job))
            while len(pending) >= a.workers:
                finished, pending = concurrent.futures.wait(pending, return_when=concurrent.futures.FIRST_COMPLETED)
                for fut in finished:
                    row = fut.result()
                    spent += row.get("cost") or 0
                    f.write(json.dumps(row) + "\n")
                    f.flush()
                    print(f"{row['case']:12} {row['arm']:8} {row['rep']} ok={row['ok']} cost={row.get('cost')} earlier={row['earlier_calls']} {row.get('error', '')[:80]}")
        for fut in concurrent.futures.as_completed(pending):
            row = fut.result()
            f.write(json.dumps(row) + "\n")
            print(f"{row['case']:12} {row['arm']:8} {row['rep']} ok={row['ok']} cost={row.get('cost')} earlier={row['earlier_calls']} {row.get('error', '')[:80]}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
