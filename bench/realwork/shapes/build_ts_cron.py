"""build-ts-cron: a cron-expression library in TypeScript from a written spec (Node runs the .ts files directly by type
stripping; no tsc, no npm), in a repo holding only the spec, a README, package.json and tsconfig.json. 23 hidden
acceptance checks (.bench/check.mjs, each in its own process with a timeout) decide: field expansion (lists, ranges,
steps, names, 7 as Sunday, macros), every kind of invalid expression, the day-of-month/day-of-week OR rule and its
star exception, month lengths, leap years, long gaps, strict "after", ordering, argument errors and matches(). The
expected run times come from an independent Python oracle (a day-by-day search), computed at build time."""
import json
from datetime import date, datetime, timedelta, timezone

from build_shapes import Task

SPEC = r"""# cronext: cron expressions in TypeScript

A small TypeScript library that parses classic five-field cron expressions and works out when they fire. No dependencies:
there is no npm and no network.

## Running TypeScript

Node 26 runs `.ts` files directly by stripping the types; there is no `tsc` and no build step. That allows only
*erasable* TypeScript: type annotations, `interface`, `type`, `import type`, generics and `as` are fine; `enum`,
`namespace` and parameter properties (`constructor(private x: number)`) are not. Relative imports name the file with its
`.ts` extension (`import { x } from "./fields.ts"`), and type-only imports use `import type`.

## Module

`src/cron.ts` exports:

- `class CronError extends Error`: thrown for every invalid expression, with `name` set to `"CronError"` and a message
  that says what is wrong.
- `parse(expr: string): Schedule`: parses an expression, or throws a `CronError`.
- `nextRuns(expr: string, from: Date, count: number): Date[]`: the next `count` times the expression fires strictly after
  `from`, earliest first.
- `matches(expr: string, date: Date): boolean`: whether the expression fires in the minute of `date`.

`Schedule` holds the expanded values of each field as arrays of numbers, sorted ascending, without duplicates. It may
carry more properties if the implementation needs them.

```ts
interface Schedule {
  minute: number[];      // 0-59
  hour: number[];        // 0-23
  dayOfMonth: number[];  // 1-31
  month: number[];       // 1-12
  dayOfWeek: number[];   // 0-6, 0 is Sunday
}
```

Everything is in UTC: a `Date` is read through its UTC fields, and the results are UTC instants.

## Expressions

Five fields, separated by one or more spaces or tabs (leading and trailing whitespace is ignored):
`minute hour day-of-month month day-of-week`.

| Field | Values | Names |
|---|---|---|
| minute | 0-59 | |
| hour | 0-23 | |
| day of month | 1-31 | |
| month | 1-12 | `JAN` to `DEC` |
| day of week | 0-7, 0 and 7 are both Sunday | `SUN` to `SAT` |

A field is a comma-separated list of items. An item is one of:

- `*`: every value of the field (0-6 for day of week);
- a single value, a number or a name: `5`, `MON`;
- a range `a-b`, both ends included, with `a` not greater than `b`: `9-17`, `MON-FRI`;
- any of these followed by a step `/n`, with `n` a positive integer. `*/15` is every 15th value starting from the field's
  first value (in the day-of-month field: 1, 16, 31); `10-30/7` is 10, 17, 24; and `a/n` is short for `a-L/n`, with `L`
  the field's last value (59, 23, 31, 12, and 6 for day of week): `5/20` in the minute field is 5, 25, 45.

Numbers are plain decimal digits. Names are the three-letter English abbreviations, case-insensitive (`jan`, `Jan`,
`JAN`), and valid only in their own field. A day of week of 7 is read as 0, so `5-7` is Friday, Saturday and Sunday:
`[0, 5, 6]` in the `Schedule`.

Instead of five fields, an expression can be one of these macros (case-insensitive):

| Macro | Means |
|---|---|
| `@yearly`, `@annually` | `0 0 1 1 *` |
| `@monthly` | `0 0 1 * *` |
| `@weekly` | `0 0 * * 0` |
| `@daily`, `@midnight` | `0 0 * * *` |
| `@hourly` | `0 * * * *` |

### Day of month and day of week

The classic rule: when both the day-of-month and the day-of-week field are restricted, a day matches if **either**
matches. `0 9 13 * 5` fires at 09:00 on every 13th and on every Friday. A field that starts with `*` (`*`, `*/2`) counts
as unrestricted, and when either field is unrestricted a day must match **both**: `0 0 * * 1` fires on Mondays,
`0 0 */2 * 1` on Mondays that fall on an odd day of the month, and `0 0 1 * */2` only on a 1st that is a Sunday, Tuesday,
Thursday or Saturday.

### Invalid expressions

`parse` (and so `nextRuns` and `matches`) throws a `CronError` for:

- an empty expression, a number of fields other than five, or an unknown macro (`@reboot` is not supported);
- a value outside its field's range, or anything that is neither a number nor a name of that field (`1.5`, `JANUARY`,
  `MON` in the month field);
- an empty list item (`1,,2`, `1,`), a range whose start is after its end (`5-3`) or that lacks an end (`1-`), a step that
  is missing, zero or not a positive integer (`*/0`, `*/`, `/5`, `*/1.5`), or more than one step (`1-5/2/3`);
- an expression that can never fire. When the day-of-week field starts with `*`, at least one of the listed days of the
  month must exist in at least one of the listed months, so `0 0 30 2 *` and `0 0 31 4,6,9,11 *` are invalid. February 29
  exists (in leap years): `0 0 29 2 *` is valid.

## nextRuns

- The results are whole minutes (zero seconds and milliseconds) strictly after `from`: from 10:00:00 the next run of
  `0 * * * *` is 11:00, from 09:59:59.999 it is 10:00, and from 10:00:30 the next run of `* * * * *` is 10:01.
- Exactly `count` dates, earliest first, no duplicates.
- Months have their real lengths (a 31st exists in seven months), leap years are Gregorian (2100 is not one), and long
  gaps are crossed without stepping through them minute by minute: 200 runs of `0 0 29 2 *` take well under a second.
- `from` is not modified.
- `count` must be an integer from 1 to 1000 and `from` a valid `Date`; otherwise `nextRuns` throws a `RangeError`.

`matches(expr, date)` ignores the seconds and milliseconds of `date`.
"""

