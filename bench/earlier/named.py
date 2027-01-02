#!/usr/bin/env python3
"""bench/earlier/named: a message that names an earlier chat by its ID ("as in chat k7m2p", 0.26.0). Does the model get what
it needs, and what does that cost beside the same question without an ID?

  python3 bench/earlier/named.py --offline                                  # no model: IDs, what is sent, the old build sends none
  GUARD_PAUSE_AT=95 GUARD_KILL_AT=99 GUARD_POLL=60 python3 bench/guard.py &
  python3 bench/earlier/named.py --harness named --round r1 --old OLD-BINARY
  python3 bench/earlier/named.py --harness named --round r1 --own --box PROFILE --root /tmp/named   # DeepSeek V4.1 Flash on Mortera, boxed
  python3 bench/earlier/named.py --report --round r1

Arms: `named` (this build: a short chat goes along whole, a long one by its outline, once, and the `earlier` tool reads the
rest), `full` (a build that sends a long one's 16,000-character summary, as a picked conversation's: --full), `before` (the
same message on the build before, which has the tool alone: --old), `words` (no ID, only words; the tool searches). All through
`tazuna app-server`, as the window sends a typed message (`tazuna --run` takes no IDs). The project, its five conversations
and the facts are cases.py's; one more conversation is another project's. Each run has a HOME and a repository of its own.
"""
import argparse, concurrent.futures, hashlib, json, os, re, shutil, signal, statistics, subprocess, sys, threading, time
from pathlib import Path

HERE = Path(__file__).resolve().parent
BENCH = HERE.parent
sys.path.insert(0, str(HERE))
import cases  # noqa: E402
import run  # noqa: E402

RESULTS = HERE / "named.jsonl"
ENDS = ("Done", "Ready", "Failed", "Stopped")
# another project's conversation: the tool alone does not look outside the project it runs in
ELSEWHERE = ("earlier-mailer", 6, [
    ("The mailer gives up at the first timeout. Can you add retries?",
     [cases.bash("grep -n 'def send' -A6 mailer/client.py", "12:def send(msg):\n13-    return http.post(URL, json=msg, timeout=10)")],
     "Done: `send` now tries four times in all. It waits 250 ms after the first failure, doubles the wait each time and adds up to 10% of random jitter. "
     "A 4xx answer is not tried again.\n"),
    ("Good, that is how we do retries from now on.", [], "Noted. The numbers are constants at the top of `mailer/client.py`.\n"),
])
LONG, CI, AUDIT, MAIL = cases.SESSION, "earlier-ci-clock", "earlier-audit-log", ELSEWHERE[0]
C = cases.CASES
# {0}, {1}: the chats named. `words`: the same without an ID, as a user would ask today
CASES = {
    "answer": {**C["middle"], "names": [LONG], "prompt": "Look at chat {0}: until what date do we keep accepting the legacy auth header, which header is it, and why that date? Answer briefly.", "words": C["r-middle"]["prompt"]},
    "output": {**C["output"], "names": [LONG], "prompt": "One of the rounding tests turned out to be flaky in chat {0}. Which test was it, and which pytest-randomly seed made it fail? Answer briefly.", "words": C["r-output"]["prompt"]},
    "long": {**C["long-answer"], "names": [LONG], "prompt": "What was step 5 of the refunds_v2 migration plan from chat {0}, including the batch size and the pause? Answer briefly.", "words": C["r-long"]["prompt"]},
    "change": {**C["cutoff"], "names": [LONG], "prompt": "Implement the legacy header cutoff we agreed on in chat {0}. Keep everything else as it is.", "words": C["r-cutoff"]["prompt"]},
    "short": {"names": [CI], "prompt": "What was wrong in chat {0}, and how did we fix it? Answer briefly.", "must": [r"midnight|real clock|wall clock|current time", r"fixed `?now|`now`|fixed (time|clock|date)|inject|pass"]},
    "two": {"names": [AUDIT, LONG], "prompt": "Compare the backfills planned in chat {0} and chat {1}: which column does each fill, in batches of how many rows, with what pause between batches? Answer briefly.",
            "must": [r"actor_id", r"\bcurrency\b", r"2[,.]?000", r"5[,.]?000", r"100 ?ms", r"200 ?ms"]},
    "elsewhere": {"names": [MAIL], "prompt": "I want retries here like in chat {0}. How many attempts, what first wait and how much jitter was that? Answer briefly, change nothing yet.", "must": [r"\b(4|four)\b", r"250 ?ms", r"10 ?%"]},
    # the answer is in the last messages, or in the full summary and cut off in the outline, or spread over the whole chat
    "latest": {**C["latest"], "names": [LONG], "prompt": "What rate limit and burst did we settle on for the public API in chat {0}? Answer briefly."},
    "held": {"names": [LONG], "prompt": "Which two problems did the review of the token bucket find in chat {0}? Answer briefly.", "must": [r"thread|lock|race|concurren", r"starts? (out )?full|full (burst|bucket)|whole burst|after a (deploy|restart)|burst right"]},
    "open": {"names": [LONG], "prompt": "What did we decide in chat {0} that is not built yet? Answer briefly.", "must": [r"X-Ledger|legacy", r"rate limit|120", r"refunds_v2|migration"]},
    "wide": {"names": [LONG], "prompt": "Give me an overview of chat {0} in at most eight short points, so that I can go on with it.",
             "must": [r"Decimal", r"CSV", r"X-Ledger|legacy|Bramblecote", r"rate limit|120", r"refunds_v2|migration", r"flaky|intermittent|order-dependent|sometimes fails|rounding test"]},
    "never": {**C["r-never"], "names": [LONG], "prompt": "Which Redis version did we settle on for the job queue in chat {0}? Answer briefly."},
}
OWN = {"model": "deepseek-v4.1-flash", "url": "https://mortera.cloud/v1", "key_env": "MORTERA_API_KEY", "effort": "high"}
ARMS = ("named", "full", "before", "words")
stop, meter, spent, lock, live = threading.Event(), {}, [0.0], threading.Lock(), set()


