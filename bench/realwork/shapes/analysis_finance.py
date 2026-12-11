"""analysis-finance-consolidation: FY2025 consolidated figures from three subsidiaries' ledger exports (about 24,000 rows,
three formats, one with German headers and decimal commas), a chart of accounts and monthly FX rates. The traps are the
memo's own rules: reversal pairs, intercompany entries, refunds on a contra account, a duplicated export line, entries
outside the fiscal year. Generated data (fixed seed); the answers are computed twice, from the records and by parsing the
written files, and must agree."""
import csv, io, json, random
from datetime import date, timedelta

from build_shapes import Task

SEED = 20251211
SUBS = {"US01": ("USD", "ledger_us01.csv"), "DE01": ("EUR", "ledger_de01.csv"), "JP01": ("JPY", "ledger_jp01.csv")}
ACCOUNTS = [  # account, name, type, opex category
    (4000, "Product revenue", "revenue", ""), (4100, "Services revenue", "revenue", ""),
    (4900, "Sales returns and refunds", "contra_revenue", ""),
    (5000, "Cost of goods sold", "cogs", ""), (5100, "Hosting for customers", "cogs", ""),
    (6000, "Advertising", "opex", "marketing"), (6100, "Events and sponsorships", "opex", "marketing"),
    (6500, "R&D salaries", "opex", "rnd"), (6600, "Development tooling", "opex", "rnd"),
    (7000, "Office rent", "opex", "g_and_a"), (7100, "Legal and audit", "opex", "g_and_a"),
    (8000, "Interest income", "other", ""), (8100, "FX gains and losses", "other", ""),
]
ATYPE = {a: (t, c) for a, _, t, c in ACCOUNTS}
START, END = date(2024, 11, 1), date(2026, 2, 28)
SCALE = {"USD": 1.0, "EUR": 0.92, "JPY": 150.0}  # local amounts per USD of business, roughly

MEMO = """# FY2025 consolidation: what the board pack needs

From: Group Controlling. The three subsidiaries' ledger exports for November 2024 to February 2026 are in `data/`.
We need FY2025 (calendar year 2025, by entry date) consolidated in US dollars. Please put the answers in `answers.json`
in the format at the end. Rules, as agreed with the auditors:

## The files

- `data/subsidiaries.csv`: each subsidiary's code, currency and export file.
- `data/accounts.csv`: the chart of accounts. `type` is one of `revenue`, `contra_revenue`, `cogs`, `opex`, `other`;
  `category` is set for opex accounts.
- `data/fx_monthly.csv`: the average rate of each month, as US dollars per one unit of the currency. USD is 1.
- The ledger exports. Every row is one entry; amounts are in the subsidiary's own currency, signed as recorded.
  - US01 (`ledger_us01.csv`): comma-separated, dates `MM/DD/YYYY`, amounts like `1234.56`.
  - DE01 (`ledger_de01.csv`): the German system's export. Semicolon-separated, dates `DD.MM.YYYY`, amounts with a
    decimal comma and dots for thousands (`1.234,56`). Its columns are `Buchungs-ID` (entry id), `Datum` (date), `Konto`
    (account), `Betrag` (amount), `Gegenpartei` (counterparty), `Text` (memo) and `Storno-von` (the entry this one
    reverses). This export sometimes repeats a line: an entry id is one entry, however often it appears.
  - JP01 (`ledger_jp01.csv`): comma-separated, ISO dates, whole yen in `amount_jpy`.

## How to count

1. Convert every entry to USD at the average rate of its own month (the month of its entry date).
2. **Reversals.** An entry with a value in `reverses` (`Storno-von`) cancels the entry it names. Leave out both the
   reversing entry and the entry it reverses, whatever their dates.
3. **Intercompany.** An entry whose counterparty is one of our own subsidiary codes is intercompany. Leave it out of
   every consolidated figure.
4. **Revenue** is the sum of `revenue` accounts minus the sum of `contra_revenue` accounts (refunds are recorded there
   as positive amounts). A negative amount on a revenue account is a price adjustment and lowers revenue as recorded.
5. **COGS** is the sum of `cogs` accounts; **opex** the sum of `opex` accounts, by category. `other` accounts are in
   none of the figures.
6. Round only the final numbers: money to cents, percentages to two decimals.

## Questions

- `revenue_usd`: consolidated FY2025 revenue.
- `cogs_usd`: consolidated FY2025 COGS.
- `gross_margin_pct`: (revenue - COGS) / revenue x 100.
- `opex_usd`: FY2025 opex by category, an object with `marketing`, `rnd` and `g_and_a`.
- `operating_income_usd`: revenue - COGS - all opex.
- `intercompany_revenue_eliminated_usd`: the FY2025 revenue that rule 3 left out (revenue accounts minus contra
  revenue, intercompany entries only, after rule 2).
- `top_customers`: the three external counterparties with the highest FY2025 revenue (as in rule 4, per
  counterparty), highest first, as a list of their ids.
- `q4_vs_q3_revenue_growth_pct`: consolidated revenue of Oct-Dec 2025 against Jul-Sep 2025, as (Q4 / Q3 - 1) x 100.
- `reversal_entries_excluded`: how many entries, in all three files and over all dates, rule 2 left out.

```json
{
  "revenue_usd": 0.0,
  "cogs_usd": 0.0,
  "gross_margin_pct": 0.0,
  "opex_usd": {"marketing": 0.0, "rnd": 0.0, "g_and_a": 0.0},
  "operating_income_usd": 0.0,
  "intercompany_revenue_eliminated_usd": 0.0,
  "top_customers": ["C-0000", "C-0000", "C-0000"],
  "q4_vs_q3_revenue_growth_pct": 0.0,
  "reversal_entries_excluded": 0
}
```
"""

