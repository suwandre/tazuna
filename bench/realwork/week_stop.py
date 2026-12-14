#!/usr/bin/env python3
"""2026-12-12, the user's rule for this grid: when the weekly plan meter reaches 30%, stop everything at once and end the
round for good: ../ABORT (no new runs; the grid's loop ends on it) and every bench agent ended (guard.kill_runs: the
runners' own processes only, never an interactive claude session). Reads the guard's state file (written every poll).

  nohup python3 week_stop.py 30 [round-script-name] &
"""
import json, re, subprocess, sys, time
from datetime import datetime
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import guard  # noqa: E402

AT = float(sys.argv[1]) if len(sys.argv) > 1 else 30.0
PAT = sys.argv[2] if len(sys.argv) > 2 else "claude-grid.sh"  # the round script it watches; it ends with it
STATE, ABORT = HERE.parent / "guard.state.json", HERE.parent / "ABORT"
log = lambda m: print(datetime.now().strftime("%m-%d %H:%M:%S"), m, flush=True)
log(f"watching: everything stops when the week reaches {AT}%")
def round_alive(misses=[0]):
    """The round script still runs: only three misses in a row count as gone, and a pgrep error (rc 2 and up) as unknown
    (2026-12-13: one empty answer ended the watcher a minute into a round)."""
    # -a: BSD pgrep leaves out its own ancestors by default, and a watcher started by the round script is its child (it
    # ended a minute into two rounds, 2026-12-13); the pattern names the bash process only, never this watcher
    rc = subprocess.run(["pgrep", "-a", "-f", "bash .*" + re.escape(PAT)], capture_output=True).returncode
    misses[0] = misses[0] + 1 if rc == 1 else 0
    return misses[0] < 3


while round_alive():
    try:
        s = json.loads(STATE.read_text())
        week, fresh = float(s.get("seven_day", 0)), time.time() - float(s.get("at", 0)) < 600
    except (OSError, ValueError):
        week, fresh = 0.0, False
    if fresh and week >= AT:
        ABORT.touch()
        n = guard.kill_runs()
        log(f"STOP: week at {week}%: ABORT set, {n} bench processes ended; the grid ends")
        time.sleep(20)
        log(f"second sweep: {guard.kill_runs()} more")
        break
    time.sleep(30)
else:
    log(f"{PAT} is gone; the watcher ends")
