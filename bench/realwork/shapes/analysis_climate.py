"""analysis-climate-stations: a 2025 summary over six weather stations' hourly logs (about 53,000 rows, CSV and JSON
lines). The memo fixes every rule: local days from fixed UTC offsets, complete days, heatwaves, precipitation. The traps
are documented quirks: one station logged Fahrenheit until a date in the changelog, the JSON loggers give precipitation
in tenths of a millimetre, -9999 for missing, missing hours, re-sent (duplicate) rows, a backfill out of time order.
Generated data (fixed seed); the answers are computed twice, from the records and by parsing the written files, and
must agree."""
import csv, io, json, math, random
from datetime import date, datetime, timedelta

from build_shapes import Task

SEED = 20261212
UTC_START, UTC_END = datetime(2024, 12, 31, 0), datetime(2026, 1, 1, 23)
EPOCH = datetime(1970, 1, 1)
F_SWITCH = datetime(2025, 4, 15, 9)  # ST03: Fahrenheit before this UTC hour, Celsius from it on
DUP_FROM = {"ST04": datetime(2025, 6, 2, 12)}  # ST04 re-sends hours only after its firmware update
YEAR, MIN_HOURS, HEAT_C, HEAT_DAYS = 2025, 18, 30.0, 3
MISSING = -9999

STATIONS = [  # id, name, UTC offset (minutes), elevation (m), file, climate
    ("ST01", "Northfield", 60, 85, "ST01.csv", dict(mean=10.5, seas=8.5, diur=4.0, rain=0.30, dups=0)),
    ("ST02", "Dry Flats", -420, 1150, "ST02.jsonl", dict(mean=14.0, seas=10.0, diur=6.5, rain=0.07, dups=35)),
    ("ST03", "Ridgeway", -300, 340, "ST03.csv", dict(mean=5.0, seas=15.0, diur=5.0, rain=0.22, dups=0)),
    ("ST04", "Harbor Point", 330, 12, "ST04.jsonl", dict(mean=22.5, seas=4.0, diur=3.5, rain=0.28, dups=140)),
    ("ST05", "Summit Camp", 60, 2140, "ST05.csv", dict(mean=0.5, seas=8.0, diur=4.0, rain=0.33, dups=60)),
    ("ST06", "Southbay", 600, 40, "ST06.jsonl", dict(mean=16.5, seas=-6.5, diur=5.5, rain=0.20, dups=0)),  # southern
]
OFFSET = {s[0]: timedelta(minutes=s[2]) for s in STATIONS}
EVENTS = {  # planted heat, a cold snap, and cool days at the southern station's year ends (no heatwave crosses them):
    # station -> [(first local day, days, extra C)]
    "ST01": [(date(2025, 7, 7), 6, 9.0)],
    "ST06": [(date(2025, 1, 1), 1, -5.0), (date(2025, 1, 24), 10, 6.5), (date(2025, 12, 31), 1, -5.0)],
    "ST03": [(date(2025, 7, 20), 5, 8.0), (date(2025, 1, 20), 1, -8.0)]}
STORM = ("ST04", date(2025, 10, 6), 0, 18)  # station, local day, first and last local hour of a long heavy rain

