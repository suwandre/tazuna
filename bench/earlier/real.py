#!/usr/bin/env python3
"""bench/earlier on real conversations: your own tazuna recordings instead of the synthetic session.

Real conversations hold whatever you worked on, so nothing of them goes into the repo: the conversations picked, the
questions, the summaries and the results live in a folder of their own (--dir, default ~/bench-homes/earlier-real).

  real.py pick REC [REC...]     the run log's rows for these recordings (file names in ~/.local/share/tazuna/sessions)
                                and the repo's commit when each ended: DIR/convs.json
  real.py dump                  what each arm sends for each, through the real headless path to a stand-in claude, and
                                the earlier tool's index: DIR/sent-CONV-ARM.txt, DIR/index-CONV.txt (to write questions)
  real.py show CONV N [N...]     message N in full, as the earlier tool gives it
  real.py run [run.py's flags]  DIR/cases.json's questions, each arm, results to DIR/results.jsonl
  real.py report

cases.json: {"CASE": {"conv": "CONV", "prompt": "...", "must": ["regex", ...], "in_summary": true|false}}. A case whose
fact is not in the summary (in_summary false) passed with the summary alone is a leak, as in run.py.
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
sys.path[:0] = [str(HERE), str(HERE.parent)]
import recordings  # noqa: E402
import run  # noqa: E402

DATA = Path.home() / ".local/share/tazuna"
ARMS = {"summary": "off", "with": "1", "pointer": "pointer"}


def conv_id(rec):
    return Path(rec).stem.rsplit("-", 1)[-1]


def pick(a):
    """The run-log rows of each recording, and the repo's commit at its last row."""
    want = {Path(r).name for r in a.recs}
    rows = {}
    for line in (DATA / "runs.jsonl").read_text(errors="replace").splitlines():
        try:
            r = json.loads(line)
        except ValueError:
            continue
        rec = (r.get("meta") or {}).get("recording")
        if rec and Path(rec).name in want:
            rows.setdefault(Path(rec).name, []).append(r)
    convs = {}
    for name in sorted(want):
        rs = rows.get(name)
        if not rs:
            sys.exit(f"no run-log row for {name}")
        cwd = rs[0]["meta"]["cwd"]
        end = max(r.get("ts", 0) for r in rs)
        commit = subprocess.run(["git", "-C", cwd, "rev-list", "-1", "--all", f"--before=@{end}"], capture_output=True, text=True).stdout.strip()
        convs[conv_id(name)] = {"recording": str(DATA / "sessions" / name), "rows": rs, "cwd": cwd, "commit": commit,
                                "ids": sorted({r["meta"].get("session_id") for r in rs} - {None})}
        print(f"{conv_id(name)}: {len(rs)} run-log rows, {len(convs[conv_id(name)]['ids'])} session ids, repo at {commit[:10]}")
    a.dir.mkdir(parents=True, exist_ok=True)
    (a.dir / "convs.json").write_text(json.dumps(convs, indent=1))


def prepare(work, conv, claude_home=None):
    """A run's folder: the repo as it was when the conversation ended, and a HOME whose tazuna knows only it."""
    repo, home = work / "repo", work / "home"
    subprocess.run(["git", "clone", "-q", "--shared", "--no-checkout", conv["cwd"], str(repo)], check=True)
    subprocess.run(["git", "-C", str(repo), "checkout", "-q", conv["commit"]], check=True)
    # the repo as it was then: no branch, tag or remote ref to a later commit (`git log --all` would find what came after)
    refs = subprocess.run(["git", "-C", str(repo), "for-each-ref", "--format=%(refname)"], capture_output=True, text=True).stdout.split()
    for ref in refs:
        subprocess.run(["git", "-C", str(repo), "update-ref", "-d", ref], check=True)
    data = home / ".local/share/tazuna"
    (data / "sessions").mkdir(parents=True)
    rec = data / "sessions" / Path(conv["recording"]).name
    with recordings.read(conv["recording"]) as packed, rec.open("wb") as plain:
        shutil.copyfileobj(packed, plain)
    rows = []
    for r in conv["rows"]:
        r = json.loads(json.dumps(r))
        r["meta"].update(cwd=str(repo), recording=str(rec))
        rows.append(json.dumps(r) + "\n")
    (data / "runs.jsonl").write_text("".join(rows))
    if claude_home and (Path(claude_home) / ".claude.json").exists():
        shutil.copy(Path(claude_home) / ".claude.json", home / ".claude.json")
    return repo


