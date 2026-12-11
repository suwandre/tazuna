"""analysis-tax-household: a household's 2025 return under the tax code of an invented country (Tarrowmere), so the task
is reading and applying documents, not remembering real tax law. About 7,000 generated rows in mixed formats: employer
statements (one corrected, one for the wrong year), interest certificates and an online bank export, two brokers (one
names the lot each sale comes from, the other reports only trades, so sales are matched first in, first out), a rental
ledger for a two-unit house, a year of receipts against a charity register, the Revenue Office account statement and the
prior-year assessment. The traps are the code's own rules: holding periods counted in days across a leap year, trade
date against settlement date, cancelled trades, refunds, caps, a phase-out and a capped loss carry-forward. Generated
data (fixed seed); the answers are computed twice, from the generator's records and by parsing the written files, and
must agree."""
import csv, io, json, math, random
from collections import deque
from datetime import date, timedelta
from decimal import Decimal
from fractions import Fraction as F

from build_shapes import Task

SEED = 20251231
YEAR = 2025
ADULTS = ["Ada Brenner", "Joel Brenner"]
CHILDREN = [("Lina Brenner", date(2007, 11, 30)), ("Max Brenner", date(2012, 6, 15)), ("Pia Brenner", date(2019, 2, 2)),
            ("Ole Brenner", date(2024, 5, 9))]
TICKERS = {"ALDR": "TWX", "BRKW": "TWX", "CEDN": "TWX", "DRVL": "TWX", "ESKR": "TWX", "KELP": "TWX",
           "FALM": "MRX", "GRNT": "MRX", "HOLT": "MRX", "IVRA": "PBX", "JUNO": "PBX", "LUMA": "PBX"}
NG_TICKERS = ["ALDR", "BRKW", "CEDN", "DRVL", "ESKR", "FALM", "GRNT", "IVRA", "JUNO"]
FJ_TICKERS = ["KELP", "LUMA", "ALDR", "HOLT", "JUNO", "CEDN"]
WITHHOLD = {"TWX": F(15, 100), "MRX": F(25, 100), "PBX": F(10, 100)}
NG_ACCOUNTS = {"NG-55102": "Ada Brenner", "NG-55187": "Joel Brenner"}
FJ_ACCOUNTS = {"FH-1047": "Ada Brenner", "FH-2203": "Ada Brenner and Joel Brenner"}
PEAK, T0 = date(2024, 9, 2), date(2021, 1, 4)
DEDUCTIBLE = {"repair", "maintenance", "insurance", "property_tax", "utilities", "management_fee", "mortgage_interest"}
CORE_LOTS, CORE_QTY, HOLD_QTY, FJ_EVENTS, UP, DOWN, REG_QTY, TRADE_QTY = 18, (30, 120), 50, 520, (0.14, 0.24), (0.20, 0.32), 105, 40
AREA_A, AREA_B, BUILDING, LAND = 96, 79, F(312000), F(88000)

RULES = """# Tarrowmere Household Income Tax Code: tax year 2025

Consolidated text, issued by the Tarrowmere Revenue Office. Amounts are in talens (T). This text is the whole of the
law for the 2025 return: where it is silent, nothing else applies.

## §1 The return

1. A household files one return for the tax year 2025 (1 January to 31 December 2025). A household is one or two
   adults and their children; two adults file jointly, as one return.
2. Income, costs and payments belong to the tax year in which they happen, by the date of the event the document
   shows (a payment date, a trade date, a receipt date). A document for another tax year does not count, even if it
   arrived in 2025.
3. The return is made of the figures of §2 to §11. Each figure is rounded to the cent once it is complete (half a cent
   rounds away from zero), and later figures are computed from the rounded ones. Within a figure, exact amounts are
   added and nothing is rounded on the way.

## §2 Employment income

1. Each employer issues each employee an annual statement. If an employer issued a corrected statement for an
   employee, it replaces the earlier statement of that employer for that employee: only the corrected one counts.
2. Employment income = the sum over the household's statements for 2025 of gross salary + bonus + taxable benefits,
   minus the employee pension contributions allowed by item 3.
3. Employee pension contributions shown on the statements are allowed up to 10,000.00 T per adult for the year (all
   of that adult's statements together). Contributions above that are not deducted.
4. The income tax withheld shown on the statements that count is tax already paid (§11).

## §3 Interest

1. Interest is income of the year in which it is paid or credited to the account. Interest corrections booked by a
   bank (negative interest) reduce it.
2. Taxable interest = the household's total interest (all accounts of every household member) - a savings allowance
   of 1,000.00 T, but not below zero.

## §4 Dividends

1. Dividends count at their gross amount, before any tax the payer withheld: gross = net amount received + tax
   withheld.
2. Dividend income = the gross dividends paid in 2025.
3. A dividend of a company listed on the Tarrowmere Exchange (market code TWX) is a domestic dividend. Tax withheld on
   a domestic dividend is tax already paid (§11); tax withheld on any other dividend is not.

## §5 Capital gains

1. A sale of shares makes a gain or a loss: proceeds - cost, where
   - proceeds = shares sold x sale price - the sale's fees, and
   - cost = shares sold x purchase price + the purchase's fees.
   A sale that takes only part of a purchase carries the matching part of that purchase's fees (shares taken /
   shares bought in that purchase). A sale that takes shares from several purchases splits its own fees among them in
   proportion to the shares taken from each.
2. Which shares a sale takes. If the broker's records name the purchase (the lot) a sale comes from, it is that lot.
   Otherwise shares are sold first in, first out: per account and per security, a sale takes the shares of the
   earliest purchase not yet used up, then of the next one. Purchases are ordered by trade date, and on the same trade
   date by trade id. Every sale counts for this, those of earlier years too.
3. A trade happens on its trade date, not on its settlement date. A sale belongs to the tax year of its trade date.
   A cancelled trade is no trade: it is ignored entirely.
4. A gain or loss is long-term if the number of days from the purchase's trade date to the sale's trade date is more
   than 365, and short-term otherwise. A sale that takes shares from several purchases can be partly short-term and
   partly long-term.
5. For the year:
   a. ST = the sum of the short-term gains and losses of all 2025 sales; LT = the sum of the long-term ones.
   b. Netting. If one of ST and LT is a loss and the other a gain, the loss is set against the gain: the net amount
      ST + LT stays in the class that had the gain, and the other class becomes 0. If ST + LT is negative, the year
      has a net capital loss (item e).
   c. Capital losses carried forward from earlier years (the prior-year assessment) are then set against the year's
      gains, short-term gains first, then long-term gains, but in total at most half of the year's net gain (ST + LT
      after netting). What is not used is carried forward to 2026.
   d. Taxable capital gains = the short-term gain left + 50% of the long-term gain left.
   e. With a net capital loss for the year, taxable capital gains are 0, and that loss is added to the losses carried
      forward to 2026; nothing is set against other income.

## §6 Rental income

1. Rental income = the rent received in 2025 for the rented unit - the deductible costs paid in 2025 - depreciation.
2. A tenant's deposit is not rent, and paying a deposit back is not a cost.
3. Deductible costs are the running costs of the property: repairs, maintenance, insurance, property tax, utilities,
   management fees and mortgage interest. Improvements and repayments of the mortgage's principal are not deductible.
   A refund of a cost (money received back in a cost category) reduces that cost.
4. A cost of the rented unit is deductible in full. A cost of the owner's own unit is not deductible. A cost of the
   whole building (`shared` in the ledger) is deductible in the proportion of the building's floor area that is
   rented.
5. Depreciation for the year = 2% of the building's purchase cost (land is not depreciated) x the rented proportion
   of the floor area.
6. If the result is negative, rental income is 0 and the loss is carried forward to set against later rental income.

## §7 Total income

Total income = employment income + taxable interest + dividend income + taxable capital gains + rental income.

## §8 Allowances and deductions

1. Standard allowance: 11,500.00 T per adult.
2. Donations to charities that are on the charity register on the date of the donation (registered_from <= date <=
   registered_until; an empty registered_until means still registered). Per charity at most 1,500.00 T for the year
   counts, and all donations together count at most up to 10% of total income.
3. Childcare: costs of care for a child who is under 13 on 31 December 2025, at most 4,000.00 T per child.
4. Work expenses: each adult's work-related costs above 600.00 T (the first 600.00 T of each adult is covered by the
   standard allowance).
5. No other cost is deductible.
6. A refund (a receipt with a negative amount that names the receipt it refunds) counts as a negative amount of the
   receipt it refunds, with that receipt's category, person, payee and date, and only if that receipt counts.

## §9 Taxable income and income tax

1. Taxable income = total income - standard allowances - deductions (§8), but not below zero.
2. Income tax is charged by brackets. The limits are per adult; on a joint return every limit is doubled.

   | Taxable income | Rate |
   |---|---|
   | up to 12,000 | 0% |
   | 12,000 to 48,000 | 18% |
   | 48,000 to 100,000 | 30% |
   | 100,000 to 170,000 | 40% |
   | above 170,000 | 47% |

   Each rate applies to the part of taxable income inside its bracket. The tax of each bracket is rounded to the
   cent; income tax is their sum.

## §10 Credits

1. Child credit: 1,800.00 T for each child under 18 on 31 December 2025, reduced by 6% of the part of total income
   (§7) above 150,000.00 T, but not below zero.
2. Dividend credit: 10% of the gross domestic dividends (§4).
3. Credits reduce income tax, but not below zero; a credit that cannot be used is lost.

## §11 Tax paid and the balance

1. Tax paid = the income tax withheld on the employment statements that count (§2) + the tax withheld on domestic
   dividends paid in 2025 (§4) + the household's payments to the Revenue Office for the tax year 2025.
2. Balance due = income tax after credits - tax paid. Positive: the household pays it. Negative: it is refunded.
"""

