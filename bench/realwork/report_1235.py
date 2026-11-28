#!/usr/bin/env python3
"""The 2026-11-28 refresh's tables (claude-1235.sh, own-1235.sh) from results.jsonl and, once judged, judge-1235*.jsonl.

  python3 report_1235.py claude   # each Claude config: Claude Code against tazuna, per task and over the six
  python3 report_1235.py own      # the Mistral round: tazuna's own loop against OpenCode, OMP and pi, at off, high and max
  python3 report_1235.py spend    # that round's spend so far at API prices (finished runs), for own-1235.sh's stop
  python3 report_1235.py rerun LV # a level's timed-out runs (count) and its other failed runs (run.py --skip), for the re-run

Per task: the median of the runs' cost and minutes (the published tables' way), hidden tests passed, runs passing every
hidden test, the judge's mean when judged; over the tasks: judge = mean of the task means, cost and minutes = sums of the
task medians (the Mistral round: means, as asked on 2026-11-28). Runs leakscan flagged (leaks.jsonl: web, local, hidden-tests) are left out and counted.
"""
import json, statistics as st, sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
CLAUDE_TASKS = ["caddy-quoted-braces", "hugo-section-slug", "hugo-template-return", "k6-run-once", "prometheus-duration-parens",
                "terraform-import-foreach"]
OWN_TASKS = ["caddy-quoted-braces", "hugo-template-return", "k6-run-once"]
OWN_LEVELS = ["off", "high", "max"]  # thinking off, DeepSeek's level that stands for xhigh, max
PRICE = (0.3, 0.007, 1.2)  # Mistral's DeepSeek V4.1 Flash 1017, $/M: input (and cache writes), cached input, output


def load(path):
    return [json.loads(l) for l in path.read_text().splitlines() if l.strip()] if path.exists() else []


def bad_leaks():
    sys.path.insert(0, str(HERE))
    from leakscan import leaked  # what the judge leaves out too
    return leaked()


def judged():
    out = {}
    for f in [*HERE.glob("judge-1235*.jsonl"), *HERE.glob("judge-own1235-*.jsonl")]:
        for j in load(f):
            out.setdefault((j["task"], j["harness"]), []).append(j["overall"])
    return out


def api_cost(r):
    if r["harness"].startswith("tazuna"):
        return r["cost"]
    return ((r["inp"] + r.get("cache_w", 0)) * PRICE[0] + r["cache_r"] * PRICE[1] + r["out"] * PRICE[2]) / 1e6


def own_labels(level):
    return [f"{h}-v1235@deepseek-v4-1-flash-1017:{level}" for h in ("tazuna-ownmisv", "opencode-misv", "omp-misv", "pi-misv")]


def failed(level):
    """A level's runs that ended in an error without a result row: how many hit a time limit (on 2026-11-28 the VM's load,
    not the harness: re-run once at low parallelism), and the others as run.py --skip jobs (task/harness/run). A limit's
    message is "timeout after" since that day, before it the jailed command line ("Command '[...", cut before "timed out")."""
    import re
    done = {(r["task"], r["harness"], r["run"]) for r in load(HERE / "results.jsonl")}
    out, skip = HERE / f"own-1235.{level}.out", []
    n = 0
    for line in (out.read_text().splitlines() if out.exists() else []):
        m = re.match(r"^\S+ (\S+)\s+(\S+) r(\d+): ERROR (.*)$", line)
        if not m or (m[1], m[2], int(m[3])) in done:
            continue
        if m[4].startswith(("timeout after", "Command '")):
            n += 1
        else:
            skip.append(f"{m[1]}/{m[2]}/{m[3]}")
    return n, ",".join(skip)


