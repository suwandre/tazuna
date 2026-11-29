#!/usr/bin/env python3
"""The held-out round (ho.sh, 2026-11-29): tazuna 0.1.236 and 0.1.235 against pi, OMP and OpenCode on three tasks the
0.1.236 study never looked at, DeepSeek V4.1 Flash 1017 on Mistral (Vibe plan) at high, same day, interleaved.
  python3 ho_report.py spend   # finished runs at API prices plus $0.30 per failed run, for ho.sh's stop
  python3 ho_report.py         # per harness: judge (mean of task means over all attempts; finished only), all hidden
                               # tests pass, cost and minutes (sums over tasks of the mean per finished run), output per
                               # call, calls per run, cached input
"""
import json, re, statistics as st, sys
from pathlib import Path
HERE = Path(__file__).resolve().parent
M = "deepseek-v4-1-flash-1017:high"
TASKS = ["hugo-section-slug", "prometheus-duration-parens", "terraform-import-foreach"]
H = {"tazuna 0.1.236": "tazuna-ownmisv-v1236ho", "tazuna 0.1.235": "tazuna-ownmisv-v1235ho", "pi 1.7.0": "pi-misv-v1236ho",
     "OMP 19.2.1": "omp-misv-v1236ho", "OpenCode 2.4.2": "opencode-misv-v1236ho"}
PRICE = (0.3, 0.007, 1.2)
load = lambda p: [json.loads(l) for l in Path(p).read_text().splitlines() if l.strip()] if Path(p).exists() else []
cost = lambda r: r["cost"] if r["harness"].startswith("tazuna") else ((r["inp"] + r.get("cache_w", 0)) * PRICE[0] + r["cache_r"] * PRICE[1] + r["out"] * PRICE[2]) / 1e6
labels = {f"{h}@{M}" for h in H.values()}
rows = [r for r in load(HERE / "results.jsonl") if r["harness"] in labels and r["task"] in TASKS]
if sys.argv[1:] == ["spend"]:
    out = HERE / "ho.out"
    err = len(re.findall(r" ERROR ", out.read_text())) if out.exists() else 0
    print(f"{sum(cost(r) for r in rows) + 0.30 * err:.2f}")
    sys.exit()
js = load(HERE / "judge-ho.sol.jsonl")
mean = lambda xs: st.mean(xs) if xs else None
f2 = lambda x: "-" if x is None else f"{x:.2f}"
for name, h in H.items():
    lab = f"{h}@{M}"
    R = [r for r in rows if r["harness"] == lab]
    ja = [mean([j["overall"] for j in js if j["harness"] == lab and j["task"] == t]) for t in TASKS]
    jf = [mean([j["overall"] for j in js if j["harness"] == lab and j["task"] == t and not j.get("partial")]) for t in TASKS]
    per = lambda f: sum(mean([f(r) for r in R if r["task"] == t]) or 0 for t in TASKS)
    turns, out = sum(r["turns"] for r in R), sum(r["out"] for r in R)
    allin = sum(r["inp"] + r["cache_r"] + r.get("cache_w", 0) for r in R)
    print(f"{name:15} judge {f2(mean(ja) if None not in ja else None)} (finished {f2(mean(jf) if None not in jf else None)}) "
          f"tasks {' / '.join(f2(x) for x in ja)} all-pass {sum(r['passed'] == r['total'] for r in R)}/{len(R)} "
          f"cost ${per(cost):.2f} min {per(lambda r: r['secs']) / 60:.0f} out/call {out / max(1, turns):.0f} "
          f"calls/run {turns / max(1, len(R)):.0f} cached {100 * sum(r['cache_r'] for r in R) / max(1, allin):.1f}%")