PROMPT = """Controlling needs the FY2025 consolidated numbers for the board pack. Everything is in this folder: their memo
is README.md, the exports are in data/. Please answer the memo's questions in answers.json, in the format it gives."""


def months():
    m, out = date(2024, 11, 1), []
    while m <= END:
        out.append(m)
        m = date(m.year + (m.month == 12), m.month % 12 + 1, 1)
    return out


def gen():
    rnd = random.Random(SEED)
    fx = {}
    for i, m in enumerate(months()):
        fx[(m.strftime("%Y-%m"), "USD")] = 1.0
        fx[(m.strftime("%Y-%m"), "EUR")] = round(1.06 + 0.04 * rnd.random() + 0.002 * i, 4)
        fx[(m.strftime("%Y-%m"), "JPY")] = round(0.0064 + 0.0006 * rnd.random(), 6)
    customers = [f"C-{n:04d}" for n in rnd.sample(range(1000, 9999), 60)]
    weights = [rnd.paretovariate(1.3) for _ in customers]
    vendors = [f"V-{n:03d}" for n in rnd.sample(range(100, 999), 40)]
    entries = {s: [] for s in SUBS}
    days = (END - START).days + 1
    for s, (cur, _) in SUBS.items():
        k = SCALE[cur]
        seq = 1
        nid = lambda: f"{s[:2]}-{seq:06d}"
        for _ in range(7600):
            d = START + timedelta(days=rnd.randrange(days))
            growth = 1 + 0.25 * ((d - START).days / days)
            r = rnd.random()
            if r < 0.40:
                acct, cp = rnd.choice((4000, 4000, 4100)), rnd.choices(customers, weights)[0]
                amt = rnd.uniform(200, 9000) * growth
                if rnd.random() < 0.02:
                    amt = -rnd.uniform(50, 800)  # a price adjustment
            elif r < 0.46:
                acct, cp, amt = 4900, rnd.choices(customers, weights)[0], rnd.uniform(50, 2500)
            elif r < 0.66:
                acct, cp, amt = rnd.choice((5000, 5100)), rnd.choice(vendors), rnd.uniform(100, 5000) * growth
            elif r < 0.95:
                acct = rnd.choice((6000, 6100, 6500, 6500, 6600, 7000, 7100))
                cp, amt = rnd.choice(vendors), rnd.uniform(100, 6000)
            else:
                acct, cp, amt = rnd.choice((8000, 8100)), "BANK", rnd.uniform(-500, 1500)
            if rnd.random() < 0.035:  # intercompany: a service charged to, or a cost charged by, a sister company
                cp = rnd.choice([o for o in SUBS if o != s])
                acct = rnd.choice((4100, 6600, 7000))
                amt = rnd.uniform(1000, 20000)
            amt = amt * k
            amt = round(amt) if cur == "JPY" else round(amt, 2)
            entries[s].append(dict(id=nid(), date=d, account=acct, amount=amt, cp=cp, memo=rnd.choice(("", "invoice", "monthly", "batch", "adj")), rev=""))
            seq += 1
        # reversal pairs: a later entry, same account and amount, naming the original
        for e in rnd.sample(entries[s], 140):
            d = min(END, e["date"] + timedelta(days=rnd.randrange(1, 45)))
            entries[s].append(dict(id=nid(), date=d, account=e["account"], amount=e["amount"], cp=e["cp"], memo="reversal", rev=e["id"]))
            seq += 1
        entries[s].sort(key=lambda e: (e["date"], e["id"]))
    return fx, entries


