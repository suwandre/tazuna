#!/usr/bin/env python3
"""Reasoning back on Mistral (ab-rb.sh, 2026-11-29): tazuna 0.1.235 (arm A) against 0.1.235 + DeepSeek's reasoning sent back as Mistral thinking blocks (arm B), effort high. Made from ab_offfix.py.

  python3 ab_offfix.py spend    # finished runs at API prices plus $0.30 per unfinished run, for the script's stop
  python3 ab_offfix.py report   # per arm and task: judge (with pi off from 2026-11-28 in the same pools), hidden tests,
                                # cost, minutes, turns after the first passing test run, test lines written, notes sent

Judge = mean over the three tasks of each task's mean over all attempts (unfinished runs judged from their partial diff);
cost and minutes = sums over the tasks of the mean over finished runs; all hidden tests pass = runs of all attempts.
"""
import glob, json, os, re, statistics as st, sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
M = "deepseek-v4-1-flash-1017:high"
ARMS = {"A 0.1.235": f"tazuna-ownmisv-v1235rb@{M}", "B reasoning back": f"tazuna-ownmisv-v1237rb@{M}"}
PI = f"pi-misv-v1235@{M}"
TASKS = {"caddy-quoted-braces": 3, "hugo-template-return": 3, "k6-run-once": 3}
SESSIONS = Path.home() / "bench-homes/cc/.local/share/tazuna/sessions"
GREEN, RERUN = "The tests pass and your change includes tests", "Nothing changed since the last passing run"


def load(p):
    return [json.loads(l) for l in Path(p).read_text().splitlines() if l.strip()] if Path(p).exists() else []


def passed(out):
    failed = any(not (m := re.search(r"(\d+)$", out[:x.start()])) or m[1].strip("0") for x in re.finditer(r" failed", out))
    return ("[exit " not in out and "[timed out" not in out and "FAIL" not in out and "panic:" not in out and not failed
            and any(p in out for p in ["ok ", "PASS", " passed", "test result: ok"]))


def session_stats(f):
    """Turns, turns after the first passing `go test`, pass/rerun notes, leftover notes, and whether the last test run
    before the end passed."""
    turns, first, notes, reruns, calls, results = 0, None, 0, 0, {}, {}
    for l in open(f):
        e = json.loads(l).get("e", {})
        if e.get("type") == "assistant":
            turns += 1
            for b in e["message"]["content"]:
                if b["type"] == "tool_use" and b["name"] == "bash" and "go test" in (b.get("input") or {}).get("command", ""):
                    calls[b["id"]] = turns
        elif e.get("type") == "user":
            for b in e["message"]["content"]:
                if b.get("type") == "tool_result" and b.get("tool_use_id") in calls and first is None and passed(str(b.get("content"))):
                    first = calls[b["tool_use_id"]]
                elif b.get("type") == "text":
                    notes += b["text"].startswith(GREEN)
                    reruns += b["text"].startswith(RERUN)
    return dict(turns=turns, after=None if first is None else turns - first, green=notes, rerun=reruns)


def test_lines(diff):
    n, test = 0, False
    for l in diff.splitlines():
        if l.startswith("+++ "):
            test = "_test.go" in l
        elif test and l.startswith("+") and not l.startswith("+++"):
            n += 1
    return n


def leftover_lines(diff):
    """Debugging leftovers left in the final diff (the fix's own patterns, Go only) and scratch test files."""
    out, f = 0, ""
    for l in diff.splitlines():
        if l.startswith("+++ "):
            f = l[6:]
            name = f.rsplit("/", 1)[-1].lower()
            out += f.endswith("_test.go") and (name.startswith(("zz_", "tmp_")) or any(s in name for s in ("dbg", "debug", "scratch")))
        elif l.startswith("+") and f.endswith(".go") and not f.endswith("_test.go"):
            out += "DBG" in l or ("fmt.Fprint" in l and "os.Stderr" in l) or bool(re.search(r"(?<![\w.])println\(", l))
    return out


def main():
    rows = [r for r in load(HERE / "results.jsonl") if r["harness"] in ARMS.values()]
    if sys.argv[1:] == ["spend"]:
        out = HERE / "ab-rb.out"
        err = len(re.findall(r" ERROR ", out.read_text())) if out.exists() else 0
        print(f"{sum(r['cost'] for r in rows) + 0.30 * err:.2f}")
        return
    js = load(HERE / "judge-ab-rb.sol.jsonl")
    mean = lambda xs: st.mean(xs) if xs else None
    f2 = lambda x: "-" if x is None else f"{x:.2f}"
    for name, h in [*ARMS.items(), ("pi 1.7.0 (2026-11-28)", PI)]:
        per = []
        for t, n in TASKS.items():
            rs = [r for r in rows if r["harness"] == h and r["task"] == t]
            ja = [j["overall"] for j in js if j["harness"] == h and j["task"] == t]
            jf = [j["overall"] for j in js if j["harness"] == h and j["task"] == t and not j.get("partial")]
            ss = [session_stats(f) for f in glob.glob(f"{SESSIONS}/*-rw-{t}-{h.replace(':', '~')}-*.jsonl")] if h != PI else []
            diffs = [Path(f).read_text() for f in glob.glob(str(HERE / "runs" / t / f"{h.replace(':', '~')}-r*.diff*"))]
            per.append(dict(t=t, att=n if h != PI else 3, fin=len(rs), ja=mean(ja), jf=mean(jf), judged=len(ja),
                            allpass=sum(r["passed"] == r["total"] for r in rs), cost=mean([r["cost"] for r in rs]) or 0,
                            mins=(mean([r["secs"] for r in rs]) or 0) / 60, turns=mean([r["turns"] for r in rs]),
                            after=mean([s["after"] for s in ss if s["after"] is not None]),
                            green=sum(s["green"] for s in ss), rerun=sum(s["rerun"] for s in ss),
                            tl=mean([test_lines(d) for d in diffs]), left=sum(leftover_lines(d) > 0 for d in diffs)))
        ja, jf = [p["ja"] for p in per], [p["jf"] for p in per]
        print(f"= {name:22} judge {f2(mean(ja) if None not in ja else None)} (finished {f2(mean(jf) if None not in jf else None)}) "
              f"all-pass {sum(p['allpass'] for p in per)}/{sum(p['att'] for p in per)} cost ${sum(p['cost'] for p in per):.2f} "
              f"min {sum(p['mins'] for p in per):.0f}")
        for p in per:
            print(f"    {p['t']:22} judge {f2(p['ja'])} ({p['judged']} judged, {p['fin']}/{p['att']} finished) all-pass {p['allpass']} "
                  f"${p['cost']:.3f} {p['mins']:.0f} min turns {f2(p['turns'])} after-first-pass {f2(p['after'])} "
                  f"test-lines {f2(p['tl'])} pass-notes {p['green']} rerun-notes {p['rerun']} diffs-with-leftovers {p['left']}")


if __name__ == "__main__":
    main()
