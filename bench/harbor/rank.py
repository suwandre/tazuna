#!/usr/bin/env python3
"""Where our Harbor trials land among the Harness Leaderboard's, on the tasks we ran and only those.

    rank.py JOBS_DIR TRIALS.csv.gz [--model DeepSeek-V4.1-Flash] [--effort low] [--calls meter.jsonl] [--limits limits.json]

TRIALS is results/trials.csv.gz of the board's public bucket. Score as the board's: the mean of each benchmark's pass
rate. The board has three attempts a task, so its rows are steadier than ours. A trial that never reached the agent or the
grader is listed, not scored.

--limits (task: seconds, from the task.toml files) is for a run with lengthened time limits on a slow route (grid.py --longer): what
the route kept a trial waiting, over the 0.8 s a first token took on the board's providers, comes off its time, and a pass
that still took longer than the task's own limit counts as a fail."""
import argparse, collections, csv, datetime, gzip, json
from pathlib import Path

ap = argparse.ArgumentParser()
ap.add_argument("jobs"), ap.add_argument("trials")
ap.add_argument("--model", default="DeepSeek-V4.1-Flash"), ap.add_argument("--effort", default="low"), ap.add_argument("--calls"), ap.add_argument("--limits")
A = ap.parse_args()
LIMITS, waits = json.loads(Path(A.limits).read_text()) if A.limits else {}, collections.Counter()
for l in open(A.calls) if A.calls and A.limits else ():
    x = json.loads(l)
    waits[x["trial"]] += max(0, x.get("wait", 0) - 0.8)


def late(r):
    """What a pass took over its task's own limit, the route's waits taken off; 0 within it."""
    if not LIMITS:
        return 0
    a, b = (datetime.datetime.fromisoformat(r["agent_execution"][k].replace("Z", "+00:00")) for k in ("started_at", "finished_at"))
    return max(0, (b - a).total_seconds() - waits[r["trial_name"]] - LIMITS[r["task_name"].split("/")[-1]])


over = []
mean = lambda x: sum(x) / len(x)
ours, void = collections.defaultdict(lambda: collections.defaultdict(list)), []
for f in sorted(Path(A.jobs).glob("*/*__*/result.json")):
    r = json.loads(f.read_text())
    org, task = r["task_name"].split("/")
    reward = ((r.get("verifier_result") or {}).get("rewards") or {}).get("reward")
    error = (r.get("exception_info") or {}).get("exception_type")
    # out of time is the agent's own failure and was graded; any other error is looked at by hand before it counts
    if reward is None or error not in (None, "AgentTimeoutError"):
        void.append((r["agent_info"]["name"], f.parent.name, error))
        continue
    if reward == 1 and late(r):
        over.append((r["agent_info"]["name"], task, f"{late(r):.0f} s over"))
    ours[r["agent_info"]["name"]][("deep-swe" if org == "datacurve" else "terminal-bench-2.1", task)].append(reward == 1 and not late(r))
board = collections.defaultdict(lambda: collections.defaultdict(list))
for r in csv.DictReader(gzip.open(A.trials, "rt")):
    if r["model"].endswith("/" + A.model) and r["effort"] == A.effort and r["verdict"] in ("pass", "fail"):
        board[r["harness"]][(r["benchmark"], r["task"])].append(r["verdict"] == "pass")
# with a control beside tazuna (grid.py), the tasks both have a score on
tasks = [t for t in next(iter(ours.values()), {}) if all(t in o for o in ours.values()) and any(t in b for b in board.values())]
if not tasks:
    raise SystemExit(f"no scored trial of ours is on the board; not scored: {void}")


def score(of):
    rates = [mean([mean(of[t]) for t in tasks if t[0] == b and of.get(t)] or [0]) for b in sorted({t[0] for t in tasks})]
    return mean(rates) * 100, [round(x * 100, 1) for x in rates]


rows = sorted([(*score(o), f"{a} (ours)", len(tasks)) for a, o in ours.items()] + [(*score(b), h, sum(t in b for t in tasks)) for h, b in board.items()], reverse=True)
print(f"{len(tasks)} tasks, {dict(collections.Counter(t[0] for t in tasks))}, {A.model} {A.effort}; ours {', '.join(f'{a} {sum(len(o[t]) for t in tasks)}' for a, o in ours.items())} trials")
for i, (s, rates, h, n) in enumerate(rows, 1):
    print(f"{i:3} {s:5.1f}  {str(rates):16} {h}{'' if n == len(tasks) else f'  ({n} of {len(tasks)} tasks)'}{'   <--' if h.endswith('(ours)') else ''}")
if over:
    print("passed, but over the task's own time limit:", *over, sep="\n  ")
if void:
    print("not scored:", *void, sep="\n  ")
if A.calls:
    c = [json.loads(l) for l in open(A.calls)]
    ok = [x for x in c if x["status"] == 200]
    print(f"calls {len(ok)}, refused {len(c) - len(ok)}, ${sum(x.get('cost') or 0 for x in ok):.2f}, "
          f"cached {sum(x.get('cached') or 0 for x in ok) / max(1, sum(x.get('input') or 0 for x in ok)):.0%}, providers {dict(collections.Counter(x.get('provider') for x in ok))}")
