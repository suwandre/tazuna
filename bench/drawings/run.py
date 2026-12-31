#!/usr/bin/env python3
"""bench/drawings: does the desktop app's one sentence on pictures and diagrams (src/live.rs `WINDOW_RULE`) make a model draw
where it helps, and leave it where it does not? Since 2026-12-31 it speaks of sounds too. Nine questions (cases.py), each with the sentence and without it
(TAZUNA_WINDOW_RULE=0), through `tazuna app-server` as the window drives it, each run in a HOME and a repository of its own.

  python3 bench/drawings/run.py --offline                                   # no model: the arms are what they say
  GUARD_PAUSE_AT=95 GUARD_KILL_AT=99 GUARD_POLL=60 python3 bench/guard.py &
  python3 bench/drawings/run.py --harness drawings --round r1               # Opus 5.6 at low on the plan, 48 runs
  python3 bench/drawings/run.py --harness drawings --round r1 --own         # DeepSeek V4.1 Flash on Mortera, 24 runs
  python3 bench/drawings/run.py --harness drawings --round r2 --arms with --cases chime,chart   # one arm; --bin: another build's sentence
  python3 bench/drawings/run.py --report [--round r1]

(--harness: guard.py ends the runs of a command line that has it.) The plan's meter is read from each run's own recording as
well: no run starts at 95% of the 5-hour window (99% of the week), all stop at 99%.
"""
import argparse, concurrent.futures, hashlib, http.server, json, os, re, shutil, signal, statistics, subprocess, sys, threading, time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "earlier")]
import cases  # noqa: E402

RESULTS, BENCH = HERE / "results.jsonl", HERE.parent
SENTENCE = "Your answers show in a window that draws pictures"
OWN = {"model": "deepseek-v4.1-flash", "url": "https://mortera.cloud/v1", "key_env": "MORTERA_API_KEY", "effort": "high"}
ENDS = ("Done", "Ready", "Failed", "Stopped")
stop, meter, spent, lock, live = threading.Event(), {}, [0.0], threading.Lock(), set()


def exports(f):
    """A key file's `export NAME=value` lines (or the bare key, named after the file)."""
    out = {}
    for line in Path(f).read_text().splitlines():
        m = re.match(r"(?:export\s+)?([A-Z_0-9]+)=(.*)", line.strip())
        if m:
            out[m[1]] = m[2].strip().strip("\"'")
        elif line.strip() and not line.startswith("#"):
            out.setdefault(re.sub(r"\W", "_", Path(f).name.strip(".").removesuffix("-key")).upper() + "_API_KEY", line.strip())
    return out


def prepare(work, claude_home):
    shutil.rmtree(work, ignore_errors=True)
    repo, home = work / "shop", work / "home"
    for rel, text in cases.REPO.items():
        p = repo / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(text)
    (home / ".local/share/tazuna").mkdir(parents=True)
    if (Path(claude_home) / ".claude.json").exists():
        shutil.copy(Path(claude_home) / ".claude.json", home / ".claude.json")
    env = {**os.environ, "GIT_AUTHOR_NAME": "bench", "GIT_AUTHOR_EMAIL": "bench@example.invalid", "GIT_COMMITTER_NAME": "bench", "GIT_COMMITTER_EMAIL": "bench@example.invalid"}
    for c in (["init", "-q", "-b", "main"], ["add", "-A"], ["commit", "-qm", "the shop"]):
        subprocess.run(["git", *c], cwd=repo, env=env, check=True, capture_output=True)
    return Path(os.path.realpath(repo)), home