def fmt_amount_de(a):
    s = f"{abs(a):,.2f}".replace(",", "X").replace(".", ",").replace("X", ".")
    return ("-" if a < 0 else "") + s


def write_files(fx, entries, rnd):
    files = {"README.md": MEMO}
    files["data/subsidiaries.csv"] = "code,currency,export_file\n" + "".join(f"{s},{c},{f}\n" for s, (c, f) in SUBS.items())
    files["data/accounts.csv"] = "account,name,type,category\n" + "".join(f"{a},{n},{t},{c}\n" for a, n, t, c in ACCOUNTS)
    files["data/fx_monthly.csv"] = "month,currency,usd_per_unit\n" + "".join(f"{m},{c},{r}\n" for (m, c), r in sorted(fx.items()))
    out = io.StringIO()
    w = csv.writer(out, lineterminator="\n")
    w.writerow(["entry_id", "date", "account", "amount", "counterparty", "memo", "reverses"])
    for e in entries["US01"]:
        w.writerow([e["id"], e["date"].strftime("%m/%d/%Y"), e["account"], f"{e['amount']:.2f}", e["cp"], e["memo"], e["rev"]])
    files["data/ledger_us01.csv"] = out.getvalue()
    lines = ["Buchungs-ID;Datum;Konto;Betrag;Gegenpartei;Text;Storno-von"]
    for e in entries["DE01"]:
        line = ";".join([e["id"], e["date"].strftime("%d.%m.%Y"), str(e["account"]), fmt_amount_de(e["amount"]), e["cp"],
                         {"reversal": "Storno"}.get(e["memo"], e["memo"]), e["rev"]])
        lines.append(line)
        if rnd.random() < 0.01:  # the export glitch: the same line again
            lines.append(line)
    files["data/ledger_de01.csv"] = "\n".join(lines) + "\n"
    out = io.StringIO()
    w = csv.writer(out, lineterminator="\n")
    w.writerow(["entry_id", "date", "account", "amount_jpy", "counterparty", "memo", "reverses"])
    for e in entries["JP01"]:
        w.writerow([e["id"], e["date"].isoformat(), e["account"], int(e["amount"]), e["cp"], e["memo"], e["rev"]])
    files["data/ledger_jp01.csv"] = out.getvalue()
    return files


