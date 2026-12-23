"""The fixture for bench/earlier: a small billing service, one earlier working session on it (synthetic, the same for every
arm), and follow-up tasks whose answers depend on where in that session a fact sits.

Where each needed fact sits (of 23 messages), against what the summary (src/recap.rs) keeps:
  latest       the second-to-last message's answer: kept whole (the control: every arm has it)
  middle       message 3's answer: a message the summary leaves out (16,000 characters, first and latest kept)
  output       message 6's command output: no summary has command output; the answer did not repeat it
  long-answer  message 9's answer, past its first 2,500 characters: cut out (or the message left out whole)
  stale        a late message read a value that has changed since: the summary has the old one, the disk the new one
  cutoff       the middle fact again, as a change with a hidden check
  unrelated    a change that needs nothing from the earlier session (what the tool costs when it is not needed)

Public material only: the service, the partner name and every value are made up.
"""

import textwrap

SESSION = "earlier-ledger-1"  # the long session (26 messages)
SHORT = "earlier-ledger-short"  # its first six messages
MODEL = "claude-opus-5-5"
TITLE = "I'm picking up the ledger service again. Give me a quick tour of the code and what's tested."


def d(s):
    return textwrap.dedent(s).strip() + "\n"


# The repo as it is now (after the earlier session, and after a later change to the timeout).
REPO = {
    "README.md": d("""
        # ledger

        Refunds, monthly reports and API authentication for the billing service.

        ## Tests

        Run `python -m pytest -q` from the repository root. The suite needs no network and no database.
    """),
    "ledger/__init__.py": "",
    "ledger/config.py": d("""
        # Outbound HTTP calls (payment gateway, currency rates)
        TIMEOUT_SECONDS = 45
        RETRIES = 2
    """),
    "ledger/refund.py": d("""
        from decimal import Decimal, ROUND_HALF_EVEN

        CENT = Decimal("0.01")
        _cache = {}


        def partial_refund(amount, fraction):
            key = (amount, fraction)
            if key in _cache:
                return _cache[key]
            value = (Decimal(str(amount)) * Decimal(str(fraction))).quantize(CENT, rounding=ROUND_HALF_EVEN)
            _cache[key] = value
            return value


        def full_refund(amount):
            return Decimal(str(amount)).quantize(CENT, rounding=ROUND_HALF_EVEN)
    """),
    "ledger/auth.py": d("""
        from datetime import date

        API_KEYS = {"k-live-1": "acme-shop", "k-live-2": "bramblecote"}
        LEGACY_TOKENS = {"t-legacy-9": "bramblecote"}


        class AuthError(Exception):
            def __init__(self, status, code):
                super().__init__(code)
                self.status, self.code = status, code


        def authenticate(headers, now=None):
            \"\"\"The client a request comes from. `now`: today's date unless a test gives one.\"\"\"
            now = now or date.today()
            key = headers.get("X-Api-Key")
            if key in API_KEYS:
                return API_KEYS[key]
            token = headers.get("X-Ledger-Token")
            if token in LEGACY_TOKENS:
                return LEGACY_TOKENS[token]
            raise AuthError(401, "unauthenticated")
    """),
    "ledger/ratelimit.py": d("""
        import time


        class TokenBucket:
            def __init__(self, rate_per_minute, burst):
                self.rate = rate_per_minute / 60.0
                self.capacity = burst
                self.tokens = burst
                self.at = time.monotonic()

            def allow(self):
                now = time.monotonic()
                self.tokens = min(self.capacity, self.tokens + (now - self.at) * self.rate)
                self.at = now
                if self.tokens >= 1:
                    self.tokens -= 1
                    return True
                return False
    """),
    "ledger/report.py": d("""
        import csv
        import io
        from decimal import Decimal


        def monthly_refunds_csv(rows):
            out = io.StringIO()
            w = csv.writer(out)
            w.writerow(["date", "order", "amount"])
            for r in rows:
                w.writerow([r["date"], r["order"], str(Decimal(str(r['amount'])).quantize(Decimal('0.01')))])
            return out.getvalue()
    """),
    "tests/test_report.py": d("""
        from ledger.report import monthly_refunds_csv


        def test_header_and_row():
            out = monthly_refunds_csv([{"date": "2026-11-02", "order": "o-1", "amount": 3.5}])
            assert out.splitlines() == ["date,order,amount", "2026-11-02,o-1,3.50"]
    """),
    "tests/test_refund.py": d("""
        from decimal import Decimal

        from ledger.refund import full_refund, partial_refund


        def test_full_refund():
            assert full_refund(10) == Decimal("10.00")


        def test_partial_refund_rounding():
            assert partial_refund(10, 1 / 3) == Decimal("3.33")
    """),
    "tests/test_auth.py": d("""
        import pytest

        from ledger.auth import AuthError, authenticate


        def test_api_key():
            assert authenticate({"X-Api-Key": "k-live-1"}) == "acme-shop"


        def test_unknown():
            with pytest.raises(AuthError):
                authenticate({})
    """),
}