def follow_up(home, conv):
    rows = [json.loads(l) for l in (home / ".local/share/tazuna/runs.jsonl").read_text().splitlines() if l.strip()]
    rows = [r for r in rows if r.get("meta", {}).get("session_id") not in conv["ids"]]
    return rows, [r["meta"]["recording"] for r in rows if r.get("meta", {}).get("recording")]


def dump(a):
    convs = json.loads((a.dir / "convs.json").read_text())
    fake = Path(tempfile.mkdtemp(prefix="earlier-fake-"))
    shutil.copy(HERE / "fake-claude", fake / "claude")
    os.chmod(fake / "claude", 0o755)
    for cid, conv in convs.items():
        for arm in ("summary", "pointer"):
            work = Path(tempfile.mkdtemp(prefix=f"earlier-real-{arm}-"))
            try:
                repo = prepare(work, conv)
                (work / "prompt.md").write_text("go on\n")
                out = work / "fake"
                out.mkdir()
                cmd = [a.bin, "--run", str(work / "prompt.md"), "--model", "claude-opus-5-5", "--effort", "medium", "--no-verify",
                       "--earlier", conv["ids"][0]]
                env = {**run.env_for(work / "home", arm, {"EARLIER_FAKE_DIR": str(out)}), "PATH": f"{fake}:{os.environ['PATH']}", "PWD": str(repo)}
                p = subprocess.run(cmd, cwd=repo, env=env, capture_output=True, text=True, timeout=300)
                try:
                    content = json.loads((out / "sent.json").read_text())
                except OSError:
                    print(f"{cid} {arm}: nothing sent ({p.stderr.strip()[-300:]})")
                    continue
                text = content if isinstance(content, str) else "\n".join(b.get("text", "") for b in content if isinstance(b, dict))
                (a.dir / f"sent-{cid}-{arm}.txt").write_text(text)
                print(f"{cid} {arm}: {len(text):,} chars")
                if arm == "pointer":
                    _, texts = run.mcp_call(a, work / "home", repo, {"LEAN_EARLIER": conv["ids"][0]}, [{}])
                    (a.dir / f"index-{cid}.txt").write_text(texts[0])
            finally:
                shutil.rmtree(work, ignore_errors=True)


def show(a):
    """Message N of CONV in full, as the earlier tool gives it (real.py show CONV N)."""
    conv = json.loads((a.dir / "convs.json").read_text())[a.recs[0]]
    work = Path(tempfile.mkdtemp(prefix="earlier-real-show-"))
    try:
        repo = prepare(work, conv)
        _, texts = run.mcp_call(a, work / "home", repo, {"LEAN_EARLIER": conv["ids"][0]}, [{"message": int(n)} for n in a.recs[1:]])
        print("\n\n".join(texts))
    finally:
        shutil.rmtree(work, ignore_errors=True)