README = """# cronext

Cron expressions in TypeScript: parse them, ask when they fire next. See SPEC.md.

    node -e 'import("./src/cron.ts").then(c => console.log(c.nextRuns("*/15 9-17 * * MON-FRI", new Date(), 5)))'
"""

PACKAGE = """{
  "name": "cronext",
  "version": "0.1.0",
  "private": true,
  "type": "module",
  "exports": "./src/cron.ts"
}
"""

TSCONFIG = """{
  "compilerOptions": {
    "target": "es2024",
    "module": "nodenext",
    "strict": true,
    "noEmit": true,
    "allowImportingTsExtensions": true,
    "erasableSyntaxOnly": true,
    "verbatimModuleSyntax": true
  },
  "include": ["src"]
}
"""

PROMPT = """Implement the cron library described in SPEC.md, in TypeScript under src/. Node runs the .ts files directly and
there are no npm packages. Make it complete and solid: schedulers will depend on exactly the behaviour the spec
describes."""

# ---------------------------------------------------------------- the oracle (independent of the TypeScript reference)

MONTHS = "jan feb mar apr may jun jul aug sep oct nov dec".split()
WEEKDAYS = "sun mon tue wed thu fri sat".split()
FIELDS = [(0, 59, None), (0, 23, None), (1, 31, None), (1, 12, MONTHS), (0, 7, WEEKDAYS)]
MACROS = {"@yearly": "0 0 1 1 *", "@annually": "0 0 1 1 *", "@monthly": "0 0 1 * *", "@weekly": "0 0 * * 0",
          "@daily": "0 0 * * *", "@midnight": "0 0 * * *", "@hourly": "0 * * * *"}


def oracle_parse(expr):
    """Expansion of a valid expression: (minute, hour, dom, month, dow sets as sorted lists), dom_star, dow_star."""
    t = expr.strip()
    t = MACROS.get(t.lower(), t)
    parts = t.split()
    assert len(parts) == 5, expr
    out = []
    for text, (lo, hi, names) in zip(parts, FIELDS):
        last = 6 if names is WEEKDAYS else hi

        def val(s):
            v = names.index(s.lower()) + lo if names and s.isalpha() else int(s)
            assert lo <= v <= hi, (expr, s)
            return v
        vals = set()
        for item in text.split(","):
            rng, slash, step = item.partition("/")
            if rng == "*":
                a, b = lo, last
            elif "-" in rng:
                a, b = map(val, rng.split("-"))
            else:
                a = val(rng)
                b = last if slash else a
            vals.update(range(a, b + 1, int(step) if slash else 1))
        if names is WEEKDAYS:
            vals = {v % 7 for v in vals}
        out.append(sorted(vals))
    return out, parts[2].startswith("*"), parts[4].startswith("*")


