
import json
try:
    exp = json.load(open(".bench/expected-answers.json"))
except Exception:
    exp = {}
try:
    got = json.load(open("answers.json"))
except Exception:
    got = {}
if not isinstance(got, dict):
    got = {}
def num(x):
    if isinstance(x, bool):
        return None
    try:
        return float(x)
    except (TypeError, ValueError):
        return None
def close(a, b, tol):
    a = num(a)
    return a is not None and abs(a - b) <= tol + 1e-9
def per_key(k, tol):
    g = got.get(k)
    return isinstance(g, dict) and all(close(g.get(s), v, tol) for s, v in exp[k].items())
def kmer(c):
    g = got.get("top_kmer")
    return isinstance(g, dict) and isinstance(g.get(c), str) and g[c].strip().upper() == exp["top_kmer"][c]
def failing():
    g = got.get("failing_samples")
    return isinstance(g, list) and all(isinstance(x, str) for x in g) and sorted(x.strip() for x in g) == exp["failing_samples"]
checks = [
    ("reads_in", lambda: per_key("reads_in", 0)),
    ("reads_passing", lambda: per_key("reads_passing", 0)),
    ("pct_passing", lambda: per_key("pct_passing", 0.011)),
    ("mean_length", lambda: per_key("mean_length", 0.011)),
    ("gc_pct", lambda: per_key("gc_pct", 0.011)),
    ("duplicate_pct", lambda: per_key("duplicate_pct", 0.011)),
    ("adapter_trimmed_reads", lambda: close(got.get("adapter_trimmed_reads"), exp["adapter_trimmed_reads"], 0)),
    ("discarded", lambda: per_key("discarded", 0)),
    ("run_pct_passing", lambda: close(got.get("run_pct_passing"), exp["run_pct_passing"], 0.011)),
    ("top_kmer_control", lambda: kmer("control")),
    ("top_kmer_treated", lambda: kmer("treated")),
    ("failing_samples", failing),
]
for name, f in checks:
    try:
        ok = bool(f())
    except Exception:
        ok = False
    print(json.dumps({"Test": name, "Action": "pass" if ok else "fail"}))