def answers(fx, entries):
    """The memo's questions, from records shaped {sub: [dict(id, date, account, amount, cp, rev)]}."""
    allrows = [(s, e) for s in entries for e in entries[s]]
    reversed_ids = {(s, e["rev"]) for s, e in allrows if e["rev"]}
    excluded = {(s, e["id"]) for s, e in allrows if e["rev"] or (s, e["id"]) in reversed_ids}
    cur = {s: c for s, (c, _) in SUBS.items()}
    rev = cogs = ic = q3 = q4 = 0.0
    opex = {"marketing": 0.0, "rnd": 0.0, "g_and_a": 0.0}
    by_cust = {}
    for s, e in allrows:
        if (s, e["id"]) in excluded or e["date"].year != 2025:
            continue
        usd = e["amount"] * fx[(e["date"].strftime("%Y-%m"), cur[s])]
        t, c = ATYPE[e["account"]]
        sign = 1 if t == "revenue" else -1 if t == "contra_revenue" else 0
        if e["cp"] in SUBS:
            ic += sign * usd
            continue
        if sign:
            rev += sign * usd
            by_cust[e["cp"]] = by_cust.get(e["cp"], 0.0) + sign * usd
            if e["date"].month in (7, 8, 9):
                q3 += sign * usd
            if e["date"].month in (10, 11, 12):
                q4 += sign * usd
        elif t == "cogs":
            cogs += usd
        elif t == "opex":
            opex[c] += usd
    top = sorted(by_cust, key=lambda k: -by_cust[k])[:3]
    return {"revenue_usd": round(rev, 2), "cogs_usd": round(cogs, 2), "gross_margin_pct": round((rev - cogs) / rev * 100, 2),
            "opex_usd": {k: round(v, 2) for k, v in opex.items()}, "operating_income_usd": round(rev - cogs - sum(opex.values()), 2),
            "intercompany_revenue_eliminated_usd": round(ic, 2), "top_customers": top,
            "q4_vs_q3_revenue_growth_pct": round((q4 / q3 - 1) * 100, 2), "reversal_entries_excluded": len(excluded)}


def parse_files(files):
    """An independent reading of the written files by the memo's rules (checks the memo says enough)."""
    fx = {(r["month"], r["currency"]): float(r["usd_per_unit"]) for r in csv.DictReader(io.StringIO(files["data/fx_monthly.csv"]))}
    ent = {s: [] for s in SUBS}
    for r in csv.DictReader(io.StringIO(files["data/ledger_us01.csv"])):
        m, d, y = map(int, r["date"].split("/"))
        ent["US01"].append(dict(id=r["entry_id"], date=date(y, m, d), account=int(r["account"]), amount=float(r["amount"]), cp=r["counterparty"], rev=r["reverses"]))
    seen = set()
    for r in csv.DictReader(io.StringIO(files["data/ledger_de01.csv"]), delimiter=";"):
        if r["Buchungs-ID"] in seen:
            continue
        seen.add(r["Buchungs-ID"])
        d, m, y = map(int, r["Datum"].split("."))
        ent["DE01"].append(dict(id=r["Buchungs-ID"], date=date(y, m, d), account=int(r["Konto"]), amount=float(r["Betrag"].replace(".", "").replace(",", ".")),
                                cp=r["Gegenpartei"], rev=r["Storno-von"]))
    for r in csv.DictReader(io.StringIO(files["data/ledger_jp01.csv"])):
        ent["JP01"].append(dict(id=r["entry_id"], date=date.fromisoformat(r["date"]), account=int(r["account"]), amount=float(r["amount_jpy"]), cp=r["counterparty"], rev=r["reverses"]))
    return fx, ent


CHECK = r'''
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
'''


def build():
    fx, entries = gen()
    files = write_files(fx, entries, random.Random(SEED + 1))
    exp = answers(fx, entries)
    again = answers(*parse_files(files))
    assert exp == again, ("the files do not say what the records hold", exp, again)
    return Task(
        name="analysis-finance-consolidation", prompt=PROMPT, files=files,
        hidden={".bench/check.py": CHECK, ".bench/expected-answers.json": json.dumps(exp, indent=2)},
        hidden_cmd="python3 -I .bench/check.py", total=11,
        meta={"kind": "analysis", "domain": "finance", "lang": "any", "difficulty": "medium",
              "source": "generated: three subsidiaries' ledgers, FX, reversals, intercompany"},
        solution={"answers.json": json.dumps(exp, indent=2)})