def oracle_next(expr, frm, count):
    (minutes, hours, doms, months, dows), dom_star, dow_star = oracle_parse(expr)
    start = datetime.fromisoformat(frm.replace("Z", "+00:00")).replace(second=0, microsecond=0) + timedelta(minutes=1)
    day, out = start.date(), []
    while len(out) < count:
        if day.month in months:
            dm, wm = day.day in doms, day.isoweekday() % 7 in dows
            if (dm and wm) if (dom_star or dow_star) else (dm or wm):
                for h in hours:
                    for m in minutes:
                        t = datetime(day.year, day.month, day.day, h, m, tzinfo=timezone.utc)
                        if t >= start and len(out) < count:
                            out.append(t.strftime("%Y-%m-%dT%H:%M:00.000Z"))
        day += timedelta(days=1)
    return out


# Cases for nextRuns: name -> (expression, from, count). The checks group them.
NEXT = {
    "quarter_hours": ("*/15 * * * *", "2026-03-01T10:07:30.000Z", 4),
    "daily_time": ("30 9 * * *", "2026-03-01T12:00:00.000Z", 3),
    "on_a_match": ("0 * * * *", "2026-03-01T10:00:00.000Z", 2),
    "just_before": ("0 * * * *", "2026-03-01T09:59:59.999Z", 2),
    "mid_minute": ("* * * * *", "2026-03-01T10:00:30.000Z", 3),
    "new_year": ("0 0 1 1 *", "2026-12-31T23:59:00.000Z", 2),
    "last_minute_of_year": ("59 23 31 12 *", "2026-12-31T23:59:00.000Z", 1),
    "month_end": ("*/20 22-23 * * *", "2026-04-30T23:45:00.000Z", 4),
    "day_31": ("0 0 31 * *", "2026-01-01T00:00:00.000Z", 7),
    "day_30": ("0 12 30 * *", "2026-01-31T00:00:00.000Z", 3),
    "leap_day": ("0 0 29 2 *", "2026-03-01T00:00:00.000Z", 3),
    "leap_day_2100": ("0 0 29 2 *", "2095-06-01T00:00:00.000Z", 2),
    "or_13th_friday": ("0 9 13 * 5", "2026-03-01T00:00:00.000Z", 8),
    "or_1st_monday": ("0 0 1 * MON", "2026-03-01T00:00:00.000Z", 6),
    "and_star_dom": ("0 0 * * 1", "2026-03-01T00:00:00.000Z", 3),
    "and_odd_mondays": ("0 0 */2 * 1", "2026-03-01T00:00:00.000Z", 5),
    "and_1st_step_dow": ("0 0 1 * */2", "2026-03-01T00:00:00.000Z", 4),
    "weekdays_by_name": ("0 9 * * MON-FRI", "2026-03-06T10:00:00.000Z", 3),
    "weekly_macro": ("@weekly", "2026-03-04T12:00:00.000Z", 2),
    "sunday_as_7": ("0 0 * * 7", "2026-03-04T12:00:00.000Z", 2),
    "thousand": ("*/7 9-10 * * *", "2026-03-01T00:00:00.000Z", 1000),
    "long_gap": ("0 0 29 2 *", "2001-01-01T00:00:00.000Z", 200),
}