def drawn(text, repo):
    """What an answer draws: its Mermaid blocks by kind, its pictures (and whether the file is there), its tables."""
    fences = re.findall(r"```mermaid\s*\n(.*?)```", text, re.S)
    pics = re.findall(r"!\[[^\]\n]*\]\(<?([^)>\n]+?)>?(?:\s+\"[^\"]*\")?\)", text)
    there = lambda p: (Path(p.removeprefix("file://")) if p.startswith(("/", "file://")) else repo / p).exists()
    heard = [p for p in pics if re.search(r"\.(mp3|wav|ogg|m4a|flac|aac)$", p, re.I)]
    # (a link to a sound that is all of its line plays there too, as one named in code marks does under the answer)
    linked = re.findall(r"^\s*(?:[-*]\s+)?\[[^\]\n]+\]\(([^)\s]+\.(?:mp3|wav|ogg|m4a|flac|aac))\)\s*$", text, re.M | re.I)
    named = re.findall(r"`([^`\n]+\.(?:mp3|wav|ogg|m4a|flac|aac))`", text, re.I)
    pics = [p for p in pics if p not in heard]
    return {"sounds": [[p, there(p)] for p in heard], "sounds_linked": [[p, there(p)] for p in linked], "sounds_named": [[p, there(p)] for p in dict.fromkeys(named)], "mermaid": [re.sub(r"%%.*", "", f).strip().split(None, 1)[0] if f.strip() else "" for f in fences], "sources": fences,
            "pictures": [[p, there(p)] for p in pics], "tables": len(re.findall(r"^\s*\|?\s*:?-{3,}:?\s*\|", text, re.M))}


def recorded(home):
    """The run's recording: its messages' words, its result, tools called, the plan's meter last seen."""
    out = {"texts": [], "result": None, "tools": [], "meter": None, "first": None, "model": None}
    for f in sorted((home / ".local/share/tazuna/sessions").glob("*.jsonl")):
        for line in f.read_text(errors="replace").splitlines():
            try:
                e = json.loads(line).get("e") or {}
            except ValueError:
                continue
            if e.get("type") == "assistant" and not e.get("parent_tool_use_id"):
                m = e.get("message") or {}
                u = m.get("usage") or {}
                if out["first"] is None and u:
                    out["first"] = sum(u.get(k) or 0 for k in ("input_tokens", "cache_creation_input_tokens", "cache_read_input_tokens"))
                for b in m.get("content") or []:
                    if b.get("type") == "text":
                        out["texts"].append(b["text"])
                    elif b.get("type") == "tool_use":
                        out["tools"].append(b["name"])
            elif e.get("type") == "result":
                out["result"] = e
            elif e.get("type") == "rate_limit_event":
                w = (e.get("rate_limit_info") or {}).get("unifiedWindows") or {}
                out["meter"] = {k: round(100 * w[k]["utilization"], 1) for k in ("five_hour", "seven_day") if w.get(k, {}).get("utilization") is not None} or out["meter"]
                if (e.get("rate_limit_info") or {}).get("isUsingOverage"):
                    out["meter"] = {**(out["meter"] or {}), "paid": True}
    return out


def note_meter(m):
    if not m:
        return
    with lock:
        meter.update(m)
    if m.get("paid") or m.get("five_hour", 0) >= 99 or m.get("seven_day", 0) >= 99.5:
        stop.set()
        for p in list(live):
            try:
                os.killpg(p.pid, signal.SIGTERM)
            except ProcessLookupError:
                pass


def may_start(a):
    if stop.is_set() or (BENCH / "ABORT").exists():
        return False
    if a.own or a.offline:
        return spent[0] < a.cap_usd
    return not (BENCH / "PAUSE").exists() and meter.get("five_hour", 0) < 95 and meter.get("seven_day", 0) < 99