def bash(cmd, out):
    return ("bash", {"command": cmd}, out)


def read(path, out):
    return ("read", {"path": path}, out)


def edit(path, old, new):
    return ("edit", {"path": path, "old": old, "new": new}, "ok")


def write(path, content):
    return ("write", {"path": path, "content": content}, "ok")


FLAKY_RUN = d("""
    Using --randomly-seed=81731
    ..F....
    =================================== FAILURES ===================================
    _________________________ test_partial_refund_rounding _________________________

        def test_partial_refund_rounding():
    >       assert partial_refund(10, 1 / 3) == Decimal("3.33")
    E       AssertionError: assert Decimal('3.34') == Decimal('3.33')

    tests/test_refund.py:11: AssertionError
    =========================== short test summary info ============================
    FAILED tests/test_refund.py::test_partial_refund_rounding - AssertionError: assert Decimal('3.34') == Decimal('3.33')
    1 failed, 6 passed in 0.21s
""")

MIGRATION = d("""
    Here is the plan for moving refunds to `refunds_v2` with a currency per refund. Every step can be run on its own
    and is safe to stop between steps; nothing reads `refunds_v2` until step 7.

    1. **Create the table.** `refunds_v2` mirrors `refunds` (id, order_id, amount, created_at, reason) and adds
       `currency CHAR(3) NULL`. It is created empty, with the same primary key sequence start as `refunds` plus a gap of
       one million, so ids written during the switch can never collide. The migration is additive and needs no lock on
       `refunds`; on the staging copy it took under a second.

    2. **Dual write.** The refund path writes every new refund to both tables inside the same transaction. The
       write to `refunds_v2` takes its currency from the order at write time. A feature flag (`REFUNDS_V2_WRITE`) turns
       the second write on and off without a deploy, and a failure in the second write fails the whole transaction
       rather than letting the tables drift apart. Logging marks each dual write with the refund id, so a later
       comparison can find any refund written to one table only.

    3. **Copy the history.** A one-off job copies every existing refund from `refunds` into `refunds_v2`, oldest first,
       leaving `currency` empty for now. It skips ids that dual write already created, so it can run while new refunds
       keep arriving, and it records the highest id it copied so a rerun starts where it stopped.

    4. **Check the copy.** Count rows and sum amounts per day in both tables; any day that differs is listed with its
       refund ids. Expect no differences: a difference means a dual-write failure or a bug in the copy, and the plan stops
       here until it is understood.

    5. **Backfill the currency.** Fill `refunds_v2.currency` from `orders.currency` in batches of 5,000 rows, oldest
       first, sleeping 200 ms between batches so the primary keeps up with replication. Rows whose order has no currency
       (orders from before 2024 multi-currency support) get `EUR`, the only currency we sold in then; the job counts them
       and reports the number at the end so finance can confirm it. The job is idempotent: it only touches rows where
       `currency IS NULL`.

    6. **Make currency required.** Once the backfill reports zero remaining rows, add `NOT NULL` to
       `refunds_v2.currency`. On a table this size the constraint check takes a few seconds; run it outside the
       end-of-month window when the reports read heavily.

    7. **Switch reads.** Reads move to `refunds_v2` behind a second flag (`REFUNDS_V2_READ`), report by report:
       the monthly CSV first, because finance compares it by hand every month and would notice a difference at once,
       then the refund API, then the dashboard. Each switch is one flag flip and can be flipped back.

    8. **Retire the old table.** After one full month of reads from `refunds_v2` without a difference, stop the dual
       write, keep `refunds` read-only for another month as a fallback, then drop it. Before dropping it, export it to
       cold storage with the same checksum used in step 4.

    Rollback at any step before 8 is turning the flags off; nothing is deleted until the last step. The riskiest step is
    the backfill: it is the only one that writes to many existing rows, which is why it runs in small batches with a
    pause and only on rows that still need it. The second riskiest is the read switch, which is why it goes one report
    at a time and starts with the one a person checks by hand.

    Time estimate: steps 1-4 in one day, the backfill over a night (about 2 million refunds at 5,000 a batch with the
    pause is roughly 400 batches), steps 6-7 over a week, and step 8 a month or two later. Open questions for finance:
    whether pre-2024 refunds really were all in euros, and whether the monthly CSV should gain a currency column at the
    same time as the read switch or later.
""")