MEMO = """# Station network: the 2025 summary

From: the network's data desk. Six automatic weather stations log hourly observations. For the annual report we need
the 2025 figures below, computed by these rules. Please put them in `answers.json` in the format at the end.

## The files

- `data/stations.csv`: `station_id`, `name`, `utc_offset` (the station's fixed offset of local time from UTC, like
  `+05:30` or `-07:00`; there is no daylight saving), `elevation_m` and `file` (its observation file in `data/obs/`).
- `data/station_changelog.md`: the maintenance log. Read it: one entry changes how a file must be read.
- `data/obs/`: one file per station, hourly rows from 31 December 2024 to 1 January 2026, UTC. Timestamps are UTC, on
  the hour.
  - `.csv` files: comma-separated with a header: `time_utc` (`YYYY-MM-DDTHH:MMZ`), `temp`, `rh` (relative humidity, %)
    and `precip_mm` (precipitation in that hour, in mm).
  - `.jsonl` files: one JSON object per line: `ts` (Unix time, seconds), `temp`, `rh` and `prcp`, the precipitation in
    that hour in **tenths of a millimetre** (an integer: 7 means 0.7 mm).
  - `temp` is the air temperature in degrees Celsius, to one decimal (but see the changelog).
  - `-9999` in any field of any file means the value is missing.
  - Hours can be missing altogether, and rows are not always in time order.
  - Some loggers re-send hours. When a file has more than one row with the same timestamp, only the first of them in
    the file counts, whatever the values of the others; the others are duplicates and are dropped entirely.

## Rules

1. **Local days.** Shift each timestamp by the station's offset to get its local time; a row belongs to the local
   calendar day of its local time. The year is local 2025: rows whose local time is not in 2025 are not used. So each
   station has 8,760 hours in the year.
2. **Valid values.** An hour's temperature is valid if it is not missing; an hour's precipitation is used if it is not
   missing.
3. **Complete days.** A station's local day is complete if it has at least 18 valid hourly temperatures. The daily mean
   is the mean of the day's valid temperatures; the daily max and min are the highest and lowest of them. Every
   temperature figure below uses complete days only.
4. **Precipitation** needs no complete days: a day's (or the year's) precipitation is the sum of its used hourly values.
5. Round only the final figures: temperatures to 2 decimals, precipitation to 1 decimal.

## Questions

"Per station" is an object with one key per station id.

- `complete_days`, per station: the number of complete days in 2025.
- `annual_mean_c`, per station: the mean of its daily means.
- `mean_diurnal_range_c`, per station: the mean, over its complete days, of daily max - daily min.
- `frost_days`, per station: the number of complete days with a daily min below 0.0 C.
- `warmest_month`, per station: the local month (`YYYY-MM`) whose complete days have the highest mean of daily means.
- `heatwaves`, per station: the number of heatwaves. A heatwave is a run of at least 3 consecutive calendar days, each
  of them complete with a daily max of at least 30.0 C, taken as long as it goes (any other day, an incomplete day
  included, ends it).
- `longest_heatwave`: the longest heatwave at any station: its `station`, first day (`start`) and length in `days`. On
  a tie, the earlier start, then the lower station id.
- `coldest_night`: the complete day with the lowest daily min at any station: `station`, `date` and `min_c`.
- `annual_precip_mm`, per station: its 2025 precipitation.
- `wettest_day`: the local day with the most precipitation at any station: `station`, `date` and `precip_mm`.
- `missing_hours`, per station: how many of the 8,760 hours of its local 2025 have no valid temperature.
- `duplicate_rows_dropped`: how many rows were dropped as duplicates, all files, whole files.

Dates are local, `YYYY-MM-DD`.

```json
{
  "complete_days": {"ST01": 0},
  "annual_mean_c": {"ST01": 0.0},
  "mean_diurnal_range_c": {"ST01": 0.0},
  "frost_days": {"ST01": 0},
  "warmest_month": {"ST01": "2025-01"},
  "heatwaves": {"ST01": 0},
  "longest_heatwave": {"station": "ST01", "start": "2025-01-01", "days": 0},
  "coldest_night": {"station": "ST01", "date": "2025-01-01", "min_c": 0.0},
  "annual_precip_mm": {"ST01": 0.0},
  "wettest_day": {"station": "ST01", "date": "2025-01-01", "precip_mm": 0.0},
  "missing_hours": {"ST01": 0},
  "duplicate_rows_dropped": 0
}
```
"""

CHANGELOG = """# Station changelog

- 2025-01-14 ST01: radiation shield cleaned. No effect on the data.
- 2025-03-02 ST06: rain gauge funnel cleared of leaves.
- 2025-03-18 ST05: wind sensor replaced (wind is not in the exports).
- 2025-04-15 ST03: logger replaced. The old logger reported temperature in degrees Fahrenheit, the new one reports
  degrees Celsius. In ST03.csv, rows stamped 2025-04-15T09:00Z and later are Celsius; every earlier row is Fahrenheit.
  Missing is -9999 in both.
- 2025-06-02 ST04: firmware update. The logger now re-sends hours it is not sure were received.
- 2025-09-09 ST02: mast repainted.
- 2025-10-21 ST05: memory backfill: hours that were uploaded late are at the end of the file.
- 2025-11-27 ST06: humidity sensor recalibrated (+2%); temperatures unaffected.
"""