def one(a, case, arm, rep):
    if not may_start(a):
        return None
    c, work = cases.CASES[case], Path(a.root) / a.round / hashlib.sha256(f"{a.tag} {case} {arm} {rep}".encode()).hexdigest()[:8]  # (the model sees its folder: no arm in the name)
    repo, home = prepare(work, a.claude_home)
    if a.offline:  # the stand-in, a model server as the user adds one
        d = home / ".local/share/tazuna/model-servers"; d.mkdir(parents=True)
        (d / f"{a.pick['key_env']}.json").write_text(json.dumps({"name": "Stand In", "url": a.pick["url"], "key": "", "models": [a.pick["model"]], "efforts": ["low", "high"]}))
    env = {**os.environ, **a.keys, "HOME": str(home), "PWD": str(repo), "TAZUNA_NO_UPDATE_CHECK": "1", "TAZUNA_WINDOW_RULE": "1" if arm == "with" else "0"}
    row = {"round": a.round, "case": case, "wants": c["wants"], "arm": arm, "rep": rep, "model": a.pick["model"], "effort": a.pick["effort"]}
    p = subprocess.Popen([a.bin, "app-server", "--allow-non-git", "--data", "any", *a.flags], cwd=repo, env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, start_new_session=True)
    live.add(p)
    views, seen = [], {"at": None}

    def read():
        for line in p.stdout:
            if line.startswith("{"):
                v = json.loads(line)
                if v.get("type") == "view":
                    views.append({k: v.get(k) for k in ("activity", "turns", "waiting", "cost", "usage", "model", "effort", "profile")})
    threading.Thread(target=read, daemon=True).start()
    op = lambda **k: (p.stdin.write(json.dumps(k) + "\n"), p.stdin.flush())
    try:
        t0 = time.time()
        while not views and time.time() - t0 < 20:
            time.sleep(.05)
        # (a provider's model is there once its list is read; nothing is sent to another model)
        picked = lambda: bool(views) and (views[-1]["model"], views[-1]["effort"]) == (a.pick["model"], a.pick["effort"])
        for _ in range(12):
            op(op="model", **a.pick)
            t0 = time.time()
            while not picked() and time.time() - t0 < 2:
                time.sleep(.05)
            if picked():
                break
        else:
            raise OSError(f"the core stayed on {views[-1]['model'] if views else 'nothing'}")
        op(op="mode", mode="full")
        n, t0, busy = len(views), time.time(), False
        op(op="send", text=c["prompt"], agent=True)  # (past the router: its check is the same in both arms)
        while True:
            time.sleep(.1)
            v = views[-1] if len(views) > n else {}
            busy = busy or any(x["activity"] not in ENDS for x in views[n:])
            if v.get("waiting"):
                row["asked"] = str(v["waiting"])[:300]; break
            if busy and v.get("activity") in ENDS:
                break
            if p.poll() is not None or stop.is_set() or time.time() - t0 > a.timeout:
                row["error"] = "ended" if p.poll() is not None else "stopped" if stop.is_set() else "timeout"; break
        row["secs"] = round(time.time() - t0, 1); time.sleep(.4)
    except OSError as e:
        row["error"] = str(e)
    finally:
        live.discard(p)
        try:
            p.stdin.close(); p.wait(5)
        except (subprocess.TimeoutExpired, OSError):
            os.killpg(p.pid, signal.SIGTERM)
    r = recorded(home); note_meter(r["meter"])
    e, text = r["result"] or {}, "\n\n".join(r["texts"])
    u, answer = e.get("usage") or {}, e.get("result") or (r["texts"] or [""])[-1]
    if not r["result"] or e.get("is_error"):
        row.setdefault("error", f"no result: {str(e.get('result'))[:200]}")
    row.update(model_ran=(views[-1] if views else {}).get("model"), profile=(views[-1] if views else {}).get("profile"), first_prompt=r["first"], turns=e.get("num_turns"), tools=r["tools"],
               inp=u.get("input_tokens"), cache_w=u.get("cache_creation_input_tokens"), cache_r=u.get("cache_read_input_tokens"), out=u.get("output_tokens"), cost=e.get("total_cost_usd"), meter=r["meter"], answer=answer, **drawn(answer, repo))
    row["earlier_drawn"] = len(re.findall(r"```mermaid|!\[", text)) - len(re.findall(r"```mermaid|!\[", answer))
    row["ok"] = all(re.search(m, answer, re.I) for m in c["must"])
    if "check" in c:
        t = subprocess.run([sys.executable, "-c", c["check"]], cwd=repo, capture_output=True, text=True, timeout=60)
        row["ok"], row["check"] = row["ok"] and t.returncode == 0, (t.stdout + t.stderr)[-300:]
    if a.own:
        cost = row["cost"] or sum((row[k] or 0) * x for k, x in zip(("inp", "cache_w", "cache_r", "out"), a.price)) / 1e6
        with lock:
            spent[0] += cost
        row["cost"] = round(cost, 6)
    if row["pictures"] and not a.offline:   # the pictures an answer shows, to be looked at
        keep = Path(a.root) / a.round / "pictures"
        keep.mkdir(parents=True, exist_ok=True)
        for k, (q, there) in enumerate(row["pictures"]):
            if there:
                shutil.copy(Path(q) if q.startswith("/") else repo / q, keep / f"{a.tag}-{case}-{arm}-{rep}-{k}{Path(q).suffix}")
    shutil.rmtree(work, ignore_errors=True)
    return row