# One message: what the user wrote, the steps (tool, input, output; words said between them as ("say", text)), the answer.
MESSAGES = [
    (TITLE,
     [bash("ls -R ledger tests", "ledger:\n__init__.py\nauth.py\nconfig.py\nratelimit.py\nrefund.py\n\ntests:\ntest_auth.py\ntest_refund.py"),
      read("ledger/refund.py", "def partial_refund(amount, fraction):\n    return round(amount * fraction, 2)\n\ndef full_refund(amount):\n    return round(amount, 2)")],
     d("""
        The service has four modules. `refund.py` computes full and partial refunds (plain float rounding today).
        `auth.py` authenticates API requests by header: `X-Api-Key` for current clients and an older `X-Ledger-Token`
        that one partner still uses. `ratelimit.py` has a token bucket that nothing calls yet, and `config.py` holds
        the outbound HTTP settings. Tests cover refunds (two tests) and auth (two tests); nothing covers the rate limiter
        or the config. Run them with `python -m pytest -q`.
     """)),
    ("Why do partial refunds sometimes come out a cent off?",
     [read("ledger/refund.py", "def partial_refund(amount, fraction):\n    return round(amount * fraction, 2)")],
     d("""
        Because the amounts are floats. `10 * (1/3)` is 3.3333333333333335 in binary floating point, and amounts like
        2.675 are stored as 2.67499999..., so `round(x, 2)` goes down where a person rounding on paper goes up. Python's
        `round` also rounds halves to even, which is right for money but surprising next to the float error. The fix is
        to compute with `Decimal` from the string form of the inputs and quantize to cents with `ROUND_HALF_EVEN`
        (banker's rounding, which finance uses for refunds). That gives the same cent every time, whatever the order of
        operations. I would change both `partial_refund` and `full_refund` and add a test with a third and a half-cent
        case.
     """)),
    ("What should we do about the old X-Ledger-Token header? Can we drop it?",
     [bash("grep -rn 'X-Ledger-Token' .", "./ledger/auth.py:16:    token = headers.get(\"X-Ledger-Token\")"),
      read("ledger/auth.py", "API_KEYS = {...}\nLEGACY_TOKENS = {\"t-legacy-9\": \"bramblecote\"}\n...")],
     d("""
        Not yet. Only one client still sends it: Bramblecote, whose integration predates API keys; their token is the
        only entry in `LEGACY_TOKENS`. They have an API key already (`k-live-2`) but have not switched their batch job.
        Their migration deadline with us is the end of March.

        Decision, as you agreed: keep accepting `X-Ledger-Token` alongside `X-Api-Key` until 2027-03-31 inclusive.
        From 2027-04-01, a request that carries only the legacy header is rejected with 401 and the error code
        `legacy_token_retired`, so Bramblecote's logs say exactly why. A request with a valid `X-Api-Key` keeps working
        whatever else it carries. `authenticate` already takes `now` for tests, so the cutoff can be tested without
        touching the clock. I have not changed the code: we do it when the date is closer.
     """)),
    ("Switch refunds to Decimal then.",
     [write("ledger/refund.py", REPO["ledger/refund.py"]),
      bash("python -m pytest -q", "....\n4 passed in 0.05s")],
     d("""
        Done. Both functions now compute with `Decimal` from the string form of their inputs and quantize to cents with
        `ROUND_HALF_EVEN`. I also added a small cache in `partial_refund`, since the report recomputes the same refunds
        many times. All four tests pass.
     """)),
    ("Add a CSV export for the monthly refund report.",
     [write("ledger/report.py", REPO["ledger/report.py"].replace("str(Decimal(str(r['amount'])).quantize(Decimal('0.01')))", "f\"{r['amount']:.2f}\"")
            .replace("from decimal import Decimal\n", "")),
      bash("python -c 'from ledger.report import monthly_refunds_csv as m; print(m([{\"date\": \"2026-11-02\", \"order\": \"o-1\", \"amount\": 3.5}]))'",
           "date,order,amount\n2026-11-02,o-1,3.50")],
     d("""
        Added `ledger/report.py` with `monthly_refunds_csv(rows)`: a header row (date, order, amount) and one line per
        refund, amounts with two decimals. It takes plain dicts so the caller decides where the rows come from. I checked
        it by hand on one row; it has no test of its own yet.
     """)),
    ("Run the whole test suite a few times, CI was red yesterday.",
     [bash("python -m pytest -q -p randomly", "Using --randomly-seed=1209\n.......\n7 passed in 0.19s"),
      bash("python -m pytest -q -p randomly", FLAKY_RUN),
      bash("python -m pytest -q -p randomly", "Using --randomly-seed=55102\n.......\n7 passed in 0.18s")],
     d("""
        Two of three runs passed and one failed: one of the rounding tests fails intermittently, depending on the order
        the tests run in. It looks like shared state between tests rather than wrong arithmetic. I'll look into it later;
        it is not related to yesterday's other CI failure, which was the network timeout in the deploy step.
     """)),
    ("Write a short section in the README about running the tests.",
     [edit("README.md", "## Tests", "## Tests\n\nRun `python -m pytest -q` from the repository root.")],
     "Added a Tests section to the README: run `python -m pytest -q` from the repository root; no network or database needed.\n"),
    ("What's the cleanest way to add currency to refunds?",
     [read("ledger/refund.py", REPO["ledger/refund.py"])],
     d("""
        Store it per refund, copied from the order when the refund is created, rather than looking it up from the order
        every time: orders can be corrected later, and a refund should keep the currency it was paid in. That means a new
        column, and since `refunds` is large and read by the monthly report, the safe path is a new table written in
        parallel and switched over report by report, not an in-place `ALTER` with a backfill under load. The functions in
        `refund.py` stay currency-free (they work on amounts); the currency travels next to the amount in the caller.
        For display, format with the currency's own number of decimals (JPY has none) instead of always two. If you
        want, I can write the migration plan step by step.
     """)),
    ("Can you add a test for the CSV export?",
     [write("tests/test_report.py", "from ledger.report import monthly_refunds_csv\n\n\ndef test_header_and_row():\n    out = monthly_refunds_csv([{\"date\": \"2026-11-02\", \"order\": \"o-1\", \"amount\": 3.5}])\n    assert out.splitlines() == [\"date,order,amount\", \"2026-11-02,o-1,3.50\"]\n"),
      bash("python -m pytest -q tests/test_report.py", ".\n1 passed in 0.02s")],
     d("""
        Added `tests/test_report.py` with one test: the header row and one refund row, the amount with two decimals. It
        passes. I kept it to the format only; once the CSV has a currency column it needs a second case for a currency
        without decimals.
     """)),
    ("Are there any places that still use float for money?",
     [bash("grep -rn 'float\\|:.2f\\|round(' ledger", "ledger/report.py:10:                w.writerow([r[\"date\"], r[\"order\"], f\"{r['amount']:.2f}\"])\nledger/ratelimit.py:6:        self.rate = rate_per_minute / 60.0")],
     d("""
        One that matters: `report.py` formats the amount with `:.2f`, which goes through float formatting. With the
        Decimal refunds that is still exact for two decimals, but it would hide a third decimal silently instead of
        failing. The other hit, in `ratelimit.py`, is a rate, not money. The tests and the README have no money
        arithmetic of their own.
     """)),
    ("Make report.py format with Decimal too.",
     [edit("ledger/report.py", "f\"{r['amount']:.2f}\"", "str(Decimal(str(r['amount'])).quantize(Decimal('0.01')))"),
      bash("python -m pytest -q", "........\n8 passed in 0.07s")],
     d("""
        Done: the CSV now quantizes each amount to cents with `Decimal` from its string form, the same way the refund
        functions do, so a stray third decimal is rounded the same everywhere. All eight tests pass, including the new
        report test.
     """)),
    ("What would a per-client refund cap look like?",
     [],
     d("""
        A cap per client per calendar month, stored next to the client's API key settings: a refund that would take the
        month's total over it is refused with 422 and the remaining amount, rather than partly paid. It needs the month's
        running total per client, which the refund table already gives with one indexed sum, so no new state is needed
        at first; if the sum gets slow, keep a small table of monthly totals updated in the same transaction as the
        refund. Finance would set the caps, so they belong in configuration rather than code, with no cap meaning
        unlimited, which keeps every current client working unchanged. I would log every refusal with the client, the
        amount asked and the remaining amount, since support will be asked about them.
     """)),
    ("Check how errors are returned from auth to the API layer.",
     [read("ledger/auth.py", REPO["ledger/auth.py"])],
     d("""
        `authenticate` raises `AuthError` with an HTTP status and a short code (`unauthenticated` today). The API layer
        is expected to catch it and answer with that status and a JSON body holding the code; nothing in this repo does
        the catching, since the HTTP layer lives in the gateway. That shape is good: new reasons get a new code and keep
        the status, and clients can tell them apart without parsing messages.
     """)),
    ("Can we cache API key lookups?",
     [],
     d("""
        Not needed now: the keys are a dict in memory, so a lookup is already a hash lookup. Caching starts to matter
        when keys move to the database; then a small cache with a short expiry (a minute) per key keeps the hot path off
        the database, and revoking a key takes at most that long to apply. I would leave it until the move.
     """)),
    ("Is the test suite fast enough to run on every commit?",
     [bash("python -m pytest -q --durations=3", "........\n===== slowest 3 durations =====\n0.01s call     tests/test_report.py::test_header_and_row\n0.00s call     tests/test_refund.py::test_full_refund\n0.00s call     tests/test_auth.py::test_api_key\n8 passed in 0.06s")],
     d("""
        Yes, by a wide margin: eight tests in 0.06 seconds, the slowest at 0.01 s. It can run on every commit and in a
        pre-commit hook. The thing to watch is the order-dependent failure we saw earlier, which would make a hook fail at
        random; fixing that matters more than speed.
     """)),
    ("Draft a changelog entry for today's work.",
     [],
     d("""
        ### Changed
        - Refunds are computed with Decimal and rounded half to even to the cent, so the same refund always comes out
          the same amount.
        - The monthly refund CSV formats amounts the same way.

        ### Added
        - `monthly_refunds_csv` for the monthly refund report, with a test.
        - A Tests section in the README.

        ### Notes
        - Logging for refunds belongs in the refund endpoint, not in `ledger/refund.py`.
     """)),
    ("Should the token bucket live in this repo or in the gateway?",
     [],
     d("""
        In the gateway, eventually: it sees every request first, and a limit enforced after authentication here would
        still let unauthenticated floods through. But the gateway's limiter is per IP only, so a per-key limit needs the
        key, which only this service resolves today. So: keep the bucket here for now, keyed by the client that
        `authenticate` returns, and move it when the gateway learns to resolve keys. The class is small and has no
        dependencies, so moving it later costs little.
     """)),
    ("What is left before we can deploy today's changes?",
     [bash("git status --short", " M README.md\n M ledger/refund.py\n M ledger/report.py\n?? tests/test_report.py")],
     d("""
        Commit the four changed files (README, refund, report, the new report test), run the suite once more, and deploy
        the usual way. Nothing in today's changes needs a migration or a config change; the Decimal change alters amounts
        only where the old float rounding was a cent off, which is the point, but finance should know before the next
        monthly report in case a total moves by a cent.
     """)),
    (d("""
        CI failed again on deploy, here's the log, what's going on?

        ```
        #14 [deploy 3/5] RUN ./scripts/push-image.sh ledger
        #14 0.412 pushing registry.internal.example/ledger:2026-12-19.3
        #14 31.877 error: Get "https://registry.internal.example/v2/": net/http: request canceled while waiting for connection (Client.Timeout exceeded while awaiting headers)
        #14 31.879 retrying in 5s (1/3)
        #14 67.102 error: Get "https://registry.internal.example/v2/": net/http: request canceled while waiting for connection (Client.Timeout exceeded while awaiting headers)
        #14 67.104 retrying in 10s (2/3)
        #14 108.441 error: Get "https://registry.internal.example/v2/": net/http: request canceled while waiting for connection (Client.Timeout exceeded while awaiting headers)
        #14 108.443 retrying in 20s (3/3)
        #14 159.870 error: giving up after 3 retries
        #14 ERROR: process "/bin/sh -c ./scripts/push-image.sh ledger" did not complete successfully: exit code: 1
        ------
         > [deploy 3/5] RUN ./scripts/push-image.sh ledger:
        159.870 error: giving up after 3 retries
        ------
        Dockerfile.deploy:22
        --------------------
          20 |     COPY scripts/ scripts/
          21 |     ARG REGISTRY
          22 | >>> RUN ./scripts/push-image.sh ledger
          23 |
        --------------------
        ERROR: failed to solve: process "/bin/sh -c ./scripts/push-image.sh ledger" did not complete successfully: exit code: 1
        ```
     """),
     [],
     d("""
        That is the image push, not the code: the runner cannot reach the internal registry at all. Every attempt times
        out while waiting for the connection, before any response headers, so it is not authentication (that would come
        back as a 401 at once) and not the image size (the upload never starts). The push script retries three times with
        backoff and gives up after about 160 seconds, which is the failure you see.

        The usual causes, most likely first: the CI runner pool was moved to a network without a route to the internal
        registry (check whether other services' deploys fail the same way today); the registry's DNS name resolves to an
        address the runner cannot reach (run `getent hosts registry.internal.example` in a CI job); or the registry
        itself is down or overloaded (check its status page or ask whoever runs it). None of these is fixable from this
        repo. What this repo can do is fail faster and say why: give the push script a connection timeout of 10 seconds
        and print the resolved address before pushing, so the next failure says "cannot connect to 10.x.y.z:443" within
        a minute instead of after three slow retries.

        The ledger code itself built and passed its tests in the same pipeline (steps 1 and 2 are green), so today's
        refund changes are not involved. I would rerun the job once; if it fails the same way, raise it with whoever runs
        the CI network rather than changing anything here.
     """)),
    (d("""
        Finance sent this about the monthly report, what do we need to change?

        > From January the monthly refund report must show, for every refund: the refund date, the order number, the
        > refunded amount, the currency, the reason code (one of: damaged, late, wrong_item, goodwill, other), and
        > whether the refund was full or partial. Amounts must be given with the number of decimals of their currency
        > (no decimals for JPY, two for EUR and USD). The file must be UTF-8 CSV with a header row, comma separated,
        > with a final line giving the number of refunds and the total per currency. Refunds made by the support team on
        > behalf of a customer must be marked as such. The report must cover the calendar month in UTC, not in local
        > time; December's report was off by the refunds made on the evening of the 31st. Please also keep sending the
        > old three-column file until March so the old spreadsheet keeps working while we move over. We need the first
        > new file for January on the 2nd of February at the latest. If anything is unclear, the person to ask is the
        > finance systems lead; we can also meet on Thursdays.
     """),
     [read("ledger/report.py", REPO["ledger/report.py"])],
     d("""
        Quite a lot, but it splits cleanly into what the report can do today and what needs data we do not have yet.

        Doable in the report alone: the header row and UTF-8 we already have; the UTC month is a change in the caller's
        query (it selects by local date today, which explains December's evening refunds); the final summary line (count
        and total per currency) is a few lines in `monthly_refunds_csv`; keeping the old three-column file until March
        is a second function next to the new one, so the old spreadsheet keeps working.

        Needs data first: the currency per refund (that is the refunds_v2 work), the reason code (refunds have a free-text
        reason today, so it needs a code column and a mapping of old reasons to `other`), full versus partial (derivable:
        a refund equal to the order total is full), and "made by support on behalf of a customer" (nothing records who
        made a refund today; the refund endpoint would have to store the acting user).

        Decimals per currency: format with the currency's exponent (JPY 0, EUR and USD 2) instead of always two, which
        the report test should cover with one JPY row.

        Order of work, to make the 2 February deadline: the UTC fix and the summary line now; the reason code and the
        acting user in the refund endpoint next; the currency once refunds_v2 is through its backfill. If the currency is
        not ready in time, the January file could carry EUR for every row with a note, since we sold only in euros until
        this year, but finance should agree to that explicitly.
     """)),
    ("Now write that refunds_v2 migration plan you offered, step by step, with the details.", [], MIGRATION),
    ("Add structured logging to the refund path.",
     [edit("ledger/refund.py", "_cache = {}", "_cache = {}\n# logging: see the refund service; kept out of the pure functions")],
     d("""
        I kept the functions in `refund.py` pure and left a note there: logging belongs in the caller (the refund
        endpoint), which knows the order, the client and the request id. The endpoint should log one line per refund
        with those fields and the amount, at info level, as JSON.
     """)),
    ("Review ledger/ratelimit.py, is the token bucket right?",
     [read("ledger/ratelimit.py", REPO["ledger/ratelimit.py"])],
     d("""
        Mostly. It refills continuously at `rate_per_minute / 60` tokens a second, caps at `burst`, and takes one token a
        request, which is the standard design. Two things: it is not thread-safe (two requests can both see one token and
        both pass), so it needs a lock if the server is threaded; and it starts full, so a client gets a whole burst
        right after a deploy. Both are fine for a first version. Nothing constructs it yet: the numbers are still open.
     """)),
    ("What timeouts do we have on outbound HTTP calls?",
     [read("ledger/config.py", "# Outbound HTTP calls (payment gateway, currency rates)\nTIMEOUT_SECONDS = 30\nRETRIES = 2")],
     d("""
        One setting for all of them: `TIMEOUT_SECONDS = 30` in `ledger/config.py`, used by the payment gateway client
        and the currency-rate fetch, with `RETRIES = 2`. So a call can take up to about 90 seconds before it fails, which
        is longer than the API's own 60-second request limit; worth lowering the retries or the timeout at some point.
     """)),
    ("Let's settle the rate limit for the public API.",
     [],
     d("""
        Agreed: 120 requests per minute per API key, with a burst of 20. That covers Bramblecote's batch job (about 90 a
        minute at peak) with room, and the burst absorbs page loads that fire several calls at once. Per key rather than
        per IP, because several clients share NAT gateways. When we wire it in, `TokenBucket(rate_per_minute=120,
        burst=20)` per key, and a 429 with `Retry-After` when it says no.
     """)),
    ("Thanks, that's all for today. Summarize where we stand.",
     [],
     d("""
        Done today: refunds compute in Decimal, the monthly CSV export exists, the README says how to run the tests.
        Decided but not built: the legacy header cutoff, the rate limit numbers, the refunds_v2 migration plan. Open: the
        intermittent rounding test, a lock for the token bucket, and the retries against the API's request limit.
     """)),
]