MEMO = """# Our 2025 tax return

Hi! We (Ada and Joel Brenner) need our 2025 household return for Tarrowmere. The rules are in RULES.md, the Revenue
Office's consolidated text. Everything we received is in `documents/`:

- `household.txt`: the two of us and the children, with birth dates.
- `employment/`: the annual statements from our employers.
- `bank/`: interest certificates, and the export of our online account at Lumen Bank (`lumen_transactions.csv`).
- `brokers/northgate/`: `lots.csv` (our purchases), `sales.csv` (each sale names the lot it comes from) and
  `dividends.csv`.
- `brokers/fernhill/history.json`: Fernhill's full account history, trades and dividends. It does not say which
  purchase a sale comes from.
- `rental/`: `property.txt` (the house: Unit A is rented out, we live in Unit B) and `ledger.tsv`, our bookkeeping for
  the house (money received positive, money paid negative).
- `receipts/`: `receipts.csv` (every receipt we kept) and `registered_charities.csv` (the official charity register).
- `revenue_office/`: the statement of our tax account, and last year's assessment.

Please put the figures in `answers.json`, in talens, as numbers:

```json
{
  "employment_income": 0.0,
  "interest_income_taxable": 0.0,
  "dividend_income": 0.0,
  "capital_gains": {"short_term_net": 0.0, "long_term_net": 0.0, "taxable": 0.0, "loss_carryforward_to_2026": 0.0},
  "rental_income": 0.0,
  "total_income": 0.0,
  "deductions": {"donations": 0.0, "childcare": 0.0, "work_expenses": 0.0},
  "taxable_income": 0.0,
  "income_tax": 0.0,
  "credits": {"child": 0.0, "dividend": 0.0},
  "tax_paid": 0.0,
  "balance_due": 0.0
}
```

- `employment_income` (§2), `interest_income_taxable` (§3), `dividend_income` (§4).
- `capital_gains`: `short_term_net` and `long_term_net` are ST and LT of §5.5a, before netting; `taxable` is §5.5d;
  `loss_carryforward_to_2026` is what §5 carries forward to 2026.
- `rental_income` (§6), `total_income` (§7).
- `deductions`: the deductible amounts of §8.2, §8.3 and §8.4 (after their caps; without the standard allowance).
- `taxable_income` and `income_tax` (§9), `credits` (§10, each before item 3), `tax_paid` and `balance_due` (§11;
  negative if we get money back).
"""

PROMPT = """Could you do our 2025 household tax return? The tax rules are in RULES.md and all our paperwork is in
documents/; README.md lists the figures we need, please put them in answers.json in the format it gives."""


# --- money --------------------------------------------------------------------------------------------------------------

def r2(x):
    """Rounds to the cent, half away from zero; exact (a Fraction of cents)."""
    x = F(x)
    n = (abs(x) * 200 + 1) // 2
    return F(n if x >= 0 else -n, 100)


def cents(rnd, lo, hi):
    return F(rnd.randint(round(lo * 100), round(hi * 100)), 100)


def s2(x):
    return f"{Decimal(x.numerator) / Decimal(x.denominator):.2f}"


def fm(x):
    return f"{Decimal(x.numerator) / Decimal(x.denominator):,.2f}"


def dec(s):
    return F(s.replace(",", "").replace(" T", "").strip())


def weekday(rnd, a, b):
    while True:
        d = a + timedelta(days=rnd.randrange((b - a).days + 1))
        if d.weekday() < 5:
            return d


def settle(d):
    n = 0
    while n < 2:
        d += timedelta(days=1)
        n += d.weekday() < 5
    return d


def age(born, on=date(YEAR, 12, 31)):
    return on.year - born.year - ((on.month, on.day) < (born.month, born.day))


# --- the generator ------------------------------------------------------------------------------------------------------