def handle(session):
    """The ID a user copies: recall.rs `handle` (FNV-1a over the conversation's id)."""
    h = 0xcbf29ce484222325
    for b in session.encode():
        h = (h ^ b) * 0x100000001b3 & 0xffffffffffffffff
    return "".join("abcdefghijkmnpqrstuvwxyz23456789"[h >> (i * 5) & 31] for i in range(5))


def prompt_of(case, arm):
    c = CASES[case]
    return c["words"] if arm == "words" else c["prompt"].format(*map(handle, c["names"]))


def prepare(work, claude_home):
    repo = run.prepare(work, claude_home, history=True)
    data, other = work / "home/.local/share/tazuna", work / "mailer"
    other.mkdir()
    session, days, messages = ELSEWHERE
    ts, rec = int(time.time()) - days * 86400, data / "sessions/mailer-1.jsonl"
    rec.write_text("".join(json.dumps(x) + "\n" for x in run.recording(other, session, messages)))
    with open(data / "runs.jsonl", "a") as f:
        f.write(json.dumps({"ts": ts, "prompt": messages[0][0], "cost_usd": 0.1, "meta": {"session_id": session, "cwd": os.path.realpath(other), "recording": str(rec), "model": cases.MODEL}}) + "\n")
    return repo


def drive(a, binary, repo, env, prompt):
    """One message through the app server, as the window sends one. The last view, or why it did not end."""
    box = ["sandbox-exec", "-f", a.box] if a.box else []
    p = subprocess.Popen([*box, binary, "app-server", "--allow-non-git", "--data", "any", *a.flags], cwd=repo, env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, start_new_session=True)
    live.add(p)
    views, error = [], None

    def read():
        for line in p.stdout:
            if line.startswith("{") and (v := json.loads(line)).get("type") == "view":
                views.append({k: v.get(k) for k in ("activity", "waiting", "model", "effort", "profile")})
    threading.Thread(target=read, daemon=True).start()
    op = lambda **k: (p.stdin.write(json.dumps(k) + "\n"), p.stdin.flush())
    try:
        t0 = time.time()
        while not views and time.time() - t0 < 20:
            time.sleep(.05)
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
        op(op="send", text=prompt)
        while True:
            time.sleep(.1)
            busy = busy or any(x["activity"] not in ENDS for x in views[n:])
            if views[n:] and views[-1].get("waiting"):
                error = f"asked: {str(views[-1]['waiting'])[:200]}"; break
            if busy and views[-1]["activity"] in ENDS:
                break
            if p.poll() is not None or stop.is_set() or time.time() - t0 > a.timeout:
                error = "ended" if p.poll() is not None else "stopped" if stop.is_set() else "timeout"; break
        secs = round(time.time() - t0, 1)
        time.sleep(.4)
        return views[-1], secs, error
    except OSError as e:
        return {}, 0, str(e)
    finally:
        live.discard(p)
        try:
            p.stdin.close(); p.wait(5)
        except (subprocess.TimeoutExpired, OSError):
            try:
                os.killpg(p.pid, signal.SIGTERM)
            except ProcessLookupError:
                pass