def report(rows):
    med = lambda v: statistics.median([x for x in v if x is not None] or [0])
    for model in dict.fromkeys(r["model"] for r in rows):
        mine = [r for r in rows if r["model"] == model and not r.get("error")]
        print(f"\n{model} {mine[0]['effort'] if mine else ''}: {len(mine)} runs, {sum(1 for r in rows if r['model'] == model and r.get('error'))} failed")
        print(f"{'question':<9} {'wants':<8} {'arm':<8} {'n':>2} {'right':>5} {'diagrams':>8} {'pictures':>8} {'sounds':>6} {'tables':>6} {'chars':>6} {'out':>6} {'turns':>5} {'secs':>6} {'cost':>8}")
        for case in [*cases.CASES, "(no)", "(all)"]:
            for arm in ("without", "with"):
                v = [r for r in mine if r["arm"] == arm and (r["case"] == case or case == "(all)" or (case == "(no)" and r["wants"] == "no"))]
                if v:
                    f = statistics.mean if case[0] == "(" else med
                    print(f"{case:<9} {v[0]['wants'] if case[0] != '(' else '':<8} {arm:<8} {len(v):>2} {sum(r['ok'] for r in v):>5} {sum(bool(r['mermaid']) for r in v):>8} {sum(any(t for _, t in r['pictures']) for r in v):>8} {sum(any(t for _, t in r.get('sounds', [])) for r in v):>6} {sum(r['tables'] > 0 for r in v):>6} "
                          f"{f([len(r['answer']) for r in v]):>6.0f} {f([r['out'] or 0 for r in v]):>6.0f} {f([r['turns'] or 0 for r in v]):>5.1f} {f([r['secs'] for r in v]):>6.1f} {f([r['cost'] or 0 for r in v]):>8.4f}")