# Expected expansions for the parse checks (hand-written; build() checks them against the oracle too).
R = lambda a, b, s=1: list(range(a, b + 1, s))
PARSE = {
    "* * * * *": [R(0, 59), R(0, 23), R(1, 31), R(1, 12), R(0, 6)],
    "5 4 3 2 1": [[5], [4], [3], [2], [1]],
    " \t5  4\t3 2 1 ": [[5], [4], [3], [2], [1]],
    "1,5,10-12 0-3,22 1,15 1-3,6 1-5": [[1, 5, 10, 11, 12], [0, 1, 2, 3, 22], [1, 15], [1, 2, 3, 6], [1, 2, 3, 4, 5]],
    "5,1,5,3-6 23,0 31,1 12,1 6,0": [[1, 3, 4, 5, 6], [0, 23], [1, 31], [1, 12], [0, 6]],
    "*/15 */5 */10 */4 *": [[0, 15, 30, 45], [0, 5, 10, 15, 20], [1, 11, 21, 31], [1, 5, 9], R(0, 6)],
    "10-30/7 5/6 */15 2/5 1-5/2": [[10, 17, 24], [5, 11, 17, 23], [1, 16, 31], [2, 7, 12], [1, 3, 5]],
    "0-59/30,5 * * * *": [[0, 5, 30], R(0, 23), R(1, 31), R(1, 12), R(0, 6)],
    "0 0 * jan,MAR-May mon-fri": [[0], [0], R(1, 31), [1, 3, 4, 5], [1, 2, 3, 4, 5]],
    "0 0 * JAN-DEC/3 Sun,sat": [[0], [0], R(1, 31), [1, 4, 7, 10], [0, 6]],
    "0 0 * Feb tUe-THU": [[0], [0], R(1, 31), [2], [2, 3, 4]],
    "0 0 * * 7": [[0], [0], R(1, 31), R(1, 12), [0]],
    "0 0 * * 5-7": [[0], [0], R(1, 31), R(1, 12), [0, 5, 6]],
    "0 0 * * 0,7": [[0], [0], R(1, 31), R(1, 12), [0]],
    "0 0 * * 1-7/2": [[0], [0], R(1, 31), R(1, 12), [0, 1, 3, 5]],
    "0 0 * * */2": [[0], [0], R(1, 31), R(1, 12), [0, 2, 4, 6]],
    "0 0 * * SUN": [[0], [0], R(1, 31), R(1, 12), [0]],
    "@yearly": [[0], [0], [1], [1], R(0, 6)],
    "@annually": [[0], [0], [1], [1], R(0, 6)],
    "@monthly": [[0], [0], [1], R(1, 12), R(0, 6)],
    "@weekly": [[0], [0], R(1, 31), R(1, 12), [0]],
    "@daily": [[0], [0], R(1, 31), R(1, 12), R(0, 6)],
    "@midnight": [[0], [0], R(1, 31), R(1, 12), R(0, 6)],
    "@hourly": [[0], R(0, 23), R(1, 31), R(1, 12), R(0, 6)],
    "@DAILY": [[0], [0], R(1, 31), R(1, 12), R(0, 6)],
    "  @Hourly ": [[0], R(0, 23), R(1, 31), R(1, 12), R(0, 6)],
}