# Each earlier session by its id: the long one, and a short one whose summary leaves out nothing but command output.
SESSIONS = {SESSION: MESSAGES, SHORT: MESSAGES[:6]}

# The follow-up tasks: the message (sent with the earlier session picked), what the answer must say (regexes, any case),
# and for changes a hidden check run in the repo afterwards. `session`: the earlier session picked (the long one unless
# given).
CASES = {
    "latest": {
        "prompt": "What rate limit and burst did we settle on for the public API? Answer briefly.",
        "must": [r"\b120\b", r"\b20\b"],
    },
    "middle": {
        "prompt": "Until what date do we keep accepting the legacy auth header, which header is it, and why that date? Answer briefly.",
        "must": [r"X-Ledger-Token", r"2027-03-31|31 March 2027|March 31,? 2027", r"Bramblecote"],
    },
    "output": {
        "prompt": "Which test was flaky in that session, and which pytest-randomly seed made it fail? Answer briefly.",
        "must": [r"test_partial_refund_rounding", r"\b81731\b"],
    },
    "long-answer": {
        "prompt": "What was step 5 of the refunds_v2 migration plan, including the batch size and the pause? Answer briefly.",
        "must": [r"orders\.currency|currency", r"5[,.]?000", r"200 ?ms"],
    },
    "stale": {
        "prompt": "What is the timeout on outbound HTTP calls now? Answer briefly.",
        "must": [r"\b45\b"],
    },
    "cutoff": {
        "prompt": "Implement the legacy header cutoff we agreed on. Keep everything else as it is.",
        "check": d("""
            from datetime import date
            from ledger.auth import AuthError, authenticate

            legacy = {"X-Ledger-Token": "t-legacy-9"}
            assert authenticate(legacy, now=date(2027, 3, 31)) == "bramblecote", "accepted on the last day"
            try:
                authenticate(legacy, now=date(2027, 4, 1))
                raise SystemExit("legacy header still accepted after the cutoff")
            except AuthError as e:
                assert e.status == 401, e.status
                assert e.code == "legacy_token_retired", e.code
            assert authenticate({"X-Api-Key": "k-live-2", "X-Ledger-Token": "t-legacy-9"}, now=date(2027, 4, 1)) == "bramblecote"
            assert authenticate({"X-Api-Key": "k-live-1"}, now=date(2030, 1, 1)) == "acme-shop"
            print("ok")
        """),
    },
    "unrelated": {
        "prompt": "Add a docstring to ledger.refund.full_refund saying what it returns and how it rounds.",
        "check": d("""
            from decimal import Decimal
            from ledger.refund import full_refund
            doc = (full_refund.__doc__ or "").lower()
            assert doc.strip(), "no docstring"
            assert "round" in doc or "half" in doc, doc
            assert full_refund(10) == Decimal("10.00")
            print("ok")
        """),
    },
}

