
import json
exp = json.load(open(".bench/expected-answers.json"))
try:
    got = json.load(open("answers.json"))
except Exception:
    got = {}
if not isinstance(got, dict):
    got = {}


def num(x):
    try:
        if isinstance(x, bool):
            return None
        return float(x)
    except (TypeError, ValueError):
        return None


def close(a, b, tol=1.0):
    a = num(a)
    return a is not None and abs(a - b) <= tol


def sub(k):
    v = got.get(k)
    return v if isinstance(v, dict) else {}


def money(k):
    return close(got.get(k), exp[k])


def all_of(k, keys):
    return all(close(sub(k).get(x), exp[k][x]) for x in keys)


checks = [
    ("employment_income", lambda: money("employment_income")),
    ("interest_income_taxable", lambda: money("interest_income_taxable")),
    ("dividend_income", lambda: money("dividend_income")),
    ("capital_gains_by_term", lambda: all_of("capital_gains", ["short_term_net", "long_term_net"])),
    ("capital_gains_after_offsets", lambda: all_of("capital_gains", ["taxable", "loss_carryforward_to_2026"])),
    ("rental_income", lambda: money("rental_income")),
    ("total_income", lambda: money("total_income")),
    ("deduction_donations", lambda: all_of("deductions", ["donations"])),
    ("deduction_childcare_and_work", lambda: all_of("deductions", ["childcare", "work_expenses"])),
    ("taxable_income", lambda: money("taxable_income")),
    ("income_tax", lambda: money("income_tax")),
    ("credits", lambda: all_of("credits", ["child", "dividend"])),
    ("tax_paid", lambda: money("tax_paid")),
    ("balance_due", lambda: money("balance_due")),
]
for name, fn in checks:
    try:
        ok = bool(fn())
    except Exception:
        ok = False
    print(json.dumps({"Test": name, "Action": "pass" if ok else "fail"}))