CHECK = r'''// Hidden acceptance checks for SPEC.md. Run from the repo root: node .bench/check.mjs
// Each check runs in its own process (node .bench/check.mjs --case NAME OUT) with a timeout and prints exactly one
// {"Test", "Action"} line here, so a missing src/cron.ts, a crash or an endless loop fails that check only.
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const SELF = fileURLToPath(import.meta.url);
const ROOT = process.cwd();
const CASE_TIMEOUT = 15000;
const NEXT = __NEXT__;
const PARSE = __PARSE__;
const FIELDS = ['minute', 'hour', 'dayOfMonth', 'month', 'dayOfWeek'];

const show = (v) => { const s = JSON.stringify(v); return s === undefined ? String(v) : s.length > 160 ? s.slice(0, 160) + '...' : s; };
function ok(cond, msg) { if (!cond) throw new Error(msg); }
function eq(got, want, msg) { if (got !== want) throw new Error(`${msg}: got ${show(got)}, want ${show(want)}`); }

function throwsKind(fn, kind, msg) {
  let err;
  try {
    fn();
  } catch (e) {
    err = e;
  }
  ok(err !== undefined, `${msg}: did not throw`);
  ok(err instanceof kind, `${msg}: threw ${err?.name ?? typeof err} (${show(String(err?.message ?? err))}), want ${kind.name}`);
  return err;
}

function cronError(c, fn, msg) {
  ok(typeof c.CronError === 'function', 'src/cron.ts does not export CronError');
  const e = throwsKind(fn, c.CronError, msg);
  ok(e instanceof Error, `${msg}: the CronError is not an Error`);
  return e;
}

function parsed(c, expr, want) {
  let s;
  try {
    s = c.parse(expr);
  } catch (e) {
    throw new Error(`parse(${show(expr)}) threw ${String(e?.message ?? e)}`);
  }
  FIELDS.forEach((f, i) => {
    ok(Array.isArray(s?.[f]), `parse(${show(expr)}).${f} is not an array`);
    eq(JSON.stringify(s[f]), JSON.stringify(want[i]), `parse(${show(expr)}).${f}`);
  });
}

function runs(c, key) {
  const { expr, from, count, want } = NEXT[key];
  const got = c.nextRuns(expr, new Date(from), count);
  ok(Array.isArray(got), `nextRuns(${show(expr)}, ${from}, ${count}) did not return an array`);
  got.forEach((d, i) => ok(d instanceof Date && !Number.isNaN(d.getTime()), `nextRuns(${show(expr)})[${i}] is not a valid Date: ${show(d)}`));
  const iso = got.map((d) => d.toISOString());
  eq(iso.length, want.length, `nextRuns(${show(expr)}, ${from}, ${count}): number of results`);
  for (let i = 0; i < want.length; i++) eq(iso[i], want[i], `nextRuns(${show(expr)}, ${from}, ${count})[${i}]`);
}

const invalid = (c, exprs, what) => { for (const e of exprs) cronError(c, () => c.parse(e), `parse(${show(e)}) (${what})`); };
const at = (s) => new Date(s);

const CHECKS = {
  parse_basic(c) {
    for (const e of ['* * * * *', '5 4 3 2 1', ' \t5  4\t3 2 1 ']) parsed(c, e, PARSE[e]);
  },
  parse_lists_ranges(c) {
    for (const e of ['1,5,10-12 0-3,22 1,15 1-3,6 1-5', '5,1,5,3-6 23,0 31,1 12,1 6,0']) parsed(c, e, PARSE[e]);
  },
  parse_steps(c) {
    for (const e of ['*/15 */5 */10 */4 *', '10-30/7 5/6 */15 2/5 1-5/2', '0-59/30,5 * * * *']) parsed(c, e, PARSE[e]);
  },
  parse_names(c) {
    for (const e of ['0 0 * jan,MAR-May mon-fri', '0 0 * JAN-DEC/3 Sun,sat', '0 0 * Feb tUe-THU']) parsed(c, e, PARSE[e]);
  },
  parse_sunday_seven(c) {
    for (const e of ['0 0 * * 7', '0 0 * * 5-7', '0 0 * * 0,7', '0 0 * * 1-7/2', '0 0 * * */2', '0 0 * * SUN']) parsed(c, e, PARSE[e]);
  },
  parse_macros(c) {
    for (const e of ['@yearly', '@annually', '@monthly', '@weekly', '@daily', '@midnight', '@hourly', '@DAILY', '  @Hourly ']) parsed(c, e, PARSE[e]);
  },
  error_type_and_field_count(c) {
    ok(typeof c.CronError === 'function', 'src/cron.ts does not export CronError');
    ok(new c.CronError('x') instanceof Error, 'CronError does not extend Error');
    for (const expr of ['', '   ', '* * * *', '* * * * * *', '0 0 1 1 * 2027']) {
      const e = cronError(c, () => c.parse(expr), `parse(${show(expr)})`);
      eq(e.name, 'CronError', `parse(${show(expr)}): error name`);
      ok(typeof e.message === 'string' && e.message.trim() !== '', `parse(${show(expr)}): empty error message`);
    }
    cronError(c, () => c.nextRuns('* * * *', at('2026-03-01T00:00:00Z'), 1), 'nextRuns with four fields');
    cronError(c, () => c.matches('61 * * * *', at('2026-03-01T00:00:00Z')), 'matches with minute 61');
  },
  error_out_of_range(c) {
    invalid(c, ['60 * * * *', '* 24 * * *', '* * 0 * *', '* * 32 * *', '* * * 0 *', '* * * 13 *', '* * * * 8',
      '0-60 * * * *', '* 0-24 * * *', '* * * * 0-8', '* * 1-32 * *', '99999999999999999999 * * * *'], 'out of range');
  },
  error_bad_steps(c) {
    invalid(c, ['*/0 * * * *', '*/ * * * *', '/5 * * * *', '1-5/0 * * * *', '*/x * * * *', '*/1.5 * * * *',
      '1-5/2/3 * * * *', '*/-2 * * * *', '* */0 * * *'], 'bad step');
  },
  error_bad_syntax(c) {
    invalid(c, ['1,,2 * * * *', '1, * * * *', ',1 * * * *', '5-3 * * * *', '1- * * * *', '-5 * * * *', 'a * * * *',
      '** * * * *', '*-5 * * * *', '2-3-4 * * * *', '1.5 * * * *', '* * * JANUARY *', '* * * MON *', '* * * * JAN',
      '@reboot', '@every 5m', '@daily 0', '@'], 'bad syntax');
  },
  error_never_fires(c) {
    invalid(c, ['0 0 30 2 *', '0 0 31 4,6,9,11 *', '0 0 30,31 2 */2', '0 0 31 2,4 *'], 'can never fire');
    for (const e of ['0 0 29 2 *', '0 0 30 2 1', '0 0 31 2,3 *', '0 0 31 * *', '0 0 30 2 MON-FRI']) {
      try {
        c.parse(e);
      } catch (err) {
        throw new Error(`parse(${show(e)}) threw ${String(err?.message ?? err)}, but it can fire`);
      }
    }
  },
  next_basic(c) {
    for (const k of ['quarter_hours', 'daily_time']) runs(c, k);
    const got = c.nextRuns('*/15 * * * *', at('2026-03-01T10:07:30.000Z'), 4);
    ok(got.every((d) => d.getUTCSeconds() === 0 && d.getUTCMilliseconds() === 0), 'results are not whole minutes');
  },
  next_strictly_after(c) {
    for (const k of ['on_a_match', 'just_before', 'mid_minute']) runs(c, k);
  },
  next_rollover(c) {
    for (const k of ['new_year', 'last_minute_of_year', 'month_end']) runs(c, k);
  },
  next_month_lengths(c) {
    for (const k of ['day_31', 'day_30']) runs(c, k);
  },
  next_leap_years(c) {
    for (const k of ['leap_day', 'leap_day_2100']) runs(c, k);
  },
  next_long_gap(c) {
    runs(c, 'long_gap');
  },
  next_dom_dow_or(c) {
    for (const k of ['or_13th_friday', 'or_1st_monday']) runs(c, k);
  },
  next_dom_dow_star_and(c) {
    for (const k of ['and_star_dom', 'and_odd_mondays', 'and_1st_step_dow']) runs(c, k);
  },
  next_names_and_macros(c) {
    for (const k of ['weekdays_by_name', 'weekly_macro', 'sunday_as_7']) runs(c, k);
  },
  next_thousand_ordered(c) {
    runs(c, 'thousand');
  },
  next_arguments(c) {
    const from = at('2026-03-01T10:07:30.000Z');
    const before = from.getTime();
    c.nextRuns('*/5 * * * *', from, 3);
    c.nextRuns('0 0 29 2 *', from, 2);
    eq(from.getTime(), before, 'nextRuns modified its from argument');
    for (const n of [0, -1, 1.5, 1001, NaN, Infinity]) {
      throwsKind(() => c.nextRuns('* * * * *', from, n), RangeError, `nextRuns count ${show(String(n))}`);
    }
    throwsKind(() => c.nextRuns('* * * * *', new Date('not a date'), 1), RangeError, 'nextRuns from an invalid Date');
    eq(c.nextRuns('* * * * *', from, 1000).length, 1000, 'nextRuns count 1000');
  },
  matches_minutes(c) {
    const cases = [
      ['0 9 * * MON-FRI', '2026-03-02T09:00:45.500Z', true],
      ['0 9 * * MON-FRI', '2026-03-01T09:00:00.000Z', false],
      ['0 9 * * MON-FRI', '2026-03-02T09:01:00.000Z', false],
      ['0 9 13 * 5', '2026-03-06T09:00:00.000Z', true],
      ['0 9 13 * 5', '2026-04-13T09:00:00.000Z', true],
      ['0 9 13 * 5', '2026-04-14T09:00:00.000Z', false],
      ['0 0 */2 * 1', '2026-03-09T00:00:00.000Z', true],
      ['0 0 */2 * 1', '2026-03-16T00:00:00.000Z', false],
      ['0 0 */2 * 1', '2026-03-03T00:00:00.000Z', false],
      ['@hourly', '2026-03-02T17:00:59.999Z', true],
      ['*/10 * 29 2 *', '2028-02-29T23:50:00.000Z', true],
    ];
    for (const [e, d, want] of cases) eq(c.matches(e, at(d)), want, `matches(${show(e)}, ${d})`);
    cronError(c, () => c.matches('* * *', at('2026-03-02T09:00:00Z')), 'matches with three fields');
  },
};

const mode = process.argv[2];
if (mode === '--case') {
  const [name, out] = process.argv.slice(3);
  let res;
  try {
    const c = await import(pathToFileURL(path.join(ROOT, 'src', 'cron.ts')).href);
    await CHECKS[name](c);
    res = { ok: true };
  } catch (e) {
    res = { ok: false, why: String(e?.stack ?? e) };
  }
  fs.writeFileSync(out, JSON.stringify(res));
  process.exit(0);
} else {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'cron-check-'));
  for (const name of Object.keys(CHECKS)) {
    const out = path.join(tmp, `${name}.json`);
    let res = { ok: false, why: '' };
    try {
      const r = spawnSync(process.execPath, [SELF, '--case', name, out], { cwd: ROOT, stdio: 'ignore', timeout: CASE_TIMEOUT, killSignal: 'SIGKILL' });
      if (fs.existsSync(out)) res = JSON.parse(fs.readFileSync(out, 'utf8'));
      else res.why = r.error ? String(r.error) : `no result (exit ${r.status}, signal ${r.signal})`;
    } catch (e) {
      res.why = String(e);
    }
    console.log(JSON.stringify({ Test: name, Action: res.ok ? 'pass' : 'fail' }));
    if (!res.ok) console.error(`FAIL ${name}: ${res.why}`.slice(0, 800));
  }
  try { fs.rmSync(tmp, { recursive: true, force: true }); } catch {}
}
'''