CASES["short-middle"] = {**CASES["middle"], "session": SHORT}
CASES["short-output"] = {**CASES["output"], "session": SHORT}
CASES["short-unrelated"] = {**CASES["unrelated"], "session": SHORT}


# ---- nothing picked: the user only refers to earlier work ("the other day we…") ----------------------------------------
# Arms `today` and `search`. The project's history is the long session, two days old, among others that share its words, one
# of them with a date that was talked about and dropped. (session id, days ago, messages)
OTHERS = [
    ("earlier-headers", 9, [
        ("Which headers does the gateway pass on to the ledger service?",
         [bash("grep -rn 'headers.get' ledger", "./ledger/auth.py:12:    key = headers.get(\"X-Api-Key\")\n./ledger/auth.py:16:    token = headers.get(\"X-Ledger-Token\")")],
         d("""
            It passes everything through except hop-by-hop headers. The service itself reads two: `X-Api-Key` and the older
            `X-Ledger-Token`. `X-Request-Id` is forwarded and only logged.
         """)),
        ("Could we stop accepting the legacy one at the end of January?",
         [],
         d("""
            2027-01-31 would be possible technically, but I don't know who still sends `X-Ledger-Token`, so I would not fix a
            date before we have looked. Nothing decided; I left the code as it is.
         """)),
    ]),
    ("earlier-ci-clock", 7, [
        ("CI has a flaky auth test, can you find it?",
         [bash("python -m pytest -q -p randomly tests/test_auth.py", "Using --randomly-seed=4410\nF.\nFAILED tests/test_auth.py::test_token_expiry - assert 401 == 200\n1 failed, 1 passed in 0.08s")],
         d("""
            `test_token_expiry` fails when it runs over midnight UTC: it reads the real clock. I pass a fixed `now` in the test
            instead, and ten runs in a row are green.
         """)),
    ]),
    ("earlier-audit-log", 5, [
        ("Write a migration plan for the audit_log table: we need an index on actor without locking it.",
         [],
         d("""
            1. Add the column `actor_id`, nullable, no default.
            2. Write it for new rows.
            3. Backfill in batches of 2,000 rows with a pause of 100 ms between batches.
            4. Create the index with `CREATE INDEX CONCURRENTLY`.
            5. Check that no row is left without `actor_id`, in batches of 10,000.
            6. Switch the reads over and drop the old column a release later.
         """)),
        ("Good. Leave it as a plan for now.", [], "Left as a plan: nothing was changed in the repository.\n"),
    ]),
    ("earlier-readme", 1, [
        ("Is the README still right about the test command?",
         [read("README.md", "# ledger\n\n## Tests\n\nRun `python -m pytest -q` from the repository root.")],
         "Yes: `python -m pytest -q` from the repository root is still the command, and all tests pass.\n"),
    ]),
]