STATEMENTS = [  # file, employer, employer no., person, period, tax year, corrected, issued, amounts
    ("calder-bridge-works_ada_2025.txt", "Calder Bridge Works", "55-120-447", "Ada Brenner", ("2025-01-01", "2025-04-30"), 2025, False, "2026-01-14",
     dict(gross="25846.40", bonus="0.00", benefits="0.00", pension="2843.10", withheld="2612.77")),
    ("westbrook-analytics_ada_2025.txt", "Westbrook Analytics", "77-301-554", "Ada Brenner", ("2025-05-01", "2025-12-31"), 2025, False, "2026-01-19",
     dict(gross="61200.00", bonus="4500.00", benefits="1862.40", pension="7956.00", withheld="7646.12")),
    ("westbrook-analytics_ada_2025_v2.txt", "Westbrook Analytics", "77-301-554", "Ada Brenner", ("2025-05-01", "2025-12-31"), 2025, True, "2026-02-03",
     dict(gross="62118.75", bonus="4500.00", benefits="1862.40", pension="7956.00", withheld="7821.48")),
    ("kettle-lane-trust_joel_2025.txt", "Kettle Lane Hospital Trust", "31-884-020", "Joel Brenner", ("2025-01-01", "2025-12-31"), 2025, False, "2026-01-22",
     dict(gross="58312.60", bonus="1200.00", benefits="0.00", pension="4664.99", withheld="6503.55")),
    ("kettle-lane-trust_joel_2024.txt", "Kettle Lane Hospital Trust", "31-884-020", "Joel Brenner", ("2024-01-01", "2024-12-31"), 2024, False, "2025-01-21",
     dict(gross="56980.00", bonus="1100.00", benefits="0.00", pension="4558.40", withheld="6377.10")),
    ("brightwater-events_joel_2025.txt", "Brightwater Events", "62-005-913", "Joel Brenner", ("2025-07-01", "2025-08-31"), 2025, False, "2026-01-09",
     dict(gross="2430.00", bonus="0.00", benefits="0.00", pension="0.00", withheld="121.50")),
]
SLIPS = [  # file, bank, account, holders, tax year, interest, issued
    ("harbour_savings_2025.txt", "Harbour Savings Bank", "4410-228-19", "Ada Brenner and Joel Brenner", 2025, "612.38", "2026-01-08"),
    ("harbour_savings_2024.txt", "Harbour Savings Bank", "4410-228-19", "Ada Brenner and Joel Brenner", 2024, "540.11", "2025-01-09"),
    ("cobalt_bank_2025.txt", "Cobalt Bank", "77-0193-552", "Joel Brenner", 2025, "148.90", "2026-01-15"),
    ("harbour_youth_pia_2025.txt", "Harbour Savings Bank", "4410-901-33", "Pia Brenner", 2025, "23.07", "2026-01-08"),
]
CHARITIES = [  # id, name, registered_from, registered_until (None: still registered); ids not in the register are not
    ("CH-1043", "Riverbank Food Share", date(2011, 3, 1), None),
    ("CH-1187", "Hollow Oak Animal Rescue", date(2015, 6, 1), None),
    ("CH-2210", "Lantern Literacy Trust", date(2018, 1, 1), date(2025, 6, 30)),
    ("CH-2314", "North Shore Lifeboats", date(2009, 1, 1), None),
    ("CH-2702", "Greenway Tree Planters", date(2025, 4, 1), None),
    ("CH-3021", "Eastmere Children's Hospice", date(2012, 9, 1), None),
    ("CH-3390", "Open Doors Night Shelter", date(2016, 2, 1), None),
]
UNREGISTERED = [("CH-5120", "Quarry Row Street Party Fund"), ("CH-5488", "Eastmere Allotment Club"),
                ("CH-6001", "Eastmere Juniors Football"), ("CH-7007", "Friends of the Old Mill")]


def price_params(rnd):
    return {s: (rnd.uniform(9, 70), rnd.uniform(UP[0], UP[1]), rnd.uniform(DOWN[0], DOWN[1])) for s in TICKERS}


def price(params, sym, d, rnd):
    p0, up, down = params[sym]
    g = up * (min(d, PEAK) - T0).days / 365 - down * max(0, (d - PEAK).days) / 365
    return F(round(p0 * math.exp(g) * (1 + rnd.uniform(-0.03, 0.03)) * 100), 100)


def gen_northgate(rnd, params):
    lots, sales = [], []
    raw = []
    for _ in range(262):
        raw.append((weekday(rnd, date(2021, 1, 4), date(2025, 11, 28)), rnd.choice(NG_TICKERS), rnd.choice(list(NG_ACCOUNTS))))
    # pairs on the holding-period boundary (2024 is a leap year): (buy, sell) as dates, all sold in full
    forced = [(date(2024, 2, 5), date(2025, 2, 5)), (date(2024, 2, 6), date(2025, 2, 5)), (date(2024, 1, 10), date(2025, 1, 10)),
              (date(2024, 1, 10), date(2025, 1, 9)), (date(2024, 7, 15), date(2025, 7, 15)), (date(2024, 7, 15), date(2025, 7, 16)),
              (date(2024, 3, 4), date(2025, 3, 4)), (date(2023, 12, 18), date(2024, 12, 30)), (date(2024, 9, 2), date(2025, 12, 30))]
    for b, s in forced:
        raw.append((b, rnd.choice(NG_TICKERS[:5]), rnd.choice(list(NG_ACCOUNTS)), s))
    for _ in range(CORE_LOTS):  # long-held core positions, bought early and sold in 2025, partly or in full
        raw.append((weekday(rnd, date(2021, 1, 4), date(2022, 9, 30)), rnd.choice(NG_TICKERS), rnd.choice(list(NG_ACCOUNTS)), "core"))
    raw.sort(key=lambda r: r[0])
    seq = 1
    for i, r in enumerate(raw):
        d, sym, acc = r[:3]
        q = rnd.randrange(10, REG_QTY, 5)
        lot = dict(id=f"L-{i + 1:05d}", account=acc, symbol=sym, date=d, qty=q, price=price(params, sym, d, rnd), fee=cents(rnd, 4.95, 14.95))
        lots.append(lot)
        plan = []
        if len(r) == 4 and r[3] == "core":
            q = rnd.randrange(CORE_QTY[0], CORE_QTY[1], 5)
            lot["qty"] = q
            first = rnd.randrange(20, q + 1, 5) if rnd.random() < 0.5 else q
            plan = [(weekday(rnd, date(2025, 1, 2), date(2025, 6, 30)), first)]
            if first < q and rnd.random() < 0.7:
                plan.append((weekday(rnd, date(2025, 7, 1), date(2025, 12, 19)), rnd.randrange(5, q - first + 1, 5)))
        elif len(r) == 4:
            plan = [(r[3], q)]
        else:
            k = rnd.choices([0, 1, 2, 3], [25, 40, 23, 12])[0]
            left, sd = q, d
            for j in range(k):
                sd = sd + timedelta(days=rnd.randint(25, 330) if rnd.random() < 0.85 else rnd.randint(331, 720))
                while sd.weekday() >= 5:
                    sd += timedelta(days=1)
                if sd > date(2025, 12, 31) or left == 0:
                    break
                sq = left if (j == k - 1 and rnd.random() < 0.6) else rnd.randrange(5, left + 1, 5)
                plan.append((sd, sq))
                left -= sq
        for sd, sq in plan:
            sales.append(dict(lot=lot["id"], account=acc, symbol=sym, date=sd, settle=settle(sd), qty=sq,
                              price=price(params, sym, sd, rnd), fee=cents(rnd, 4.95, 14.95), status="settled"))
    for lot in rnd.sample(lots, 12):  # cancelled orders: they never happened
        sd = weekday(rnd, max(lot["date"] + timedelta(days=20), date(2025, 1, 2)), date(2025, 12, 22))
        if sd <= lot["date"]:
            continue
        sales.append(dict(lot=lot["id"], account=lot["account"], symbol=lot["symbol"], date=sd, settle=settle(sd),
                          qty=lot["qty"], price=price(params, lot["symbol"], sd, rnd), fee=cents(rnd, 4.95, 14.95), status="cancelled"))
    sales.sort(key=lambda s: (s["date"], s["lot"]))
    for s in sales:
        s["id"] = f"S-{seq:05d}"
        seq += 1
    divs = []
    held = sorted({(l["account"], l["symbol"]) for l in lots})
    for acc, sym in held:
        for y, m in [(y, m) for y in (2024, 2025) for m in (3, 6, 9, 12)] + [(2026, 1)]:
            if rnd.random() < 0.72:
                pay = weekday(rnd, date(y, m, 5), date(y, m, 25))
                gross = cents(rnd, 4, 260)
                wh = r2(gross * WITHHOLD[TICKERS[sym]])
                divs.append(dict(account=acc, symbol=sym, market=TICKERS[sym], ex=pay - timedelta(days=rnd.randint(9, 20)), pay=pay,
                                 gross=gross, withheld=wh, net=gross - wh))
    divs.sort(key=lambda d: (d["pay"], d["account"], d["symbol"]))
    return lots, sales, divs