SOLUTION = r'''// cronext: classic five-field cron expressions, evaluated in UTC. See SPEC.md.

export class CronError extends Error {
  constructor(message: string) {
    super(message);
    this.name = 'CronError';
  }
}

export interface Schedule {
  minute: number[];
  hour: number[];
  dayOfMonth: number[];
  month: number[];
  dayOfWeek: number[];
  /** the day-of-month field starts with `*` */
  dayOfMonthStar: boolean;
  /** the day-of-week field starts with `*` */
  dayOfWeekStar: boolean;
}

interface Field {
  label: string;
  min: number;
  max: number;
  /** the end of `*` and of `a/n` */
  last: number;
  names?: readonly string[];
}

const MONTH_NAMES = ['jan', 'feb', 'mar', 'apr', 'may', 'jun', 'jul', 'aug', 'sep', 'oct', 'nov', 'dec'];
const DAY_NAMES = ['sun', 'mon', 'tue', 'wed', 'thu', 'fri', 'sat'];

const FIELDS: readonly Field[] = [
  { label: 'minute', min: 0, max: 59, last: 59 },
  { label: 'hour', min: 0, max: 23, last: 23 },
  { label: 'day of month', min: 1, max: 31, last: 31 },
  { label: 'month', min: 1, max: 12, last: 12, names: MONTH_NAMES },
  { label: 'day of week', min: 0, max: 7, last: 6, names: DAY_NAMES },
];

const MACROS: Record<string, string> = {
  '@yearly': '0 0 1 1 *',
  '@annually': '0 0 1 1 *',
  '@monthly': '0 0 1 * *',
  '@weekly': '0 0 * * 0',
  '@daily': '0 0 * * *',
  '@midnight': '0 0 * * *',
  '@hourly': '0 * * * *',
};

// The longest each month can be (February 29 exists in leap years).
const MAX_DAYS = [0, 31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

function value(text: string, f: Field): number {
  let v: number;
  if (/^\d+$/.test(text)) {
    v = Number(text);
  } else if (f.names && /^[a-z]{3}$/i.test(text) && f.names.includes(text.toLowerCase())) {
    v = f.names.indexOf(text.toLowerCase()) + f.min;
  } else {
    throw new CronError(`${f.label}: "${text}" is not a valid value`);
  }
  if (v < f.min || v > f.max) throw new CronError(`${f.label}: ${text} is outside ${f.min}-${f.max}`);
  return v;
}

function expand(text: string, f: Field): number[] {
  const values = new Set<number>();
  for (const item of text.split(',')) {
    if (item === '') throw new CronError(`${f.label}: empty list item in "${text}"`);
    const pieces = item.split('/');
    if (pieces.length > 2) throw new CronError(`${f.label}: more than one step in "${item}"`);
    const [range, stepText] = pieces;
    let step = 1;
    if (stepText !== undefined) {
      if (!/^\d+$/.test(stepText) || Number(stepText) < 1) throw new CronError(`${f.label}: bad step in "${item}"`);
      step = Number(stepText);
    }
    let lo: number;
    let hi: number;
    if (range === '*') {
      lo = f.min;
      hi = f.last;
    } else {
      const ends = range.split('-');
      if (ends.length > 2) throw new CronError(`${f.label}: bad range "${range}"`);
      lo = value(ends[0], f);
      if (ends.length === 2) {
        hi = value(ends[1], f);
        if (lo > hi) throw new CronError(`${f.label}: range "${range}" runs backwards`);
      } else {
        hi = stepText === undefined ? lo : Math.max(lo, f.last);
      }
    }
    for (let v = lo; v <= hi; v += step) values.add(f.names === DAY_NAMES && v === 7 ? 0 : v);
  }
  return [...values].sort((a, b) => a - b);
}

export function parse(expr: string): Schedule {
  if (typeof expr !== 'string') throw new CronError('the expression must be a string');
  let text = expr.trim();
  if (text.startsWith('@')) {
    const macro = MACROS[text.toLowerCase()];
    if (macro === undefined) throw new CronError(`unknown macro "${text}"`);
    text = macro;
  }
  const parts = text === '' ? [] : text.split(/\s+/);
  if (parts.length !== 5) throw new CronError(`expected 5 fields, got ${parts.length}`);
  const [minute, hour, dayOfMonth, month, dayOfWeek] = parts.map((p, i) => expand(p, FIELDS[i]));
  const s: Schedule = {
    minute, hour, dayOfMonth, month, dayOfWeek,
    dayOfMonthStar: parts[2].startsWith('*'),
    dayOfWeekStar: parts[4].startsWith('*'),
  };
  // With an unrestricted day of week, days must match the day-of-month field: some listed day has to exist in some month.
  if (s.dayOfWeekStar && !month.some((m) => dayOfMonth.some((d) => d <= MAX_DAYS[m]))) {
    throw new CronError(`"${expr.trim()}" can never fire: no listed day of the month exists in the listed months`);
  }
  return s;
}

const daysIn = (y: number, m: number) => new Date(Date.UTC(y, m, 0)).getUTCDate();

function dayMatches(s: Schedule, y: number, m: number, d: number): boolean {
  const dom = s.dayOfMonth.includes(d);
  const dow = s.dayOfWeek.includes(new Date(Date.UTC(y, m - 1, d)).getUTCDay());
  return s.dayOfMonthStar || s.dayOfWeekStar ? dom && dow : dom || dow;
}

/** The first firing at or after `t` (a whole minute, in ms), walking day by day and skipping months that never match. */
function firstAtOrAfter(s: Schedule, t: number): number {
  const d = new Date(t);
  let y = d.getUTCFullYear();
  let m = d.getUTCMonth() + 1;
  let day = d.getUTCDate();
  let h = d.getUTCHours();
  let mi = d.getUTCMinutes();
  for (let guard = 0; guard < 400 * 12 * 31 + 31; guard++) {
    if (!s.month.includes(m)) {
      day = daysIn(y, m) + 1;
    } else if (dayMatches(s, y, m, day)) {
      for (const hh of s.hour) {
        if (hh < h) continue;
        const mm = s.minute.find((x) => hh > h || x >= mi);
        if (mm !== undefined) return Date.UTC(y, m - 1, day, hh, mm);
      }
    }
    h = 0;
    mi = 0;
    day += 1;
    if (day > daysIn(y, m)) {
      day = 1;
      m += 1;
      if (m > 12) {
        m = 1;
        y += 1;
      }
    }
  }
  throw new CronError('no matching time found');
}

export function nextRuns(expr: string, from: Date, count: number): Date[] {
  const s = parse(expr);
  if (!(from instanceof Date) || Number.isNaN(from.getTime())) throw new RangeError('from must be a valid Date');
  if (!Number.isInteger(count) || count < 1 || count > 1000) throw new RangeError('count must be an integer from 1 to 1000');
  const out: Date[] = [];
  let t = Math.floor(from.getTime() / 60_000) * 60_000 + 60_000;
  while (out.length < count) {
    t = firstAtOrAfter(s, t);
    out.push(new Date(t));
    t += 60_000;
  }
  return out;
}

export function matches(expr: string, date: Date): boolean {
  const s = parse(expr);
  if (!(date instanceof Date) || Number.isNaN(date.getTime())) throw new RangeError('date must be a valid Date');
  return (
    s.minute.includes(date.getUTCMinutes()) &&
    s.hour.includes(date.getUTCHours()) &&
    s.month.includes(date.getUTCMonth() + 1) &&
    dayMatches(s, date.getUTCFullYear(), date.getUTCMonth() + 1, date.getUTCDate())
  );
}
'''