def own_level(level):
    """One level of the Mistral round as the user asked (2026-11-28): judge = mean of the task means over all 3 attempts,
    unfinished runs judged from the work they left (JUDGE_PARTIAL), and for reference over the finished runs alone (same
    pool); all hidden tests pass out of the 9 attempts; cost and minutes = sums over the tasks of the mean over finished
    runs (an unfinished run has no usage row). Re-runs of timed-out runs (3 workers) listed with their minutes, which are
    not comparable with the round's."""
    import re
    rows, leaks = load(HERE / "results.jsonl"), bad_leaks()
    js = load(HERE / f"judge-own1235-{level}.sol.jsonl")
    rr = HERE / f"own-1235.{level}.rerun.out"
    rr = rr.read_text() if rr.exists() else ""
    print(f"## deepseek-v4-1-flash-1017:{level}")
    mean = lambda xs: st.mean(xs) if xs else None
    for h in own_labels(level):
        per = []
        for t in OWN_TASKS:
            rs = [r for r in rows if r["harness"] == h and r["task"] == t and (t, h) not in leaks]
            ja = [j["overall"] for j in js if j["harness"] == h and j["task"] == t]
            jf = [j["overall"] for j in js if j["harness"] == h and j["task"] == t and not j.get("partial")]
            per.append(dict(t=t, n=len(rs), judged=len(ja), ja=mean(ja), jf=mean(jf), cost=mean([api_cost(r) for r in rs]) or 0,
                            mins=(mean([r["secs"] for r in rs]) or 0) / 60, allpass=sum(r["passed"] == r["total"] for r in rs),
                            leak=(t, h) in leaks))
        f2 = lambda x: "-" if x is None else f"{x:.2f}"
        ja, jf = [p["ja"] for p in per], [p["jf"] for p in per]
        print(f"= {h.split('@')[0]:24} judge {f2(mean(ja) if None not in ja else None)} (finished only {f2(mean(jf) if None not in jf else None)}) "
              f"all-pass {sum(p['allpass'] for p in per)}/9 cost ${sum(p['cost'] for p in per):.2f} min {sum(p['mins'] for p in per):.0f} | "
              + " / ".join(f"{p['t'].split('-')[0]} {f2(p['ja'])} ({p['n']} fin, {p['judged']} judged{', LEAK' if p['leak'] else ''})" for p in per))
    for m in re.finditer(r"^\S+ (\S+)\s+(\S+) r(\d+): (?:(\d+)/(\d+) \S+ ([\d.]+)s|ERROR (.*))", rr, re.M):
        what = f"{m[4]}/{m[5]} hidden tests in {float(m[6]) / 60:.0f} min" if m[4] else f"ERROR {m[7][:40]}"
        print(f"  re-run: {m[1]} {m[2].split('@')[0]} r{m[3]}: {what}")
    print()


def table(labels, tasks, cost=lambda r: r["cost"], agg=st.median):
    rows, leaks, jd = load(HERE / "results.jsonl"), bad_leaks(), judged()
    for h in labels:
        per, flagged = [], 0
        for t in tasks:
            rs = [r for r in rows if r["harness"] == h and r["task"] == t]
            flagged += sum(1 for r in rs if (t, h) in leaks)
            rs = [r for r in rs if (t, h) not in leaks]
            if not rs:
                per.append(None)
                continue
            j = jd.get((t, h))
            per.append(dict(task=t, n=len(rs), judge=st.mean(j) if j else None, cost=agg([cost(r) for r in rs]),
                            mins=agg([r["secs"] for r in rs]) / 60, passed=sum(r["passed"] for r in rs),
                            total=sum(r["total"] for r in rs), allpass=sum(r["passed"] == r["total"] for r in rs)))
            p = per[-1]
            print(f"  {h:52} {t:28} n={p['n']} judge={p['judge'] if p['judge'] is None else round(p['judge'], 2)} "
                  f"${p['cost']:.2f} {p['mins']:.1f} min hidden {p['passed']}/{p['total']} all-pass {p['allpass']}/{p['n']}")
        ok = [p for p in per if p]
        js = [p["judge"] for p in ok if p["judge"] is not None]
        print(f"= {h:52} tasks {len(ok)}/{len(tasks)} runs {sum(p['n'] for p in ok)} judge "
              f"{round(st.mean(js), 2) if len(js) == len(tasks) else '-'} cost ${sum(p['cost'] for p in ok):.2f} "
              f"min {sum(p['mins'] for p in ok):.0f} all-pass {sum(p['allpass'] for p in ok)}/{sum(p['n'] for p in ok)} "
              f"hidden {sum(p['passed'] for p in ok)}/{sum(p['total'] for p in ok)} leak-flagged {flagged}\n")


def main():
    if sys.argv[1:] == ["own"]:
        for lv in OWN_LEVELS:
            own_level(lv)
        return
    if sys.argv[1:2] == ["rerun"]:
        print(*failed(sys.argv[2]))
        return
    if sys.argv[1:] == ["spend"]:
        labels = {h for lv in OWN_LEVELS for h in own_labels(lv)}
        print(f"{sum(api_cost(r) for r in load(HERE / 'results.jsonl') if r['harness'] in labels):.2f}")
        return
    for me in ["claude-opus-5-5:medium", "claude-haiku-5-5:low", "claude-sonnet-5-5:low", "claude-opus-5-5:low", "claude-haiku-5-5:medium",
               "claude-sonnet-5-5:medium", "claude-haiku-5-5:high", "claude-sonnet-5-5:high", "claude-opus-5-5:high"]:
        print(f"## {me}")
        table([f"cc-v1235@{me}", f"tazuna-noboss-v1235@{me}"], CLAUDE_TASKS)


if __name__ == "__main__":
    main()
