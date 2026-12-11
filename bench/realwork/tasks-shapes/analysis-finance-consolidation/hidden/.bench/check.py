
import json, sys
exp = json.load(open(".bench/expected-answers.json"))
try:
    got = json.load(open("answers.json"))
except Exception as e:
    got = {}
def num(x):
    try:
        return float(x)
    except (TypeError, ValueError):
        return None
def close(a, b, tol):
    a = num(a)
    return a is not None and abs(a - b) <= tol
money = lambda k: close(got.get(k), exp[k], 1.0)
pct = lambda k: close(got.get(k), exp[k], 0.011)
opex = got.get("opex_usd") if isinstance(got.get("opex_usd"), dict) else {}
checks = {
    "revenue": money("revenue_usd"),
    "cogs": money("cogs_usd"),
    "gross_margin": pct("gross_margin_pct"),
    "opex_marketing": close(opex.get("marketing"), exp["opex_usd"]["marketing"], 1.0),
    "opex_rnd": close(opex.get("rnd"), exp["opex_usd"]["rnd"], 1.0),
    "opex_g_and_a": close(opex.get("g_and_a"), exp["opex_usd"]["g_and_a"], 1.0),
    "operating_income": money("operating_income_usd"),
    "intercompany_eliminated": money("intercompany_revenue_eliminated_usd"),
    "top_customers": got.get("top_customers") == exp["top_customers"],
    "q4_vs_q3_growth": pct("q4_vs_q3_revenue_growth_pct"),
    "reversal_entries": got.get("reversal_entries_excluded") == exp["reversal_entries_excluded"],
}
for k, ok in checks.items():
    print(json.dumps({"Test": k, "Action": "pass" if ok else "fail"}))
