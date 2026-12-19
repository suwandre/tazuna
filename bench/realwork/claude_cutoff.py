#!/usr/bin/env python3
"""2026-12-12, the user's stop rule for the Claude grid. Before the weekly reset the guard's lines alone (no new runs at
95% of the fuller plan window, everything stopped at 99%), and runs go on after a 5-hour reset. After the weekly reset,
runs go on until the 5-hour window is used up, and then end for good: once the 5-hour reading reaches 95% after the
weekly reset (where the guard stops new runs), the grid's stop file appears (BENCH_STOP_FILE), so no run starts again
when that window resets. The running ones finish; the guard's 99% still stops everything at once. The own-loop round
under the same guard goes on. Reads the meter the guard reads (claude's rate_limit_event in the runs' session files, the
guard's state file) every 60 s; no calls of its own. Ends when the grid's script is gone.

  nohup python3 claude_cutoff.py ../STOP-CLAUDE &
"""
import json, os, subprocess, sys, time
from datetime import datetime
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import guard  # noqa: E402

STOP = Path(sys.argv[1]).resolve()
STATE = HERE.parent / "guard.state.json"
AT = float(sys.argv[2]) if len(sys.argv) > 2 else 95.0
log = lambda m: print(datetime.now().strftime("%m-%d %H:%M:%S"), m, flush=True)
week_reset = None
while True:
    got = guard.latest_event()  # (file mtime, rate_limit_info) of a fresh claude event, if any
    r7 = ((got[1].get("unifiedWindows") or {}).get("seven_day") or {}).get("resetsAt") if got else None
    if week_reset is None and r7:
        week_reset = float(r7)
        log(f"weekly reset at {datetime.fromtimestamp(week_reset)}; after it the grid ends at {AT}% of the 5-hour window")
    try:
        s = json.loads(STATE.read_text())
        five, at = float(s.get("five_hour", 0)), float(s.get("at", 0))
    except (OSError, ValueError):
        five, at = 0.0, 0.0
    # a reading taken after the weekly reset (the guard writes one every poll)
    if week_reset and time.time() >= week_reset and at > week_reset and five >= AT:
        STOP.touch()
        log(f"STOP: 5-hour window at {five}% after the weekly reset; {STOP.name} set, no new Claude runs from now on")
        break
    if subprocess.run(["pgrep", "-f", os.environ.get("GRID_SCRIPT", "claude-grid.sh")], capture_output=True).returncode != 0:
        log("the grid's script is gone; the watcher ends")
        break
    time.sleep(60)