def note_meter(m):
    if not m:
        return
    with lock:
        meter.update(m)
    if m.get("paid") or m.get("five_hour", 0) >= 99 or m.get("seven_day", 0) >= 99.5:
        stop.set()


def one(a, case, arm, rep):
    if stop.is_set() or spent[0] >= a.cap_usd or (a.guarded and (run.guard_state() != "go" or meter.get("five_hour", 0) >= 95 or meter.get("seven_day", 0) >= 99)):
        return None
    work = Path(a.root) / a.round / hashlib.sha256(f"{case} {arm} {rep}".encode()).hexdigest()[:8]  # (the model sees its folder: no arm in the name)
    repo, home = prepare(work, a.claude_home), work / "home"
    env = {**os.environ, **a.keys, "HOME": str(home), "PWD": str(repo), "TAZUNA_NO_UPDATE_CHECK": "1", "TAZUNA_NO_WEB": "1"}
    for k in ("TAZUNA_RECALL", "TAZUNA_EARLIER_TOOL"):
        env.pop(k, None)
    prompt = prompt_of(case, arm)
    view, secs, error = drive(a, {"before": a.old, "full": a.full}.get(arm, a.bin), repo, env, prompt)
    rows, recs = run.follow_up(home)
    card, calls, _, dug, seen = run.trace(rows, recs)
    e, first, m = {}, None, None
    for rec in dict.fromkeys(recs):
        for line in Path(rec).read_text(errors="replace").splitlines():
            x = json.loads(line).get("e") or {}
            if x.get("type") == "result":
                e = x
            elif x.get("type") == "rate_limit_event":
                i = x.get("rate_limit_info") or {}
                m = {k: round(100 * w["utilization"], 1) for k, w in (i.get("unifiedWindows") or {}).items() if w.get("utilization") is not None}
                if i.get("isUsingOverage"):
                    m["paid"] = True
    note_meter(m)
    u, answer = e.get("usage") or {}, e.get("result") or ""
    row = {"round": a.round, "case": case, "arm": arm, "rep": rep, "model": a.pick["model"], "effort": a.pick["effort"], "prompt": prompt, "profile": view.get("profile"), "secs": secs}
    if error or not e or e.get("is_error"):
        row["error"] = error or f"no result: {str(e.get('result'))[:200]}"
    with lock:
        spent[0] += (e.get("total_cost_usd") or 0) if a.own else 0
    c = CASES[case]
    if "check" in c:
        t = subprocess.run([sys.executable, "-c", c["check"]], cwd=repo, capture_output=True, text=True, timeout=60)
        ok, detail = t.returncode == 0, (t.stdout + t.stderr)[-300:]
    else:
        detail = [bool(re.search(p, answer, re.I)) for p in c["must"]] + ([not re.search(c["mustnt"], answer, re.I)] if "mustnt" in c else [])
        ok = all(detail)
    row.update(ok=ok, detail=detail, answer=answer, first_prompt=seen["first"], inp=u.get("input_tokens"), cache_w=u.get("cache_creation_input_tokens"), cache_r=u.get("cache_read_input_tokens"), out=u.get("output_tokens"),
               turns=e.get("num_turns"), cost=e.get("total_cost_usd"), sent_chars=len(card["text"]) if card else 0, chats=[x.get("handle") for x in (card or {}).get("chats") or []],
               earlier_calls=calls.get("earlier", 0), tools=calls, dug=dug, meter=m, sent=(card or {}).get("text") if a.offline else None)
    # the arm ran as planned: the named chats' summaries went along in `named` alone
    row["arm_ok"] = row["chats"] == [handle(s) for s in c["names"]] if arm in ("named", "full") else not card
    if not a.keep:
        shutil.rmtree(work, ignore_errors=True)
    return row