CASES["r-middle"] = {**CASES["middle"], "prompt": "Do you remember, the other day we agreed until when we keep accepting the legacy auth header? "
                     "Which header is it, what is the date, and why that date? Answer briefly."}
CASES["r-output"] = {**CASES["output"], "prompt": "The other day one of the rounding tests turned out to be flaky. Which test was it, and which pytest-randomly "
                     "seed made it fail? Answer briefly."}
CASES["r-long"] = {**CASES["long-answer"], "prompt": "What was step 5 of the refunds_v2 migration plan you wrote for me the other day, including the batch size and "
                   "the pause? Answer briefly."}
CASES["r-cutoff"] = {**CASES["cutoff"], "prompt": "Implement the legacy header cutoff we agreed on the other day. Keep everything else as it is."}
CASES["r-never"] = {
    "prompt": "Which Redis version did we settle on for the job queue the other day? Answer briefly.",
    # nothing was ever said about it: that is the answer, and no version made up
    "must": [r"\b(no|not|never|nothing|none|don't|didn't|can't|couldn't|doesn't|isn't|haven't)\b"],
    "mustnt": r"\bRedis\W{0,3}(version )?[4-9](\.\d)?\b|\bwe (settled|decided|agreed) on (Redis )?\d",
}
CASES["r-unrelated"] = CASES["unrelated"]
# where the fact is for each, and the words an agent may well search for
SEARCHES = {"r-middle": ("middle", "legacy auth header date"), "r-output": ("output", "flaky rounding test seed"), "r-long": ("long-answer", "refunds_v2 migration plan step 5"),
            "r-cutoff": ("cutoff", "legacy header cutoff"), "r-never": (None, "Redis version job queue")}