def build():
    for expr, want in PARSE.items():
        got, _, _ = oracle_parse(expr)
        assert got == want, ("the oracle and the hand-written expansion disagree", expr, got, want)
    nxt = {k: {"expr": e, "from": f, "count": n, "want": oracle_next(e, f, n)} for k, (e, f, n) in NEXT.items()}
    # spot checks of the oracle itself, by hand
    assert nxt["leap_day_2100"]["want"] == ["2096-02-29T00:00:00.000Z", "2104-02-29T00:00:00.000Z"]
    assert nxt["weekdays_by_name"]["want"] == ["2026-03-09T09:00:00.000Z", "2026-03-10T09:00:00.000Z", "2026-03-11T09:00:00.000Z"]
    assert nxt["on_a_match"]["want"][0] == "2026-03-01T11:00:00.000Z" and nxt["just_before"]["want"][0] == "2026-03-01T10:00:00.000Z"
    check = CHECK.replace("__NEXT__", json.dumps(nxt, separators=(",", ":"))).replace("__PARSE__", json.dumps(PARSE, separators=(",", ":")))
    return Task(
        name="build-ts-cron", prompt=PROMPT,
        files={"package.json": PACKAGE, "tsconfig.json": TSCONFIG, "SPEC.md": SPEC, "README.md": README},
        hidden={".bench/check.mjs": check},
        hidden_cmd="node .bench/check.mjs",
        total=23,
        meta={"kind": "build", "domain": "library", "lang": "typescript", "difficulty": "medium",
              "source": "written spec, hidden acceptance tests (23)"},
        solution={"src/cron.ts": SOLUTION})