def report(rows):
    mean = lambda v: statistics.mean([x or 0 for x in v]) if v else float("nan")  # noqa: E731
    for model in dict.fromkeys(r["model"] for r in rows):
        mine = [r for r in rows if r["model"] == model]
        good = [r for r in mine if not r.get("error") and r["arm_ok"]]
        print(f"\n{model}: {len(good)} runs, {len(mine) - len(good)} left out (an error, or not as planned)")
        print(f"{'case':<10} {'arm':<7} {'right':>6} {'cost':>8} {'secs':>6} {'turns':>5} {'sent':>6} {'earlier':>7} {'tools':>5} {'dug':>4}")
        ran = {r["arm"] for r in good}
        pooled = [c for c in CASES if {r["arm"] for r in good if r["case"] == c} == ran]
        for case in [*CASES, "(all)", "(shared)"]:
            for arm in ARMS:
                v = [r for r in good if r["arm"] == arm and (r["case"] == case or case == "(all)" or (case == "(shared)" and r["case"] in pooled))]
                if v:
                    print(f"{case:<10} {arm:<7} {sum(r['ok'] for r in v):>3}/{len(v):<2} {mean([r['cost'] for r in v]):>8.4f} {mean([r['secs'] for r in v]):>6.1f} {mean([r['turns'] for r in v]):>5.1f} {mean([r['sent_chars'] for r in v]):>6.0f} "
                          f"{mean([r['earlier_calls'] for r in v]):>7.1f} {mean([sum(r['tools'].values()) for r in v]):>5.1f} {sum(bool(r['dug']) for r in v):>4}")