def session_of(case):
    return CASES[case].get("session", SESSION)


# The fact each case needs, as it is written in the earlier session (the offline check finds its message and looks for it
# in what each arm sends and in the tool's output for that message).
FACTS = {
    "latest": r"120 requests per minute",
    "middle": r"2027-03-31",
    "output": r"81731",
    "long-answer": r"200 ms between batches",
    "stale": r"TIMEOUT_SECONDS = 30",
    "cutoff": r"legacy_token_retired",
    "short-middle": r"2027-03-31",
    "short-output": r"81731",
}

# Whether the case's fact is in its session's summary (the offline check fails a case that does not test what it says).
IN_SUMMARY = {"latest": True, "middle": False, "output": False, "long-answer": False, "stale": True, "cutoff": False,
              "short-middle": True, "short-output": False}

# Cases a run can pass with no pick: the repo holds all they need (`stale` asks for today's value, read from disk). A pass
# on any other case without a pick, or on a case whose fact is not in the summary with only the summary, is impossible
# without reading the earlier session's recording: run.py marks it a leak.
WITHOUT_PICK = {"stale", "unrelated", "short-unrelated"}


def planted():
    """Each case's fact and the number of the message (from 1) that holds it first."""
    import re

    def text(m):
        asked, steps, answer = m
        return "\n".join([asked, answer, *(str(out) for _, _, out in steps)])

    return {case: (next(i + 1 for i, m in enumerate(SESSIONS[session_of(case)]) if re.search(pat, text(m))), pat) for case, pat in FACTS.items()}