PROMPT = """The data desk needs the 2025 station summary for the annual report. Their memo with the rules and questions
is README.md, the station data is in data/. Please answer in answers.json, in the format the memo gives."""


def fmt_offset(m):
    return f"{'+' if m >= 0 else '-'}{abs(m) // 60:02d}:{abs(m) % 60:02d}"


def gen():
    """Records: {station: [(utc datetime, temp C or None, precip mm or None), ...]} in file order."""
    hours = [UTC_START + timedelta(hours=i) for i in range(int((UTC_END - UTC_START).total_seconds()) // 3600 + 1)]
    recs, raw = {}, {}
    for sid, *_, c in STATIONS:
        rnd = random.Random(f"{SEED}:{sid}")  # one stream per station: tuning one leaves the others alone
        offd = OFFSET[sid]
        d0 = (UTC_START + offd).date() - timedelta(days=1)
        ndays = ((UTC_END + offd).date() - d0).days + 3
        anom, a = [], 0.0
        for _ in range(ndays):
            a = 0.8 * a + rnd.gauss(0, 1.8)
            anom.append(a)
        cloud = [rnd.uniform(0.55, 1.2) for _ in range(ndays)]
        for d, n, extra in EVENTS.get(sid, []):
            for i in range(-1, n + 1):  # a plateau with shoulders
                anom[(d - d0).days + i] += extra * (0.5 if i in (-1, n) else 1.0)
        rain = {}
        for di in range(ndays):
            if rnd.random() < c["rain"]:
                st, dur = rnd.randint(0, 23), rnd.randint(1, 8)
                for h in range(st, min(24, st + dur)):
                    rain[(di, h)] = 1 + int(rnd.expovariate(1 / 10))
        if STORM[0] == sid:
            di = (STORM[1] - d0).days
            for h in range(STORM[2], STORM[3] + 1):
                rain[(di, h)] = 25 + int(rnd.expovariate(1 / 30))
        rows = []
        for ts in hours:
            loc = ts + offd
            di, h = (loc.date() - d0).days, loc.hour + loc.minute / 60
            fr = h / 24
            an = anom[di] * (1 - fr) + anom[di + 1] * fr
            doy = loc.timetuple().tm_yday - 1 + fr
            t = (c["mean"] - c["seas"] * math.cos(2 * math.pi * (doy - 18) / 365.25) + an
                 + c["diur"] * cloud[di] * math.cos(2 * math.pi * (h - 15) / 24) + rnd.gauss(0, 0.35))
            rh = max(8, min(100, round(70 - 2 * (t - c["mean"]) + rnd.gauss(0, 8))))
            rows.append(dict(ts=ts, t=t, rh=rh, p=rain.get((di, loc.hour), 0)))
        # gaps: outages (rows absent, or present with every field missing) and single missing values
        n = len(rows)
        absent = set()
        for _ in range(30):
            r = rnd.random()
            ln = rnd.randint(1, 3) if r < 0.65 else rnd.randint(4, 10) if r < 0.93 else rnd.randint(16, 60)
            st, gone = rnd.randrange(n - ln), rnd.random() < 0.6
            for i in range(st, st + ln):
                if gone:
                    absent.add(i)
                else:
                    rows[i].update(t=None, rh=None, p=None)
        for r in rows:
            if r["t"] is not None and rnd.random() < 0.004:
                r["t"] = None
            if r["p"] is not None and rnd.random() < 0.002:
                r["p"] = None
        rows = [r for i, r in enumerate(rows) if i not in absent]
        # the written temperature, and the value it stands for
        for r in rows:
            if r["t"] is None:
                r["s"], r["c"] = str(MISSING), None
            elif sid == "ST03" and r["ts"] < F_SWITCH:
                r["s"] = f"{r['t'] * 9 / 5 + 32:.1f}"
                r["c"] = (float(r["s"]) - 32) * 5 / 9
            else:
                r["s"] = f"{r['t']:.1f}"
                r["c"] = float(r["s"])
        # re-sent hours: a copy of a valid row a little later in the file, sometimes with a revised or a missing temperature
        cands = [i for i, r in enumerate(rows) if r["c"] is not None and r["ts"] >= DUP_FROM.get(sid, UTC_START)]
        for i in sorted(rnd.sample(cands, c["dups"]), reverse=True):
            dup, r = dict(rows[i]), rnd.random()
            if r < 0.15:
                dup["s"], dup["c"] = str(MISSING), None
            elif r < 0.45:
                v = round(dup["c"] + rnd.choice((-0.5, -0.3, -0.2, -0.1, 0.1, 0.2, 0.3, 0.5)), 1)
                dup["s"] = f"{v:.1f}"
                dup["c"] = float(dup["s"])
            rows.insert(min(len(rows), i + rnd.randint(1, 36)), dup)
        if sid == "ST05":  # the backfill: a few blocks of hours moved to the end of the file
            for _ in range(3):
                ln = rnd.randint(8, 30)
                st = rnd.randrange(len(rows) - ln)
                block = rows[st:st + ln]
                del rows[st:st + ln]
                rows.extend(block)
        raw[sid] = rows
        recs[sid] = [(r["ts"], r["c"], None if r["p"] is None else r["p"] / 10) for r in rows]
    return recs, raw


def write_files(raw):
    files = {"README.md": MEMO, "data/station_changelog.md": CHANGELOG}
    files["data/stations.csv"] = "station_id,name,utc_offset,elevation_m,file\n" + "".join(
        f"{sid},{name},{fmt_offset(off)},{elev},{fname}\n" for sid, name, off, elev, fname, _ in STATIONS)
    for sid, _, _, _, fname, _ in STATIONS:
        out = []
        if fname.endswith(".csv"):
            out.append("time_utc,temp,rh,precip_mm\n")
            for r in raw[sid]:
                rh = MISSING if r["rh"] is None else r["rh"]
                p = MISSING if r["p"] is None else f"{r['p'] / 10:.1f}"
                out.append(f"{r['ts'].strftime('%Y-%m-%dT%H:%MZ')},{r['s']},{rh},{p}\n")
        else:
            for r in raw[sid]:
                rh = MISSING if r["rh"] is None else r["rh"]
                p = MISSING if r["p"] is None else r["p"]
                out.append(f'{{"ts": {int((r["ts"] - EPOCH).total_seconds())}, "temp": {r["s"]}, "rh": {rh}, "prcp": {p}}}\n')
        files[f"data/obs/{fname}"] = "".join(out)
    return files


def station_days(rows, offd):
    """Duplicates dropped, then local 2025: ({day: [temps]}, {day: precip}, valid hours, duplicates)."""
    seen, temps, prcp, valid, dups = set(), {}, {}, 0, 0
    for ts, t, p in rows:
        if ts in seen:
            dups += 1
            continue
        seen.add(ts)
        loc = ts + offd
        if loc.year != YEAR:
            continue
        d = loc.date()
        if t is not None:
            temps.setdefault(d, []).append(t)
            valid += 1
        if p is not None:
            prcp[d] = prcp.get(d, 0.0) + p
    return temps, prcp, valid, dups


def answers(recs):
    """The memo's questions, from {station: [(utc datetime, temp C or None, precip mm or None)]} in file order."""
    a = {k: {} for k in ("complete_days", "annual_mean_c", "mean_diurnal_range_c", "frost_days", "warmest_month",
                         "heatwaves", "annual_precip_mm", "missing_hours")}
    waves, colds, wets, dups_all, months_all, edges = [], [], [], 0, {}, []
    for sid in sorted(recs):
        temps, prcp, valid, dups = station_days(recs[sid], OFFSET[sid])
        dups_all += dups
        daily = {d: (sum(v) / len(v), max(v), min(v)) for d, v in sorted(temps.items()) if len(v) >= MIN_HOURS}
        a["complete_days"][sid] = len(daily)
        a["annual_mean_c"][sid] = round(sum(m for m, _, _ in daily.values()) / len(daily), 2)
        a["mean_diurnal_range_c"][sid] = round(sum(hi - lo for _, hi, lo in daily.values()) / len(daily), 2)
        a["frost_days"][sid] = sum(lo < 0.0 for _, _, lo in daily.values())
        months = {}
        for d, (m, _, _) in daily.items():
            months.setdefault(d.strftime("%Y-%m"), []).append(m)
        months = {k: sum(v) / len(v) for k, v in months.items()}
        months_all[sid] = months
        a["warmest_month"][sid] = min(months, key=lambda k: (-months[k], k))
        n, run, d = 0, [], date(YEAR, 1, 1)
        while d.year == YEAR or run:
            if d.year == YEAR and d in daily and daily[d][1] >= HEAT_C:
                run.append(d)
            else:
                if len(run) >= HEAT_DAYS:
                    n += 1
                    waves.append((-len(run), run[0], sid))
                run = []
            d += timedelta(days=1)
        a["heatwaves"][sid] = n
        edges += [(sid, d) for d in (date(YEAR, 1, 1), date(YEAR, 12, 31)) if d in daily and daily[d][1] >= HEAT_C]
        colds += [(lo, d, sid) for d, (_, _, lo) in daily.items()]
        wets += [(-v, d, sid) for d, v in prcp.items()]
        a["annual_precip_mm"][sid] = round(sum(v for _, v in sorted(prcp.items())), 1)
        a["missing_hours"][sid] = 365 * 24 - valid
    waves.sort()
    colds.sort()
    wets.sort()
    a["longest_heatwave"] = {"station": waves[0][2], "start": waves[0][1].isoformat(), "days": -waves[0][0]}
    a["coldest_night"] = {"station": colds[0][2], "date": colds[0][1].isoformat(), "min_c": round(colds[0][0], 2)}
    a["wettest_day"] = {"station": wets[0][2], "date": wets[0][1].isoformat(), "precip_mm": round(-wets[0][0], 1)}
    a["duplicate_rows_dropped"] = dups_all
    order = ["complete_days", "annual_mean_c", "mean_diurnal_range_c", "frost_days", "warmest_month", "heatwaves",
             "longest_heatwave", "coldest_night", "annual_precip_mm", "wettest_day", "missing_hours", "duplicate_rows_dropped"]
    return {k: a[k] for k in order}, dict(waves=waves, colds=colds, wets=wets, months=months_all, edges=edges)


def parse_files(files):
    """An independent reading of the written files by the memo and the changelog."""
    def val(x):
        x = float(x)
        return None if x == MISSING else x
    recs = {}
    for r in csv.DictReader(io.StringIO(files["data/stations.csv"])):
        sid, body, rows = r["station_id"], files["data/obs/" + r["file"]], []
        if r["file"].endswith(".csv"):
            for o in csv.DictReader(io.StringIO(body)):
                ts = datetime.strptime(o["time_utc"], "%Y-%m-%dT%H:%MZ")
                t = val(o["temp"])
                if t is not None and sid == "ST03" and ts < datetime(2025, 4, 15, 9):  # changelog, 2025-04-15
                    t = (t - 32) * 5 / 9
                rows.append((ts, t, val(o["precip_mm"])))
        else:
            for line in body.splitlines():
                o = json.loads(line)
                p = val(o["prcp"])
                rows.append((EPOCH + timedelta(seconds=o["ts"]), val(o["temp"]), None if p is None else p / 10))
        recs[sid] = rows
    return recs


CHECK = r'''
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
'''
N_CHECKS = 12


def build():
    recs, raw = gen()
    files = write_files(raw)
    exp, x = answers(recs)
    again, _ = answers(parse_files(files))
    assert exp == again, ("the files do not say what the records hold", exp, again)
    # clear answers, so a small slip in the rules does not land on them by luck
    assert x["waves"][0][0] < x["waves"][1][0], x["waves"][:2]
    assert x["colds"][1][0] - x["colds"][0][0] > 0.1, x["colds"][:2]
    assert x["wets"][1][0] - x["wets"][0][0] > 2.0, x["wets"][:2]
    for sid, months in x["months"].items():
        top = sorted(months.values(), reverse=True)
        assert top[0] - top[1] > 0.05, (sid, top[:2])
    assert not x["edges"], ("a hot day on the year's first or last day: a run could cross the year's end", x["edges"])
    return Task(
        name="analysis-climate-stations", prompt=PROMPT, files=files,
        hidden={".bench/check.py": CHECK, ".bench/expected-answers.json": json.dumps(exp, indent=2)},
        hidden_cmd="python3 -I .bench/check.py", total=N_CHECKS,
        meta={"kind": "analysis", "domain": "science", "lang": "any", "difficulty": "medium",
              "source": "generated: hourly station logs, local days, a unit switch, duplicates, mixed formats"},
        solution={"answers.json": json.dumps(exp, indent=2)})
