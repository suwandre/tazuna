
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
def same(a, b):
    return isinstance(a, str) and a.strip() == b
def per_station(k, tol=None):
    g = got.get(k)
    if not isinstance(g, dict):
        return False
    return all(same(g.get(s), v) if tol is None else close(g.get(s), v, tol) for s, v in exp[k].items())
def record(k, tols):
    g = got.get(k)
    return isinstance(g, dict) and all(same(g.get(f), v) if tols.get(f) is None else close(g.get(f), v, tols[f])
                                       for f, v in exp[k].items())
checks = [
    ("complete_days", lambda: per_station("complete_days", 0)),
    ("annual_mean", lambda: per_station("annual_mean_c", 0.011)),
    ("mean_diurnal_range", lambda: per_station("mean_diurnal_range_c", 0.011)),
    ("frost_days", lambda: per_station("frost_days", 0)),
    ("warmest_month", lambda: per_station("warmest_month")),
    ("heatwaves", lambda: per_station("heatwaves", 0)),
    ("longest_heatwave", lambda: record("longest_heatwave", {"days": 0})),
    ("coldest_night", lambda: record("coldest_night", {"min_c": 0.011})),
    ("annual_precip", lambda: per_station("annual_precip_mm", 0.051)),
    ("wettest_day", lambda: record("wettest_day", {"precip_mm": 0.051})),
    ("missing_hours", lambda: per_station("missing_hours", 0)),
    ("duplicate_rows", lambda: close(got.get("duplicate_rows_dropped"), exp["duplicate_rows_dropped"], 0)),
]
for name, f in checks:
    try:
        ok = bool(f())
    except Exception:
        ok = False
    print(json.dumps({"Test": name, "Action": "pass" if ok else "fail"}))