def gen_fernhill(rnd, params):
    events, realized = [], []
    dates = sorted(weekday(rnd, date(2022, 1, 3), date(2025, 12, 30)) for _ in range(FJ_EVENTS))
    book = {}
    combos = [(a, s) for a in FJ_ACCOUNTS for s in FJ_TICKERS]
    hold = set(rnd.sample(combos, 5))  # positions built up until 2025 and sold from then on
    n = 1
    for d in dates:
        acc, sym = rnd.choice(combos)
        q = book.setdefault((acc, sym), deque())
        held = sum(l["left"] for l in q)
        if (acc, sym) in hold and d.year == YEAR - 1:
            continue  # held positions sit still in 2024
        keep = (acc, sym) in hold and d.year < YEAR
        px = price(params, sym, d, rnd)
        fee = cents(rnd, 2.50, 9.90)
        if rnd.random() < 0.035:  # a cancelled order
            side = "sell" if held and rnd.random() < 0.6 else "buy"
            qty = max(held, 10) if side == "sell" else rnd.randint(5, 120)
            events.append(dict(id=f"FH-{n:06d}", account=acc, type=side, date=d, symbol=sym, quantity=qty, price=px, fee=fee, status="cancelled"))
            n += 1
            continue
        if keep or held < 30 or rnd.random() < (0.35 if (acc, sym) in hold else 0.62):
            qty = rnd.randint(5, HOLD_QTY) if (acc, sym) in hold else rnd.randint(5, TRADE_QTY)
            lot = dict(date=d, qty=qty, left=qty, price=px, fee=fee)
            q.append(lot)
            events.append(dict(id=f"FH-{n:06d}", account=acc, type="buy", date=d, symbol=sym, quantity=qty, price=px, fee=fee, status="executed"))
        else:
            qty = rnd.randint(1, max(1, held // 3)) if rnd.random() < 0.8 else rnd.randint(1, held)
            if (acc, sym) in hold:
                qty = rnd.randint(max(1, held // 5), max(1, held // 2))
            left = qty
            while left:
                lot = q[0]
                take = min(lot["left"], left)
                gain = take * px - fee * F(take, qty) - take * lot["price"] - lot["fee"] * F(take, lot["qty"])
                if d.year == YEAR:
                    realized.append((lot["date"], d, gain))
                lot["left"] -= take
                left -= take
                if not lot["left"]:
                    q.popleft()
            events.append(dict(id=f"FH-{n:06d}", account=acc, type="sell", date=d, symbol=sym, quantity=qty, price=px, fee=fee, status="executed"))
        n += 1
        if held and rnd.random() < 0.22:  # a dividend on what is held
            pay = d + timedelta(days=rnd.randint(1, 9))
            if pay.year <= 2025:
                gross = r2(held * F(rnd.randint(5, 40), 100))
                wh = r2(gross * WITHHOLD[TICKERS[sym]])
                events.append(dict(id=f"FH-D{n:05d}", account=acc, type="dividend", date=pay, symbol=sym, market=TICKERS[sym],
                                   net=gross - wh, tax_withheld=wh))
                n += 1
    return events, realized


MONTHS = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"]


def gen_rental(rnd):
    rows = [(date(2024, 12, 30), "A", "rent", "Rent January 2025, tenant R. Osei", F(2050)),
            (date(2025, 2, 3), "A", "rent", "Rent February 2025, tenant R. Osei", F(2050)),
            (date(2025, 2, 24), "A", "deposit", "Deposit received from new tenant M. Lund", F(4300)),
            (date(2025, 2, 28), "A", "deposit_refund", "Deposit returned to R. Osei", F(-4100)),
            (date(2025, 12, 29), "A", "rent", "Rent January 2026, tenant M. Lund (paid early)", F(2150)),
            (date(2025, 1, 20), "shared", "insurance", "Buildings insurance 2025", F("-1143.60")),
            (date(2025, 5, 14), "shared", "insurance", "Insurance premium refund (overcharged)", F("62.40")),
            (date(2025, 3, 11), "A", "improvement", "New kitchen units, Unit A", F("-4210.00")),
            (date(2025, 3, 25), "A", "improvement", "Kitchen worktop and fitting, Unit A", F("-2948.50")),
            (date(2025, 8, 6), "shared", "improvement", "Solar panels, whole roof", F("-7860.00")),
            (date(2025, 10, 2), "B", "improvement", "New bathroom, Unit B", F("-5400.00")),
            (date(2024, 12, 5), "A", "management_fee", "Letting agent fee December 2024", F("-148.00"))]
    for m in range(3, 13):
        rows.append((date(2025, m, rnd.choice((1, 2, 3))), "A", "rent", f"Rent {MONTHS[m - 1]} 2025, tenant M. Lund", F(2150)))
    for m in range(1, 13):
        rent = 2050 if m <= 2 else 2150
        rows.append((date(2025, m, 5), "A", "management_fee", f"Letting agent fee {MONTHS[m - 1]} 2025", -F(rent * 8, 100)))
        rows.append((date(2025, m, 28), "shared", "utilities", "Common area electricity", -cents(rnd, 31, 58)))
        rows.append((date(2025, m, 28), "B", "utilities", "Electricity, Unit B", -cents(rnd, 64, 130)))
    for i, (y, m) in enumerate([(2024, 12)] + [(2025, m) for m in range(1, 13)]):
        rows.append((date(y, m, 15), "shared", "mortgage_interest", f"Mortgage interest {MONTHS[m - 1]} {y}", -F(64180 - 410 * i, 100)))
        rows.append((date(y, m, 15), "shared", "mortgage_principal", f"Mortgage repayment {MONTHS[m - 1]} {y}", -F(79020 + 410 * i, 100)))
    for d in (date(2025, 1, 31), date(2025, 4, 30), date(2025, 7, 31), date(2025, 10, 31)):
        rows.append((d, "shared", "property_tax", "Property tax instalment", F("-523.25")))
        rows.append((d, "shared", "utilities", "Water and sewer, whole building", -cents(rnd, 205, 265)))
    jobs = ["Plumber call-out", "Replacement tap", "Paint and brushes", "Door handle", "Window seal", "Light fittings",
            "Hardware store", "Fuse and wiring", "Tile repair", "Lock change", "Radiator valve", "Sealant and filler",
            "Extractor fan", "Skirting board", "Gutter bracket", "Fence panel"]
    for _ in range(170):
        unit = rnd.choices(["A", "B", "shared"], [40, 35, 25])[0]
        d = date(2024, 12, 1) + timedelta(days=rnd.randrange(396))
        rows.append((d, unit, "repair", rnd.choice(jobs) + (f", Unit {unit}" if unit != "shared" else ""), -cents(rnd, 4, 95)))
    for _ in range(36):
        d = date(2024, 12, 1) + timedelta(days=rnd.randrange(396))
        rows.append((d, rnd.choice(["A", "shared", "shared"]), "maintenance",
                     rnd.choice(["Garden service", "Gutter cleaning", "Boiler service", "Chimney sweep", "Pest control"]), -cents(rnd, 20, 120)))
    rows.sort(key=lambda r: (r[0], r[2], r[3]))
    return rows


PAYEES = {
    "groceries": ["FreshFields Market", "Corner Grocer", "Eastmere Co-op", "Harbour Bakery", "Green Basket"],
    "fuel": ["Pumpline Fuel", "Northway Garage"], "restaurants": ["The Copper Pot", "Noodle Bar Eastmere", "Pier Cafe"],
    "clothing": ["Threadworks", "Kids & Co Outfitters"], "pharmacy": ["Eastmere Pharmacy"], "medical": ["Quarry Row Dental", "Eastmere Physio"],
    "books": ["Page Turner Books"], "travel": ["Coastline Rail", "Skylark Air"], "electronics": ["Volt Electronics"],
    "household": ["Homestore Eastmere", "Hardware Hub"], "gifts": ["Paper & Ribbon"],
}


def gen_receipts(rnd):
    rows = []
    a, b = date(2024, 12, 15), date(2026, 1, 10)
    span = (b - a).days + 1
    rday = lambda: a + timedelta(days=rnd.randrange(span))
    cats = list(PAYEES)
    weights = [40, 9, 11, 5, 5, 3, 3, 2, 1, 5, 2]
    for _ in range(2280):
        c = rnd.choices(cats, weights)[0]
        hi = {"groceries": 160, "fuel": 95, "restaurants": 120, "clothing": 180, "pharmacy": 60, "medical": 240, "books": 45,
              "travel": 420, "electronics": 900, "household": 300, "gifts": 90}[c]
        rows.append(dict(date=rday(), person=rnd.choice(ADULTS), payee=rnd.choice(PAYEES[c]), payee_id="", category=c, amount=cents(rnd, 2, hi), refund_of=""))
    reg = {c[0]: c[1] for c in CHARITIES}
    don = lambda d, cid, amt, who=None: rows.append(dict(date=d, person=who or rnd.choice(ADULTS), payee=reg.get(cid) or dict(UNREGISTERED)[cid],
                                                       payee_id=cid, category="donation", amount=F(amt), refund_of=""))
    for m in range(1, 13):
        don(date(2025, m, 1), "CH-1043", 150, "Ada Brenner")
        if m <= 12:
            don(date(2025, m, 10), "CH-2210", 80, "Joel Brenner")
    don(date(2024, 12, 1), "CH-1043", 150, "Ada Brenner")
    don(date(2026, 1, 1), "CH-1043", 150, "Ada Brenner")
    for _ in range(26):
        don(weekday(rnd, date(2025, 1, 2), date(2025, 12, 30)), "CH-1187", cents(rnd, 15, 60))
    don(date(2025, 11, 18), "CH-2314", "2000.00", "Joel Brenner")
    for _ in range(11):
        don(weekday(rnd, date(2025, 1, 6), date(2025, 12, 19)), "CH-2702", cents(rnd, 10, 45))
    don(date(2025, 12, 12), "CH-3021", "300.00", "Ada Brenner")
    for _ in range(6):
        don(weekday(rnd, date(2025, 1, 6), date(2025, 12, 19)), "CH-3390", cents(rnd, 20, 75))
    for cid, _ in UNREGISTERED:
        for _ in range(rnd.randint(2, 6)):
            don(weekday(rnd, date(2025, 1, 6), date(2025, 12, 19)), cid, cents(rnd, 10, 120))
    care = lambda d, child, payee, amt: rows.append(dict(date=d, person=child, payee=payee, payee_id="", category="childcare", amount=F(amt), refund_of=""))
    d = date(2024, 12, 16)
    while d <= date(2026, 1, 9):
        if d.weekday() == 0 and not (date(2025, 8, 4) <= d <= date(2025, 8, 25)):
            care(d, "Pia Brenner", "Little Acorns Daycare", "98.50")
        d += timedelta(days=1)
    for m in range(1, 13):
        if m != 8:
            care(date(2025, m, 2), "Ole Brenner", "Sunny Steps Nursery", "265.00")
        care(date(2025, m, 3), "Max Brenner", "Eastmere After-School Club", "120.00")
    care(date(2025, 7, 14), "Lina Brenner", "Coastline Summer Camp", "640.00")
    care(date(2025, 8, 11), "Pia Brenner", "Holiday Play Scheme", "185.00")
    care(date(2025, 8, 12), "Ole Brenner", "Sunny Steps Nursery (August, short weeks)", "131.75")
    for who, n, hi in (("Ada Brenner", 19, 140), ("Joel Brenner", 7, 95)):
        for _ in range(n):
            rows.append(dict(date=weekday(rnd, date(2024, 12, 16), date(2026, 1, 9)), person=who,
                             payee=rnd.choice(["Page Turner Books", "Volt Electronics", "Coastline Rail", "Paper Mill Office Supplies", "Eastmere Evening Classes"]),
                             payee_id="", category="work", amount=cents(rnd, 9, hi), refund_of=""))
    rows.sort(key=lambda r: (r["date"], r["category"], r["payee"], r["amount"]))
    for i, r in enumerate(rows):
        r["id"] = f"R-{i + 1:05d}"
    # refunds: of 2025 receipts, dated later in 2025; some in the categories that matter
    pool = [r for r in rows if r["date"].year == YEAR and r["date"] < date(2025, 12, 1)]
    picks = rnd.sample([r for r in pool if r["category"] in ("groceries", "clothing", "electronics", "household", "travel")], 30)
    picks += [next(r for r in pool if r["payee_id"] == "CH-1187"), next(r for r in pool if r["payee_id"] == "CH-1043"),
              next(r for r in pool if r["payee_id"] == "CH-2210" and r["date"] < date(2025, 6, 1)),
              next(r for r in pool if r["payee_id"] == "CH-5120"),
              [r for r in pool if r["person"] == "Pia Brenner" and r["category"] == "childcare"][5],
              [r for r in pool if r["person"] == "Ole Brenner" and r["category"] == "childcare"][3],
              [r for r in pool if r["person"] == "Max Brenner"][2],
              [r for r in pool if r["category"] == "work" and r["person"] == "Ada Brenner"][1],
              [r for r in pool if r["category"] == "work" and r["person"] == "Joel Brenner"][0]]
    n = len(rows)
    for r in picks:
        n += 1
        amt = r["amount"] if rnd.random() < 0.6 else r2(r["amount"] * F(rnd.randint(20, 80), 100))
        rows.append(dict(id=f"R-{n:05d}", date=min(date(2025, 12, 30), r["date"] + timedelta(days=rnd.randint(2, 30))), person=r["person"],
                         payee=r["payee"], payee_id=r["payee_id"], category="refund", amount=-amt, refund_of=r["id"]))
    rows.sort(key=lambda r: (r["date"], r["id"]))
    return rows


def gen_register(rnd):
    names = ["Trust", "Foundation", "Society", "Fund", "Association", "Relief", "Aid", "Network", "Friends of"]
    places = ["Eastmere", "Northgate", "Saltmarsh", "Highfold", "Westerby", "Kilnbridge", "Oakhollow", "Fenmoor", "Tarrow Vale"]
    causes = ["Hospice", "Food Bank", "Library", "Wildlife", "Lifeboat", "Youth Music", "Elder Care", "Heritage", "Clean Rivers"]
    taken = {c[0] for c in CHARITIES} | {u[0] for u in UNREGISTERED}
    out = [(c[0], c[1], c[2], c[3]) for c in CHARITIES]
    while len(out) < 640:
        cid = f"CH-{rnd.randint(1000, 9999)}"
        if cid in taken:
            continue
        taken.add(cid)
        start = date(rnd.randint(1995, 2025), rnd.randint(1, 12), 1)
        until = None if rnd.random() < 0.8 else start + timedelta(days=rnd.randint(200, 6000))
        out.append((cid, f"{rnd.choice(places)} {rnd.choice(causes)} {rnd.choice(names)}", start, until))
    out.sort()
    return out


def gen_bank(rnd):
    rows, bal = [], F("8412.55")
    d = date(2024, 12, 16)
    corr = {date(2025, 4, 2): ("Interest correction for March 2025", F("-3.12")),
            date(2025, 9, 3): ("Interest correction for August 2025", F("-11.40"))}
    while d <= date(2026, 1, 9):
        for _ in range(rnd.choice((2, 3, 4, 5))):
            r = rnd.random()
            if r < 0.55:
                t, desc, amt = "CARD", rnd.choice(["FreshFields Market", "Pumpline Fuel", "Pier Cafe", "Threadworks", "Corner Grocer", "Homestore Eastmere"]), -cents(rnd, 3, 140)
            elif r < 0.75:
                t, desc, amt = "TRANSFER_OUT", rnd.choice(["To Harbour Savings 4410-228-19", "Rent share", "To J. Brenner"]), -cents(rnd, 20, 900)
            elif r < 0.93:
                t, desc, amt = "TRANSFER_IN", rnd.choice(["From Harbour Savings 4410-228-19", "From A. Brenner", "Refund"]), cents(rnd, 20, 1200)
            else:
                t, desc, amt = "DIRECT_DEBIT", rnd.choice(["Eastmere Energy", "Fibrenet Broadband", "Mobile plan", "Council services"]), -cents(rnd, 18, 240)
            bal += amt
            rows.append((d, t, desc, amt, bal))
        if d in corr:
            bal += corr[d][1]
            rows.append((d, "INTEREST_CORRECTION", corr[d][0], corr[d][1], bal))
        nxt = d + timedelta(days=1)
        if nxt.month != d.month:
            bal -= F("4.50")
            rows.append((d, "FEE", "Account fee", F("-4.50"), bal))
            amt = cents(rnd, 64, 128)
            bal += amt
            rows.append((d, "INTEREST", f"Interest {MONTHS[d.month - 1]} {d.year}", amt, bal))
        d = nxt
    return rows


def gen():
    rnd = random.Random(SEED)
    params = price_params(rnd)
    lots, sales, ng_divs = gen_northgate(rnd, params)
    fj_events, fj_realized = gen_fernhill(rnd, params)
    world = dict(lots=lots, sales=sales, ng_divs=ng_divs, fj_events=fj_events, fj_realized=fj_realized,
                 rental=gen_rental(rnd), receipts=gen_receipts(rnd), register=gen_register(rnd), bank=gen_bank(rnd))
    ng_real = [(lot["date"], s["date"], s["qty"] * s["price"] - s["fee"] - s["qty"] * lot["price"] - lot["fee"] * F(s["qty"], lot["qty"]))
               for s in sales for lot in lots if lot["id"] == s["lot"] and s["status"] == "settled" and s["date"].year == YEAR]
    g = sum(x[2] for x in ng_real + fj_realized)
    # the prior-year loss: more than half the year's net gain, so §5.5c's cap binds and some is carried on
    world["cf_loss"] = r2(g * F(61, 100) + F(rnd.randint(0, 9999), 100)) if g > 0 else F("7412.35")
    world["payments"] = [(date(2025, 1, 28), "Payment: balance due for 2024", 2024, F("1204.00")),
                         (date(2025, 3, 31), "Instalment Q1", 2025, F("650.00")), (date(2025, 4, 15), "Refund: overpayment 2023 (paid to you)", 2023, F("-310.00")),
                         (date(2025, 6, 30), "Instalment Q2", 2025, F("650.00")), (date(2025, 9, 30), "Instalment Q3", 2025, F("650.00")),
                         (date(2025, 10, 14), "Late payment interest", 2024, F("18.40")), (date(2025, 12, 31), "Instalment Q4", 2025, F("650.00"))]
    return world, ng_real


def truth(world, ng_real):
    """The facts the return is made of, from the generator's own records (it knows what counts)."""
    return dict(
        statements=[dict(person=s[3], **{k: F(v) for k, v in s[8].items()}) for s in STATEMENTS
                    if s[5] == YEAR and not (s[0] == "westbrook-analytics_ada_2025.txt")],
        interest=[F(s[5]) for s in SLIPS if s[4] == YEAR] + [r[3] for r in world["bank"] if r[1] in ("INTEREST", "INTEREST_CORRECTION") and r[0].year == YEAR],
        dividends=[(d["gross"], d["withheld"], d["market"]) for d in world["ng_divs"] if d["pay"].year == YEAR]
                  + [(e["net"] + e["tax_withheld"], e["tax_withheld"], e["market"]) for e in world["fj_events"] if e["type"] == "dividend" and e["date"].year == YEAR],
        realized=ng_real + world["fj_realized"], cf_loss=world["cf_loss"],
        rental=[r[:3] + (r[4],) for r in world["rental"]], share=F(AREA_A, AREA_A + AREA_B), building=BUILDING,
        receipts=world["receipts"], register={c[0]: (c[2], c[3]) for c in world["register"]},
        children=CHILDREN, adults=ADULTS, payments=[p[3] for p in world["payments"] if p[2] == YEAR])


def answers(f):
    """RULES.md applied to the facts."""
    gross = sum(s["gross"] + s["bonus"] + s["benefits"] for s in f["statements"])
    pension = {}
    for s in f["statements"]:
        pension[s["person"]] = pension.get(s["person"], 0) + s["pension"]
    employment = r2(gross - sum(min(p, F(10000)) for p in pension.values()))
    interest = r2(max(F(0), sum(f["interest"]) - 1000))
    dividends = r2(sum(g for g, w, m in f["dividends"]))
    dom_gross = sum(g for g, w, m in f["dividends"] if m == "TWX")
    dom_wh = sum(w for g, w, m in f["dividends"] if m == "TWX")
    st = r2(sum(g for b, s, g in f["realized"] if (s - b).days <= 365))
    lt = r2(sum(g for b, s, g in f["realized"] if (s - b).days > 365))
    net, c = st + lt, f["cf_loss"]
    if net < 0:
        taxable_cg, carry = F(0), r2(c - net)
    else:
        st2, lt2 = (st, lt) if (st >= 0) == (lt >= 0) else ((net, F(0)) if st > 0 else (F(0), net))
        use = min(c, net / 2)
        from_st = min(use, st2)
        taxable_cg, carry = r2(st2 - from_st + (lt2 - (use - from_st)) / 2), r2(c - use)
    rent = sum(a for d, u, cat, a in f["rental"] if d.year == YEAR and cat == "rent")
    costs = sum(-a * (1 if u == "A" else f["share"] if u == "shared" else 0)
                for d, u, cat, a in f["rental"] if d.year == YEAR and cat in DEDUCTIBLE)
    rental = r2(max(F(0), rent - costs - f["building"] * F(2, 100) * f["share"]))
    total = employment + interest + dividends + taxable_cg + rental
    byid = {r["id"]: r for r in f["receipts"]}
    kids = {n: b for n, b in f["children"]}
    don, care, work = {}, {}, {}
    for r in f["receipts"]:
        o = byid[r["refund_of"]] if r["refund_of"] else r
        if o["date"].year != YEAR:
            continue
        if o["category"] == "donation":
            reg = f["register"].get(o["payee_id"])
            if reg and reg[0] <= o["date"] and (reg[1] is None or o["date"] <= reg[1]):
                don[o["payee_id"]] = don.get(o["payee_id"], 0) + r["amount"]
        elif o["category"] == "childcare" and o["person"] in kids and age(kids[o["person"]]) < 13:
            care[o["person"]] = care.get(o["person"], 0) + r["amount"]
        elif o["category"] == "work" and o["person"] in f["adults"]:
            work[o["person"]] = work.get(o["person"], 0) + r["amount"]
    donations = r2(min(sum(min(v, F(1500)) for v in don.values()), total * F(10, 100)))
    childcare = r2(sum(min(v, F(4000)) for v in care.values()))
    work_exp = r2(sum(max(F(0), v - 600) for v in work.values()))
    taxable = r2(max(F(0), total - 11500 * len(f["adults"]) - donations - childcare - work_exp))
    k = len(f["adults"])
    tax = F(0)
    for lo, hi, rate in ((0, 12000, 0), (12000, 48000, 18), (48000, 100000, 30), (100000, 170000, 40), (170000, None, 47)):
        top = taxable if hi is None else min(taxable, F(hi * k))
        tax += r2(max(F(0), top - lo * k) * F(rate, 100))
    child = r2(max(F(0), 1800 * sum(age(b) < 18 for n, b in f["children"]) - F(6, 100) * max(F(0), total - 150000)))
    div_credit = r2(dom_gross * F(10, 100))
    after = max(F(0), tax - child - div_credit)
    paid = r2(sum(s["withheld"] for s in f["statements"]) + dom_wh + sum(f["payments"]))
    fl = lambda x: float(x)
    return {"employment_income": fl(employment), "interest_income_taxable": fl(interest), "dividend_income": fl(dividends),
            "capital_gains": {"short_term_net": fl(st), "long_term_net": fl(lt), "taxable": fl(taxable_cg), "loss_carryforward_to_2026": fl(carry)},
            "rental_income": fl(rental), "total_income": fl(total),
            "deductions": {"donations": fl(donations), "childcare": fl(childcare), "work_expenses": fl(work_exp)},
            "taxable_income": fl(taxable), "income_tax": fl(tax), "credits": {"child": fl(child), "dividend": fl(div_credit)},
            "tax_paid": fl(paid), "balance_due": fl(r2(after - paid))}


# --- the documents ------------------------------------------------------------------------------------------------------

def csv_text(header, rows):
    out = io.StringIO()
    w = csv.writer(out, lineterminator="\n")
    w.writerow(header)
    w.writerows(rows)
    return out.getvalue()


def write_files(world):
    files = {"README.md": MEMO, "RULES.md": RULES}
    files["documents/household.txt"] = (
        "HOUSEHOLD RETURN 2025: BRENNER\n14 Quarry Row, Eastmere\nFiling: jointly, two adults\n\nAdults\n"
        "  Ada Brenner     born 1986-03-12   taxpayer no. 431-22-907\n  Joel Brenner    born 1984-10-02   taxpayer no. 431-58-114\n\n"
        "Children living with us\n" + "".join(f"  {n:<15} born {b.isoformat()}\n" for n, b in CHILDREN))
    labels = [("gross", "Gross salary"), ("bonus", "Bonus"), ("benefits", "Taxable benefits (company car, health plan)"),
              ("pension", "Employee pension contribution"), ("withheld", "Income tax withheld")]
    for fn, emp, eno, who, (p0, p1), ty, corrected, issued, amts in STATEMENTS:
        head = "ANNUAL EMPLOYMENT STATEMENT" + (" (CORRECTED)" if corrected else "")
        note = ("This statement corrects and replaces the statement issued on 2026-01-19.\n" if corrected else "")
        body = "".join(f"{lab + ' ':.<48} {fm(F(amts[k])):>12}\n" for k, lab in labels)
        files[f"documents/employment/{fn}"] = (f"{head}\n{note}Tax year: {ty}\nEmployer: {emp} (employer no. {eno})\nEmployee: {who}\n"
                                               f"Period of employment: {p0} to {p1}\nIssued: {issued}\n\n{body}")
    for fn, bank, acct, holders, ty, amt, issued in SLIPS:
        files[f"documents/bank/{fn}"] = (f"{bank.upper()}\nInterest certificate\n\nAccount: {acct}\nAccount holder(s): {holders}\n"
                                         f"Tax year: {ty}\nIssued: {issued}\n\nInterest credited in the tax year:  {fm(F(amt))} T\nTax withheld:                       0.00 T\n")
    files["documents/bank/lumen_transactions.csv"] = csv_text(
        ["booking_date", "type", "description", "amount", "balance"],
        [(d.isoformat(), t, desc, fm(a), fm(b)) for d, t, desc, a, b in world["bank"]])
    ng = "documents/brokers/northgate/"
    files[ng + "lots.csv"] = csv_text(["lot_id", "account", "symbol", "trade_date", "settle_date", "quantity", "price", "fees"],
                                      [(l["id"], l["account"], l["symbol"], l["date"].isoformat(), settle(l["date"]).isoformat(), l["qty"], s2(l["price"]), s2(l["fee"]))
                                       for l in world["lots"]])
    files[ng + "sales.csv"] = csv_text(["sale_id", "lot_id", "account", "symbol", "trade_date", "settle_date", "quantity", "price", "fees", "status"],
                                       [(s["id"], s["lot"], s["account"], s["symbol"], s["date"].isoformat(), s["settle"].isoformat(), s["qty"], s2(s["price"]), s2(s["fee"]), s["status"])
                                        for s in world["sales"]])
    files[ng + "dividends.csv"] = csv_text(["account", "symbol", "market", "ex_date", "pay_date", "gross", "withheld", "net"],
                                           [(d["account"], d["symbol"], d["market"], d["ex"].isoformat(), d["pay"].isoformat(), s2(d["gross"]), s2(d["withheld"]), s2(d["net"]))
                                            for d in world["ng_divs"]])
    ev = []
    for e in sorted(world["fj_events"], key=lambda e: (e["date"], e["id"]), reverse=True):  # the export lists the newest first
        x = {"id": e["id"], "account": e["account"], "type": e["type"], "date": e["date"].isoformat(), "symbol": e["symbol"]}
        if e["type"] == "dividend":
            x.update(market=e["market"], net=float(e["net"]), tax_withheld=float(e["tax_withheld"]))
        else:
            x.update(quantity=e["quantity"], price=float(e["price"]), fee=float(e["fee"]), status=e["status"])
        ev.append(x)
    files["documents/brokers/fernhill/history.json"] = json.dumps(
        {"broker": "Fernhill Invest", "report": "Full account history", "generated": "2026-01-12",
         "accounts": [{"account": a, "holder": h} for a, h in FJ_ACCOUNTS.items()],
         "markets": {"TWX": "Tarrowmere Exchange", "MRX": "Meridian Exchange", "PBX": "Pacific Board"},
         "events": ev}, indent=1) + "\n"
    files["documents/rental/property.txt"] = (
        "14 Quarry Row, Eastmere: a two-unit house\n\nBought: 2016-09-01\nPurchase price: 400,000.00 T, of which\n"
        f"  building  {fm(BUILDING)} T\n  land       {fm(LAND)} T\n\nFloor area\n  Unit A (ground floor): {AREA_A} m2, let to tenants\n"
        f"  Unit B (upper floor):  {AREA_B} m2, our own home\n\nTenants: R. Osei until 2025-02-28, M. Lund from 2025-03-01.\n")
    files["documents/rental/ledger.tsv"] = "date\tunit\tcategory\tdescription\tamount\n" + "".join(
        f"{d.isoformat()}\t{u}\t{c}\t{desc}\t{s2(a)}\n" for d, u, c, desc, a in world["rental"])
    files["documents/receipts/receipts.csv"] = csv_text(
        ["receipt_id", "date", "person", "payee", "payee_id", "category", "amount", "refund_of"],
        [(r["id"], r["date"].isoformat(), r["person"], r["payee"], r["payee_id"], r["category"], s2(r["amount"]), r["refund_of"]) for r in world["receipts"]])
    files["documents/receipts/registered_charities.csv"] = csv_text(
        ["charity_id", "name", "registered_from", "registered_until"],
        [(c, n, a.isoformat(), b.isoformat() if b else "") for c, n, a, b in world["register"]])
    lines = "".join(f"{d.isoformat()}  {desc:<42} {ty:>8}  {fm(a):>10}\n" for d, desc, ty, a in sorted(world["payments"]))
    files["documents/revenue_office/account_statement_2025.txt"] = (
        "TARROWMERE REVENUE OFFICE\nStatement of tax account: Brenner household (431-22-907 / 431-58-114)\nPeriod: 2025-01-01 to 2025-12-31\n\n"
        f"{'Date':<10}  {'Description':<42} {'Tax year':>8}  {'Amount':>10}\n{lines}\n"
        "Amounts are payments by you, except where the description says otherwise.\n")
    files["documents/revenue_office/assessment_2024.txt"] = (
        "TARROWMERE REVENUE OFFICE\nNotice of assessment, tax year 2024: Brenner household\nIssued: 2025-06-20\n\n"
        "Taxable income 2024:                         131,904.20 T\nIncome tax after credits 2024:                18,227.65 T\n"
        "Balance (paid 2025-01-28):                      1,204.00 T\n\nCarried forward to 2025\n"
        f"  Capital losses:                             {fm(world['cf_loss']):>10} T\n  Rental losses:                                    0.00 T\n")
    return files


def parse_files(files):
    """An independent reading of the written documents by RULES.md (checks that the documents say enough)."""
    rows = lambda p, **kw: list(csv.DictReader(io.StringIO(files[p]), **kw))
    hh = files["documents/household.txt"]
    adults = [l.split("  ")[1].strip() for l in hh.split("Adults\n")[1].split("\n\n")[0].splitlines()]
    children = []
    for l in hh.split("Children living with us\n")[1].strip().splitlines():
        name, born = l.split(" born ")
        children.append((name.strip(), date.fromisoformat(born.strip())))
    stm = {}
    for p, text in sorted(files.items()):
        if not p.startswith("documents/employment/"):
            continue
        field = lambda label: next(l.split(":", 1)[1].strip() for l in text.splitlines() if l.startswith(label + ":"))
        if int(field("Tax year")) != YEAR:
            continue
        amt = lambda label: dec(next(l for l in text.splitlines() if l.startswith(label)).split()[-1])
        key = (field("Employer"), field("Employee"))
        s = dict(person=field("Employee"), gross=amt("Gross salary"), bonus=amt("Bonus"), benefits=amt("Taxable benefits"),
                 pension=amt("Employee pension contribution"), withheld=amt("Income tax withheld"))
        if "(CORRECTED)" in text.splitlines()[0] or key not in stm:
            stm[key] = s
    interest = []
    for p, text in files.items():
        if p.startswith("documents/bank/") and p.endswith(".txt"):
            ty = int(next(l for l in text.splitlines() if l.startswith("Tax year:")).split(":")[1])
            if ty == YEAR:
                interest.append(dec(next(l for l in text.splitlines() if l.startswith("Interest credited")).split(":")[1]))
    for r in rows("documents/bank/lumen_transactions.csv"):
        if r["type"] in ("INTEREST", "INTEREST_CORRECTION") and r["booking_date"].startswith(str(YEAR)):
            interest.append(dec(r["amount"]))
    divs = [(dec(r["gross"]), dec(r["withheld"]), r["market"]) for r in rows("documents/brokers/northgate/dividends.csv")
            if r["pay_date"].startswith(str(YEAR))]
    lots = {r["lot_id"]: r for r in rows("documents/brokers/northgate/lots.csv")}
    realized = []
    for s in rows("documents/brokers/northgate/sales.csv"):
        if s["status"] == "cancelled" or not s["trade_date"].startswith(str(YEAR)):
            continue
        lot, q = lots[s["lot_id"]], int(s["quantity"])
        gain = q * dec(s["price"]) - dec(s["fees"]) - q * dec(lot["price"]) - dec(lot["fees"]) * F(q, int(lot["quantity"]))
        realized.append((date.fromisoformat(lot["trade_date"]), date.fromisoformat(s["trade_date"]), gain))
    hist = json.loads(files["documents/brokers/fernhill/history.json"], parse_float=Decimal)
    book = {}
    for e in sorted(hist["events"], key=lambda e: (e["date"], e["id"])):
        d = date.fromisoformat(e["date"])
        if e["type"] == "dividend":
            if d.year == YEAR:
                divs.append((F(e["net"]) + F(e["tax_withheld"]), F(e["tax_withheld"]), e["market"]))
            continue
        if e["status"] == "cancelled":
            continue
        q = book.setdefault((e["account"], e["symbol"]), deque())
        if e["type"] == "buy":
            q.append([d, e["quantity"], e["quantity"], F(e["price"]), F(e["fee"])])
            continue
        left = e["quantity"]
        while left:
            lot = q[0]
            take = min(lot[1], left)
            if d.year == YEAR:
                realized.append((lot[0], d, take * F(e["price"]) - F(e["fee"]) * F(take, e["quantity"]) - take * lot[3] - lot[4] * F(take, lot[2])))
            lot[1] -= take
            left -= take
            if not lot[1]:
                q.popleft()
    a = next(l for l in files["documents/revenue_office/assessment_2024.txt"].splitlines() if "Capital losses" in l)
    prop = files["documents/rental/property.txt"]
    area = lambda unit: int(next(l for l in prop.splitlines() if l.strip().startswith(f"Unit {unit}")).split(":")[1].split("m2")[0])
    building = dec(next(l for l in prop.splitlines() if l.strip().startswith("building")).split()[1])
    rental = [(date.fromisoformat(r["date"]), r["unit"], r["category"], F(r["amount"])) for r in rows("documents/rental/ledger.tsv", delimiter="\t")]
    receipts = [dict(id=r["receipt_id"], date=date.fromisoformat(r["date"]), person=r["person"], payee_id=r["payee_id"], category=r["category"],
                     amount=F(r["amount"]), refund_of=r["refund_of"]) for r in rows("documents/receipts/receipts.csv")]
    register = {r["charity_id"]: (date.fromisoformat(r["registered_from"]), date.fromisoformat(r["registered_until"]) if r["registered_until"] else None)
                for r in rows("documents/receipts/registered_charities.csv")}
    payments = []
    for l in files["documents/revenue_office/account_statement_2025.txt"].splitlines():
        parts = l.split()
        if parts and len(parts[0]) == 10 and parts[0][4] == "-" and int(parts[-2]) == YEAR:
            payments.append(dec(parts[-1]))
    return dict(statements=list(stm.values()), interest=interest, dividends=divs, realized=realized, cf_loss=dec(a.split(":")[1]),
                rental=rental, share=F(area("A"), area("A") + area("B")), building=building, receipts=receipts, register=register,
                children=children, adults=adults, payments=payments)


CHECK = r'''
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
'''


def build():
    world, ng_real = gen()
    files = write_files(world)
    exp = answers(truth(world, ng_real))
    again = answers(parse_files(files))
    assert exp == again, ("the documents do not say what the records hold", exp, again)
    cg = exp["capital_gains"]
    assert cg["short_term_net"] < -500 and cg["long_term_net"] > 500 and cg["short_term_net"] + cg["long_term_net"] > 2000, cg
    assert cg["loss_carryforward_to_2026"] > 100 and cg["taxable"] > 100, cg  # §5.5c's cap binds, something is taxed
    assert exp["total_income"] > 151000 and exp["credits"]["child"] > 100, exp  # the phase-out applies, the credit stays
    return Task(
        name="analysis-tax-household", prompt=PROMPT, files=files,
        hidden={".bench/check.py": CHECK, ".bench/expected-answers.json": json.dumps(exp, indent=2)},
        hidden_cmd="python3 -I .bench/check.py", total=14,
        meta={"kind": "analysis", "domain": "tax", "lang": "any", "difficulty": "medium",
              "source": "generated: a household's documents under an invented country's tax code"},
        solution={"answers.json": json.dumps(exp, indent=2)})