def run_one(a, convs, cases, case, arm, rep):
    c = cases[case]
    conv = convs[c["conv"]]
    work = Path(a.root) / a.round / f"{case}-{arm}-{rep}"
    work.mkdir(parents=True)
    repo = prepare(work, conv, a.claude_home)
    if a.signin == "devin":
        run.devin_login(work / "home", a.model)
    prompt = work / "prompt.md"
    prompt.write_text(c["prompt"] + "\n")
    cmd = [a.bin, "--run", str(prompt), "--model", a.model, "--effort", a.effort, *a.extra.split(), "--earlier", conv["ids"][0]]
    row = {"round": a.round, "case": case, "conv": c["conv"], "arm": arm, "rep": rep, "model": a.model, "effort": a.effort, "extra": a.extra}
    t0 = time.time()
    r = {}
    try:
        p = subprocess.run(cmd, cwd=repo, env={**run.env_for(work / "home", arm, a.login), "PWD": str(repo)}, capture_output=True,
                           text=True, timeout=a.timeout, start_new_session=True)
        r = json.loads(p.stdout.strip().splitlines()[-1]) if p.stdout.strip() else {}
        if not r:
            row["error"] = (p.stderr or "no output")[-600:]
        elif r.get("is_error") or not r.get("num_turns"):
            row["error"] = f"no model turn: {(r.get('result') or '')[:300]}"
    except subprocess.TimeoutExpired:
        row["error"] = "timeout"
    except ValueError as e:
        row["error"] = f"unreadable result: {e}"
    row["secs"] = round(time.time() - t0, 1)
    answer = r.get("result") or ""
    u = r.get("usage") or {}
    row.update(answer=answer, inp=u.get("input_tokens"), cache_w=u.get("cache_creation_input_tokens"), cache_r=u.get("cache_read_input_tokens"),
               out=u.get("output_tokens"), turns=r.get("num_turns"), cost=r.get("total_cost_usd"))
    rows, recs = follow_up(work / "home", conv)
    card, calls, failed, leak = run.trace(rows, recs)
    row.update(sent_chars=len(card["text"]) if card else 0, tool_offered=bool(card and card.get("tool")), earlier_calls=calls.get("earlier", 0),
               tool_calls=sum(calls.values()), tools=calls)
    row["arm_ok"] = card is not None and row["tool_offered"] == (arm in ("with", "pointer"))
    hits = [bool(re.search(m, answer, re.I)) for m in c["must"]]
    row["ok"], row["must"] = all(hits), hits
    if leak:
        row["leak"] = leak
    elif row["ok"] and arm == "summary" and c.get("in_summary") is False:
        row["leak"] = "passed with no way to the fact: the recording read by a way the trace does not see"
    if not a.keep:
        shutil.rmtree(work, ignore_errors=True)
    return row


def go(a):
    convs = json.loads((a.dir / "convs.json").read_text())
    cases = json.loads((a.dir / "cases.json").read_text())
    results = a.dir / "results.jsonl"
    a.round = a.round or time.strftime("r%m%d-%H%M")
    arms = a.arms.split(",")
    done = set()
    if results.exists():
        done = {(r["round"], r["case"], r["arm"], r["rep"]) for r in map(json.loads, results.read_text().splitlines()) if not r.get("error")}
    jobs = [(c, arms[(i + rep) % len(arms)], rep) for rep in range(a.runs) for c in cases for i in range(len(arms))]
    jobs = [j for j in jobs if (a.round, *j) not in done]
    own_loop = "--provider" in a.extra
    a.login = {} if own_loop else run.bench_login()
    print(f"round {a.round}: {len(jobs)} runs, {a.model}{' ' + a.extra if a.extra else ''}")
    if own_loop and a.cap_usd is None:
        sys.exit("an own-loop provider has no plan meter here: give --cap-usd")
    if not own_loop and run.guard_state() != "go":
        sys.exit("the usage guard is not running or says stop")
    spent = 0.0
    with concurrent.futures.ThreadPoolExecutor(a.workers) as pool, results.open("a") as f:
        futs = []
        for job in jobs:
            while not own_loop and run.guard_state() != "go":
                time.sleep(30)
            if a.cap_usd is not None and spent >= a.cap_usd:
                break
            futs.append(pool.submit(run_one, a, convs, cases, *job))
            while sum(not x.done() for x in futs) >= a.workers:
                time.sleep(1)
            for x in [x for x in futs if x.done()]:
                futs.remove(x)
                row = x.result()
                spent += row.get("cost") or 0
                f.write(json.dumps(row) + "\n")
                f.flush()
                print(f"{row['case']:18} {row['arm']:8} {row['rep']} ok={row['ok']} earlier={row['earlier_calls']} {row.get('error', '')[:60]}{' LEAK' if row.get('leak') else ''}")
        for x in concurrent.futures.as_completed(futs):
            row = x.result()
            f.write(json.dumps(row) + "\n")
            print(f"{row['case']:18} {row['arm']:8} {row['rep']} ok={row['ok']} earlier={row['earlier_calls']} {row.get('error', '')[:60]}{' LEAK' if row.get('leak') else ''}")


