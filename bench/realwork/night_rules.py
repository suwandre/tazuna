#!/usr/bin/env python3
"""2026-12-19, the user's rules for the night's Claude grid (they replace claude_cutoff.py's 95% for this run):
- before the weekly reset: the 5-hour or the weekly window at 99% stops everything (the grid, its runs, the agents);
- after the weekly reset: the 5-hour window open then is used up to 99%; when that window resets, everything stops.
A stop for the weekly window before its reset is picked up again after the reset (GRID_AGAIN, resumable: run.py skips
finished runs), under the after-reset rule. Reads the guard's state file and the claude CLI's rate-limit events; no
calls of its own.   GRID=a.sh AGAIN=b.sh nohup python3 night_rules.py &"""
import json, os, signal, subprocess, sys, time
from datetime import datetime
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import guard  # noqa: E402

# from the environment, not argv: pgrep -f and pkill -f would find this watcher by its own command line
GRID, AGAIN = os.environ["GRID"], os.environ["AGAIN"]
STATE, STOP = HERE.parent / "guard.state.json", HERE.parent / "STOP-CLAUDE"
log = lambda m: print(datetime.now().strftime("%m-%d %H:%M:%S"), m, flush=True)


def windows():
    got = guard.latest_event()
    w = (got[1].get("unifiedWindows") or {}) if got else {}
    return {k: float(v["resetsAt"]) for k, v in w.items() if isinstance(v, dict) and v.get("resetsAt")}


def reading():
    try:
        s = json.loads(STATE.read_text())
        return float(s.get("five_hour", 0)), float(s.get("seven_day", 0)), float(s.get("at", 0))
    except (OSError, ValueError):
        return 0.0, 0.0, 0.0


def stop_all(why):
    STOP.touch()
    (HERE.parent / "ABORT").touch()
    for pattern in (GRID, AGAIN, "python3 -u run.py"):
        subprocess.run(["pkill", "-f", pattern])
    n = guard.kill_runs()
    log(f"STOP ({why}): grid, run.py and {n} agent processes ended")


week_reset = five_reset_after = None
stopped_for_week = False
while True:
    r = windows()
    if week_reset is None and r.get("seven_day"):
        week_reset = r["seven_day"]
        log(f"weekly reset at {datetime.fromtimestamp(week_reset)}")
    five, week, at = reading()
    now = time.time()
    if week_reset and now >= week_reset and at > week_reset:
        if five_reset_after is None and r.get("five_hour") and r["five_hour"] > week_reset:
            five_reset_after = r["five_hour"]
            log(f"after the weekly reset: 5h at {five}%, used until 99% or its reset at {datetime.fromtimestamp(five_reset_after)}")
            if stopped_for_week and five < 99:
                for f in (STOP, HERE.parent / "ABORT", HERE.parent / "PAUSE"):
                    f.unlink(missing_ok=True)
                subprocess.Popen(["setsid", str(HERE / AGAIN)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                                 stdin=subprocess.DEVNULL, cwd=HERE)
                stopped_for_week = False
                log("grid started again for the new 5-hour window")
        if five >= 99:
            stop_all(f"5h at {five}% after the weekly reset")
            break
        if five_reset_after and now >= five_reset_after:
            stop_all("the 5-hour window open at the weekly reset has reset")
            break
    elif not stopped_for_week and (five >= 99 or week >= 99):
        stop_all(f"5h {five}% week {week}%")
        if five >= 99:
            break
        stopped_for_week = True
    if not stopped_for_week and subprocess.run(["pgrep", "-f", GRID], capture_output=True).returncode != 0 \
            and subprocess.run(["pgrep", "-f", AGAIN], capture_output=True).returncode != 0:
        log("the grid has ended on its own; the watcher ends")
        break
    time.sleep(60)
subprocess.run(["pkill", "-f", "u ../guard.py"])  # its probes would go on calling claude all night
log("watcher done; guard ended")
