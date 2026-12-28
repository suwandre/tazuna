"""tazuna's own loop against OMP and pi on DeepSeek 1214, by the rules in README.md beside it: full passes, Astra, cost at
Mortera's list, minutes and replies per task (means of the runs), each gap with its 95% interval by resampling the tasks, Go and the rest alone too.
python3 -I table.py [DIR]   (DIR holds the rows and judge.own3-*.astra.jsonl; default: here)
A run that failed and has no row (LOST) counts among the runs, not among the full passes. "mins" leaves out runs that were going while the provider was slow
(SLOW, UTC, see README.md) and tasks where an arm has no other run; "allmins" keeps every run. A suite that crashed on the patch (regress: null) is a broken one.
"cost" prices every run at the normal listing, "normcost" takes only that listing's runs; "fastmins" are the runs on Fast."""
import collections, json, random, sys
from pathlib import Path
HERE = Path(sys.argv[1] if len(sys.argv) > 1 else __file__).resolve(); HERE = HERE if HERE.is_dir() else HERE.parent
GO = "caddy-quoted-braces hugo-section-slug hugo-template-return k6-run-once prometheus-duration-parens terraform-import-foreach caddy-retry-match-expr caddy-unix-socket-close prometheus-exemplar-compaction rclone-archive-symlinks telegraf-snmp-reconnect caddy-tls-automate-names".split()
REST = "change-just-3783 change-bat-4084 change-black-5793 change-networkx-9092 change-django-37372 change-trpc-8243 change-astro-18651 change-astro-18565".split()
D = "@deepseek-v4.1-flash:high"; FAST = "@deepseek-v4.1-flash-fast:high"; NAMES = ["tazuna", "omp", "pi"]
ARMS = {h + d: a for h, a in zip(("tazuna-ownmfr-v0150", "omp-mfr", "pi-mfr"), NAMES) for d in (D, FAST)}  # Fast: the runs the slow time left open
lines = lambda f: [json.loads(l) for l in open(f) if l.startswith("{")]
R, J = collections.defaultdict(dict), collections.defaultdict(dict)
for f in HERE.glob("results*.jsonl"):
    for r in lines(f):
        if r["harness"] in ARMS: R[r["task"], ARMS[r["harness"]]][r["run"]] = r
for f in HERE.glob("judge.own3-*.astra.jsonl"):
    for r in lines(f):
        if r["harness"] in ARMS and "overall" in r: J[r["task"], ARMS[r["harness"]]][r["run"]] = r["overall"]
LOST = {("hugo-template-return", "omp"): 1}  # 60 minutes, 13:33 to 14:33 UTC, before the slow time
SLOW = (1798126800, float("inf"))  # 2026-12-24 15:40 UTC until the provider was fast again
clean = lambda r: r["harness"].endswith(D) and (r["ts"] + r["secs"] < SLOW[0] or r["ts"] > SLOW[1])
def broke(r):
    if r["regress"] is not None: return bool(r["regress"])
    g = r.get("grade") or {}; return any(b["complete"] and not (p["complete"] and not p["failed"]) for b, p in zip(g.get("original") or [], g.get("patched") or []))
usd = lambda r: (r["inp"] * 500 + r["cache_r"] * 20 + r["out"] * 1000) / 1e6 / 16300
paid = lambda r: (r["inp"] * 890 + r["cache_r"] * 100 + r["out"] * 2250) / 1e6 / 16300 if r["harness"].endswith(FAST) else usd(r)
mean = lambda v: sum(v) / len(v) if v else float("nan")
ok = lambda x: x == x
def cell(t, a):
    rs = list(R[t, a].values())
    return dict(n=len(rs) + LOST.get((t, a), 0), full=sum(r["passed"] == r["total"] for r in rs), broke=sum(map(broke, rs)), astra=mean(list(J[t, a].values())), cost=mean([usd(r) for r in rs]), normcost=mean([usd(r) for r in rs if r["harness"].endswith(D)]), fastmins=mean([r["secs"] / 60 for r in rs if r["harness"].endswith(FAST)]), mins=mean([r["secs"] / 60 for r in rs if clean(r)]), allmins=mean([r["secs"] / 60 for r in rs]), replies=mean([r["turns"] for r in rs]))
def boot(v, n=20000):
    rng = random.Random(1); s = sorted(mean([rng.choice(v) for _ in v]) for _ in range(n)); return s[int(n * .025)], s[int(n * .975)]
C = {(t, a): cell(t, a) for t in GO + REST for a in NAMES}
print(f"{'':31}" + "".join(f"| {a:^39}" for a in NAMES)); print(f"{'':31}" + "| n full broke Astra   cost   min repl    " * 3)
for t in GO + REST:
    print(f"{t:31}" + "".join((lambda c: f"| {c['n']} {c['full']:4} {c['broke']:5} {c['astra']:5.2f} {c['cost']:6.4f} {c['mins']:5.1f} {c['replies']:4.0f}    ")(C[t, a]) for a in NAMES))
for name, ts in (("all twenty", GO + REST), ("Go (12)", GO), ("Rust, Python, TypeScript (8)", REST), ("without the two mixed tasks (18)", [t for t in GO + REST if t not in ("change-astro-18651", "change-bat-4084")])):
    print(f"\n{name}"); s = lambda k, a: sum(C[t, a][k] for t in ts); have = lambda k: [t for t in ts if all(ok(C[t, b][k]) for b in NAMES)]; m = lambda k, a: mean([C[t, a][k] for t in have(k)])
    for a in NAMES: print(f"  {a:7} full {s('full', a)} of {s('n', a)}, broke {s('broke', a)}, Astra {m('astra', a):.2f}, ${m('cost', a):.4f} and {m('mins', a):.1f} min a run ({len(have('mins'))} tasks; {m('allmins', a):.1f} with the slow time), {m('replies', a):.0f} replies")
    for a in NAMES[1:]:
        gap = [C[t, "tazuna"]["astra"] - C[t, a]["astra"] for t in ts]; lo, hi = boot(gap); g = mean(gap); more = s("full", "tazuna") - s("full", a)
        both = lambda k: (m(k, "tazuna") / m(k, a) - 1, mean([C[t, "tazuna"][k] / C[t, a][k] - 1 for t in have(k)]))
        print(f"  tazuna - {a}: Astra {g:+.2f} [{lo:+.2f}, {hi:+.2f}], full {more:+d}; " + ", ".join(f"{k} {x:+.0%} in total, {y:+.0%} each task the same" for k, (x, y) in ((k, both(k)) for k in ("cost", "normcost", "mins", "allmins", "fastmins"))))
        if len(ts) >= 18: print("    RULE:", "behind" if (g <= -.75 and hi < 0) or more <= -5 else "ahead" if (g >= .75 and lo > 0) or more >= 5 else "level" if abs(g) < .4 and abs(more) <= 3 else "no claim")
print("\nruns", sum(map(len, R.values())), "paid", round(sum(paid(r) for v in R.values() for r in v.values()), 3), "scores", sum(map(len, J.values())))
