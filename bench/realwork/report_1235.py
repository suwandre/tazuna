#!/usr/bin/env python3
"""The 2026-11-28 refresh's tables (claude-1235.sh, own-1235.sh) from results.jsonl and, once judged, judge-1235*.jsonl.

  python3 report_1235.py claude   # each Claude config: Claude Code against tazuna, per task and over the six
  python3 report_1235.py own      # the Mistral round: tazuna's own loop against OpenCode, OMP and pi

Per task: the median of the runs' cost and minutes (the published tables' way), hidden tests passed, runs passing every
hidden test, the judge's mean when judged; over the tasks: judge = mean of the task means, cost and minutes = sums of the
task medians. Runs leakscan flagged (leaks.jsonl: web, local, hidden-tests) are left out and counted.
"""
import json, statistics as st, sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
CLAUDE_TASKS = ["caddy-quoted-braces", "hugo-section-slug", "hugo-template-return", "k6-run-once", "prometheus-duration-parens",
                "terraform-import-foreach"]
OWN_TASKS = ["caddy-quoted-braces", "hugo-template-return", "k6-run-once"]
PRICE = (0.3, 0.007, 1.2)  # Mistral's DeepSeek V4.1 Flash 1017, $/M: input (and cache writes), cached input, output


def load(path):
    return [json.loads(l) for l in path.read_text().splitlines() if l.strip()] if path.exists() else []


def bad_leaks():
    sys.path.insert(0, str(HERE))
    from leakscan import leaked  # what the judge leaves out too
    return leaked()


def judged():
    out = {}
    for f in HERE.glob("judge-1235*.jsonl"):
        for j in load(f):
            out.setdefault((j["task"], j["harness"]), []).append(j["overall"])
    return out


def api_cost(r):
    if r["harness"].startswith("tazuna"):
        return r["cost"]
    return ((r["inp"] + r.get("cache_w", 0)) * PRICE[0] + r["cache_r"] * PRICE[1] + r["out"] * PRICE[2]) / 1e6


def table(labels, tasks, cost=lambda r: r["cost"]):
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
            per.append(dict(task=t, n=len(rs), judge=st.mean(j) if j else None, cost=st.median(cost(r) for r in rs),
                            mins=st.median(r["secs"] for r in rs) / 60, passed=sum(r["passed"] for r in rs),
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
        M = "deepseek-v4-1-flash-1017:high"
        table([f"{h}-v1235@{M}" for h in ("tazuna-ownmisv", "opencode-misv", "omp-misv", "pi-misv")], OWN_TASKS, api_cost)
        return
    for me in ["claude-opus-5-5:medium", "claude-haiku-5-5:low", "claude-sonnet-5-5:low", "claude-opus-5-5:low", "claude-haiku-5-5:medium",
               "claude-sonnet-5-5:medium", "claude-haiku-5-5:high", "claude-sonnet-5-5:high", "claude-opus-5-5:high"]:
        print(f"## {me}")
        table([f"cc-v1235@{me}", f"tazuna-noboss-v1235@{me}"], CLAUDE_TASKS)


if __name__ == "__main__":
    main()