def report(a):
    from statistics import mean
    rows = [json.loads(l) for l in (a.dir / "results.jsonl").read_text().splitlines()]
    if a.round:
        rows = [r for r in rows if r["round"] == a.round]
    bad = [r for r in rows if r.get("error") or r.get("leak") or not r.get("arm_ok")]
    rows = [r for r in rows if r not in bad]
    print(f"{len(rows) + len(bad)} runs ({len(bad)} left out: {sum(bool(r.get('leak')) for r in bad)} leaks)\n")
    w = lambda r: ((r["inp"] or 0) + 1.25 * (r["cache_w"] or 0) + 0.1 * (r["cache_r"] or 0) + 5 * (r["out"] or 0)) / 1000
    cases = list(dict.fromkeys(r["case"] for r in rows))
    print(f"{'case':20}" + "".join(f"{x:>26}" for x in ARMS))
    for c in cases:
        line = f"{c:20}"
        for arm in ARMS:
            x = [r for r in rows if r["case"] == c and r["arm"] == arm]
            line += f"{sum(r['ok'] for r in x)}/{len(x)} {mean(map(w, x)):6.1f}k e{mean(r['earlier_calls'] for r in x):.1f} {mean(r['secs'] for r in x):3.0f}s".rjust(26) if x else f"{'-':>26}"
        print(line)
    print("\n(per cell: passed/runs, price-weighted k input-token equivalents, `earlier` calls, seconds)\n")
    for arm in ARMS:
        x = [r for r in rows if r["arm"] == arm]
        if x:
            print(f"{arm:8} {sum(r['ok'] for r in x)}/{len(x)}  {mean(map(w, x)):6.1f}k  {mean(r['secs'] for r in x):4.0f}s")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("what", choices=["pick", "dump", "show", "run", "report"])
    ap.add_argument("recs", nargs="*")
    ap.add_argument("--dir", type=Path, default=Path.home() / "bench-homes/earlier-real")
    ap.add_argument("--bin", default=str(HERE.parent.parent / "target/release/tazuna"))
    ap.add_argument("--model", default="claude-opus-5-5")
    ap.add_argument("--effort", default="medium")
    ap.add_argument("--extra", default="")
    ap.add_argument("--arms", default=",".join(ARMS))
    ap.add_argument("--runs", type=int, default=2)
    ap.add_argument("--workers", type=int, default=3)
    ap.add_argument("--timeout", type=int, default=900)
    ap.add_argument("--round", default="")
    ap.add_argument("--root", default=str(Path.home() / "bench-homes/earlier-real/runs"))
    ap.add_argument("--claude-home", default=str(Path.home() / "bench-homes/cc"))
    ap.add_argument("--cap-usd", type=float, default=None)
    ap.add_argument("--keep", action="store_true")
    ap.add_argument("--signin", choices=["devin"])
    a = ap.parse_args()
    a.bin = os.path.abspath(a.bin)
    return {"pick": pick, "dump": dump, "show": show, "run": go, "report": report}[a.what](a)


if __name__ == "__main__":
    sys.exit(main())
