"""tazuna 0.4.24 against Claude Code, same Claude model and effort: cost, input and judge gaps with their 95% intervals, from the rows beside this file.
python3 -I ranges.py
Intervals resample the tasks, as round-0150/table.py does; with five to eight tasks they are rough. "No worse" needs the whole interval above -0.75, the
bench's noise threshold; "level" needs it inside -0.75 to +0.75.
The Go tasks are split by whether the repository has a CLAUDE.md or AGENTS.md at the task's base commit: tazuna then runs with Claude Code's own tools and
prompt (src/route.rs, `profile_for`), and lean otherwise. Terraform has neither, nor has any of the eight build and analysis tasks.
Opus high on Go is left out: two runs a side."""
import collections, json, random
from pathlib import Path
HERE = Path(__file__).resolve().parent
NONE = {"terraform-import-foreach"}
SETUPS = [("opus", "high"), ("opus", "medium"), ("opus", "low"), ("sonnet", "high")]
JUDGES = {"Astra": ".astra", "Sol": ".sol", "Fable": ""}
lines = lambda f: [json.loads(l) for l in open(HERE / f) if l.startswith("{")]
mean = lambda v: sum(v) / len(v)
def interval(n, stat, rounds=20000):
    rng = random.Random(1); s = sorted(stat([rng.randrange(n) for _ in range(n)]) for _ in range(rounds)); return s[int(rounds * .025)], s[int(rounds * .975)]
def by_task(rows, arms, keep, value):
    cells = collections.defaultdict(lambda: ([], []))
    for r in rows:
        if r["harness"] in arms and keep(r["task"]) and value(r) is not None: cells[r["task"]][arms.index(r["harness"])].append(value(r))
    return [c for c in cells.values() if c[0] and c[1]]
def ratio(cells):
    a, b = [sum(c[0]) for c in cells], [sum(c[1]) for c in cells]; f = lambda ix: sum(a[i] for i in ix) / sum(b[i] for i in ix) - 1
    return f(range(len(cells))), interval(len(cells), f) if len(cells) > 1 else None
for title, kind, keep in (("Eight build and analysis tasks, no CLAUDE.md or AGENTS.md", "shapes", lambda t: True),
                          ("Go pull requests, repositories with a CLAUDE.md or AGENTS.md", "go", lambda t: t not in NONE), ("Go pull request, repository without (Terraform)", "go", lambda t: t in NONE)):
    print(f"\n{title}"); rows = lines(f"results-{kind}.jsonl")
    for model, effort in SETUPS:
        if kind == "go" and (model, effort) == ("opus", "high"): continue
        arms = [f"{h}@claude-{model}-5-5:{effort}" for h in ("tazuna-noboss-v0424", "cc-v0424")]
        cells = by_task(rows, arms, keep, lambda r: r["cost"])
        if not cells: continue
        gap, ci = ratio(cells); sent, _ = ratio(by_task(rows, arms, keep, lambda r: r["inp"] + r["cache_w"] + r["cache_r"]))
        print(f"  {model} {effort:6} {len(cells)} tasks, {sum(len(c[0]) for c in cells)} and {sum(len(c[1]) for c in cells)} runs: cost {gap:+.1%}" + (f" [{ci[0]:+.0%}, {ci[1]:+.0%}]" if ci else "") + f", input {sent:+.0%}")
        for judge, end in JUDGES.items():
            f = f"judge.grid0424-{kind}-{model}-{effort}{end}.jsonl"
            if not (HERE / f).exists(): continue
            gaps = [mean(c[0]) - mean(c[1]) for c in by_task(lines(f), arms, keep, lambda r: r.get("overall"))]
            if len(gaps) < 2: continue
            lo, hi = interval(len(gaps), lambda ix: mean([gaps[i] for i in ix]))
            print(f"    {judge:5} {mean(gaps):+.2f} [{lo:+.2f}, {hi:+.2f}] over {len(gaps)} tasks: " + ("level" if lo > -.75 and hi < .75 else "no worse" if lo > -.75 else "open"))