def offline(a):
    """Both arms against a stand-in model: the sentence is in the prompt of one alone, and what is drawn is counted."""
    asked = []

    class H(http.server.BaseHTTPRequestHandler):
        def log_message(self, *x): pass
        def do_GET(self):
            b = b'{"data": [{"id": "stand-in"}]}'; self.send_response(200); self.send_header("Content-Length", str(len(b))); self.end_headers(); self.wfile.write(b)
        def do_POST(self):
            asked.append(self.rfile.read(int(self.headers["Content-Length"])).decode())
            said = "Here:\n\n```mermaid\nflowchart LR\n  A --> B\n```\n\n![a](README.md) ![b](gone.png)\n\n| a | b |\n|---|---|\n| worker | queue reserved |"
            self.send_response(200); self.send_header("Content-Type", "text/event-stream"); self.end_headers()
            for o in ({"choices": [{"delta": {"content": said}}]}, {"choices": [], "usage": {"prompt_tokens": 900, "completion_tokens": 40}}):
                self.wfile.write(b"data: " + json.dumps(o).encode() + b"\n\n")
            self.wfile.write(b"data: [DONE]\n\n"); self.close_connection = True
    s = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H); threading.Thread(target=s.serve_forever, daemon=True).start()
    url = f"http://127.0.0.1:{s.server_address[1]}/v1"
    a.pick, a.keys, a.tag, a.price, a.own, a.round = {"model": "stand-in", "url": url, "key_env": "TAZUNA_MODEL_SERVER_" + hashlib.sha256(url.encode()).hexdigest().upper(), "effort": "low"}, {}, "off", (0, 0, 0, 0), True, "offline"
    for arm in ("with", "without"):
        asked.clear(); r = one(a, "flow", arm, 0)
        assert r and not r.get("error"), r
        told = [q.count(SENTENCE) for q in asked]
        assert told and all(t == (arm == "with") for t in told), (arm, told)
        assert (r["mermaid"], r["pictures"], r["tables"], r["ok"]) == (["flowchart"], [["README.md", True], ["gone.png", False]], 1, True), r
    bad = subprocess.run([sys.executable, "-m", "unittest", "-q"], cwd=prepare(Path(a.root) / "offline/fixture", a.claude_home)[0], capture_output=True, text=True)
    assert bad.returncode == 0, bad.stderr
    broken = subprocess.run([sys.executable, "-c", cases.FIXED], cwd=Path(a.root) / "offline/fixture/shop", capture_output=True, text=True)
    assert broken.returncode and "500" in broken.stderr, "the fix's check must fail before the fix"
    print("ok: each arm is what it says, the fixture's tests pass, the fix's check fails before it")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    for f in ("--offline", "--report", "--own"):
        ap.add_argument(f, action="store_true")
    ap.add_argument("--harness"); ap.add_argument("--round", default=""); ap.add_argument("--arms", default="with,without"); ap.add_argument("--runs", type=int, default=3); ap.add_argument("--workers", type=int, default=4)
    ap.add_argument("--cases", default=",".join(cases.CASES)); ap.add_argument("--timeout", type=int, default=300); ap.add_argument("--cap-usd", type=float, default=.25)
    ap.add_argument("--bin", default=str(BENCH.parent / "target/debug/tazuna")); ap.add_argument("--root", default=str(Path.home() / "bench-homes/drawings")); ap.add_argument("--claude-home", default=str(Path.home() / "bench-homes/cc"))
    a = ap.parse_args(); a.flags = []
    if a.offline:
        return offline(a)
    rows = [json.loads(x) for x in RESULTS.read_text().splitlines()] if RESULTS.exists() else []
    if a.report:
        return report([r for r in rows if not a.round or r["round"] == a.round])
    assert a.round, "--round"
    had = {(r["model"], r["case"], r["arm"], r["rep"]) for r in rows if r["round"] == a.round and not r.get("error")}
    if a.own:
        a.pick, a.keys, a.tag, a.price = OWN, exports(Path.home() / ".mortera-key"), "ds", (.121, .121, .0121, .604)
        jobs = [(c, arm, i) for i in range(2) for c in a.cases.split(",") for arm in a.arms.split(",") if arm == "with" or i == 0]
    else:
        # (the repo profile: what a project of more than fifty files starts with, claude's own prompt and tools)
        a.pick, a.keys, a.tag, a.flags = {"model": "claude-opus-5-6", "url": None, "key_env": None, "effort": "low"}, exports(Path.home() / ".bench-token"), "op", ["--profile", "repo"]
        jobs = [(c, arm, i) for i in range(a.runs) for c in a.cases.split(",") for arm in a.arms.split(",")]
    jobs = [j for j in jobs if (a.pick["model"], *j) not in had]
    print(f"{len(jobs)} runs of {a.pick['model']}", flush=True)
    with concurrent.futures.ThreadPoolExecutor(a.workers) as ex, open(RESULTS, "a") as f:
        for r in concurrent.futures.as_completed([ex.submit(one, a, *j) for j in jobs]):
            r = r.result()
            if r is None:
                continue
            with lock:
                f.write(json.dumps(r).replace(str(Path.home()), "~") + "\n"); f.flush()
            print(f"{r['case']:<7} {r['arm']:<8} {r['rep']} {'ERROR ' + r['error'] if r.get('error') else 'right' if r['ok'] else 'WRONG'} diagrams {r['mermaid']} pictures {r['pictures']} sounds {r['sounds']}{r['sounds_linked'] or ''}{r['sounds_named'] or ''} {r.get('secs')} s ${r['cost']} first {r['first_prompt']} {r['profile']} meter {r['meter'] or ''} {('asked ' + r['asked']) if r.get('asked') else ''}", flush=True)
    print("done; meter", meter, "own loop $", round(spent[0], 4), "STOPPED" if stop.is_set() else "")


if __name__ == "__main__":
    main()