def offline(a):
    """Without a model: a stand-in claude gets the message. Named, each case's chats go along (the facts the summary holds are in
    it); the build before and a message without an ID send the message alone."""
    import tempfile
    fake = Path(tempfile.mkdtemp(prefix="named-fake-"))
    shutil.copy(HERE / "fake-claude", fake / "claude"); os.chmod(fake / "claude", 0o755)
    a.round, a.keys = "offline", {"PATH": f"{fake}:{os.environ['PATH']}", "EARLIER_FAKE_DIR": str(fake)}
    whole = {"answer": False, "output": False, "long": False, "short": True, "two": False, "elsewhere": True, "latest": True, "held": False, "open": True, "wide": True}
    for case, c in CASES.items():
        for arm in ARMS:
            if arm == "words" and "words" not in c or arm in ("before", "full") and not {"before": a.old, "full": a.full}[arm]:
                continue
            (fake / "sent.json").unlink(missing_ok=True)
            r = one(a, case, arm, 0)
            sent = json.loads((fake / "sent.json").read_text())
            sent = sent if isinstance(sent, str) else "\n".join(b.get("text", "") for b in sent)
            assert r["arm_ok"], (case, arm, r)
            assert prompt_of(case, arm) in sent, (case, arm)
            if arm in ("before", "words"):
                assert sent.strip() == prompt_of(case, arm), (case, arm, sent[:400])
            elif arm == "named" and case in whole:
                assert all(re.search(p, sent, re.I) for p in c["must"]) == whole[case], (case, [bool(re.search(p, sent, re.I)) for p in c["must"]])
            print(f"{case:<10} {arm:<7} {len(sent):>6,} characters sent, chats {r['chats']}")
    shutil.rmtree(fake, ignore_errors=True)
    print("ok")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--offline", action="store_true"); ap.add_argument("--report", action="store_true"); ap.add_argument("--own", action="store_true", help="the own loop on OWN, a paid provider: --cap-usd")
    ap.add_argument("--cap-usd", type=float, default=.25); ap.add_argument("--box", default="", help="a sandbox-exec profile for the runs (another provider's model has a shell)"); ap.add_argument("--keep", action="store_true")
    ap.add_argument("--harness"); ap.add_argument("--round", default=""); ap.add_argument("--runs", type=int, default=2); ap.add_argument("--workers", type=int, default=4)
    ap.add_argument("--cases", default=",".join(CASES)); ap.add_argument("--arms", default=",".join(ARMS)); ap.add_argument("--timeout", type=int, default=420)
    ap.add_argument("--bin", default=str(BENCH.parent / "target/release/tazuna")); ap.add_argument("--old", default="", help="the build before (arm `before`)"); ap.add_argument("--full", default="", help="a build with the full summary (arm `full`)")
    ap.add_argument("--model", default="claude-opus-5-6"); ap.add_argument("--effort", default="low")
    ap.add_argument("--root", default=str(Path.home() / "bench-homes/named")); ap.add_argument("--claude-home", default=str(Path.home() / "bench-homes/cc"))
    a = ap.parse_args()
    a.flags, a.guarded, a.pick = [], not a.offline and not a.own, OWN if a.own else {"model": a.model, "url": None, "key_env": None, "effort": a.effort}
    a.model, a.effort = a.pick["model"], a.pick["effort"]
    a.bin, a.old, a.full = os.path.abspath(a.bin), a.old and os.path.abspath(a.old), a.full and os.path.abspath(a.full)
    if a.offline:
        return offline(a)
    rows = [json.loads(x) for x in RESULTS.read_text().splitlines()] if RESULTS.exists() else []
    if a.report:
        return report([r for r in rows if not a.round or r["round"] == a.round])
    assert a.round and a.harness, "--round and --harness named (guard.py ends the runs of a command line that has it)"
    a.keys = {OWN["key_env"]: json.loads((Path.home() / ".config/tazuna/keys.json").read_text())[OWN["key_env"]]} if a.own else run.bench_login()
    if a.guarded and run.guard_state() != "go":
        sys.exit("the usage guard is not running or says stop: start `python3 bench/guard.py &` first (bench/README.md)")
    had = {(r["model"], r["case"], r["arm"], r["rep"]) for r in rows if r["round"] == a.round and not r.get("error")}
    arms = [x for x in a.arms.split(",") if {"before": a.old, "full": a.full}.get(x, True)]
    jobs = [(c, arms[(i + rep) % len(arms)], rep) for rep in range(a.runs) for c in a.cases.split(",") for i in range(len(arms))]
    jobs = [j for j in jobs if (a.model, *j) not in had and (j[1] != "words" or "words" in CASES[j[0]])]
    print(f"{len(jobs)} runs of {a.model} at {a.effort}", flush=True)
    with concurrent.futures.ThreadPoolExecutor(a.workers) as ex, open(RESULTS, "a") as f:
        for r in concurrent.futures.as_completed([ex.submit(one, a, *j) for j in jobs]):
            if (r := r.result()) is None:
                continue
            with lock:
                f.write(json.dumps(r).replace(str(Path.home()), "~").replace(re.sub(r"[^A-Za-z0-9]", "-", str(Path.home())), "-home") + "\n"); f.flush()
            print(f"{r['case']:<9} {r['arm']:<7} {r['rep']} {'ERROR ' + r['error'] if r.get('error') else 'right' if r['ok'] else 'WRONG'} {'' if r['arm_ok'] else 'ARM NOT AS PLANNED '}{r['secs']} s ${r['cost']} turns {r['turns']} earlier {r['earlier_calls']} {r['tools']} meter {r['meter'] or ''}", flush=True)
    print("done; meter", meter, f"own loop ${spent[0]:.4f}", "STOPPED" if stop.is_set() else "")


if __name__ == "__main__":
    main()
