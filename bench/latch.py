#!/usr/bin/env python3
"""A stop latch for unattended subscription rounds (2026-11-28, the user asleep): guard.py's meter, but it never resumes.

  At LATCH_STOP_NEW_AT % (97) of the tighter window (5 hours or the week): ABORT (run.py starts no new job; a chain script
  checks it before each round). At LATCH_KILL_AT % (99), on any rise in extra usage, or with the meter unreadable for 20
  minutes: the round's scripts (LATCH_SCRIPTS), run.py and every in-flight agent killed, STOPPED written. Once latched
  nothing is restarted, even when the meter falls after a reset; delete ABORT and STOPPED by hand to start again.
"""
import json, os, subprocess, time
from pathlib import Path

import guard

HERE = Path(__file__).resolve().parent
STOP_NEW_AT = float(os.environ.get("LATCH_STOP_NEW_AT", 97))
KILL_AT = float(os.environ.get("LATCH_KILL_AT", 99))
SCRIPTS = [s for s in os.environ.get("LATCH_SCRIPTS", "").split(",") if s]
ABORT, STOPPED, STATE = HERE / "ABORT", HERE / "STOPPED", HERE / "latch.state.json"


def meter():
    """A probe every poll (one tiny Haiku call through the claude CLI): a running session file's last rate_limit_event can be
    old (2026-11-28 04:03: 15% there for 11 minutes while the probe and the plan page said 21%). The higher of the probe
    and the newest session event."""
    each, util, reset, extra = guard.reading(guard.probe())
    ev = guard.latest_event()
    if ev:
        e2, u2, _, x2 = guard.reading(ev[1])
        each = {k: max(each.get(k, 0), e2.get(k, 0)) for k in {*each, *e2}}
        util, extra = max(util, u2), max(extra, x2)
    return each, util, reset, extra


def stop(why):
    ABORT.touch()
    for pat in [*SCRIPTS, "run.py --harness"]:
        subprocess.run(["pkill", "-f", pat])
    n = guard.kill_runs()
    STOPPED.write_text(f"{time.ctime()} {why}\n")
    guard.log(f"STOPPED: {why}; killed {n} agent processes")


def main():
    baseline, last_ok = None, time.time()
    while not STOPPED.exists():
        try:
            each, util, reset, extra = meter()
            last_ok = time.time()
            if baseline is None:
                baseline = extra
            STATE.write_text(json.dumps(dict(util=util, extra=extra, baseline=baseline, at=time.time(), reset=reset, **each)))
            guard.log(f"5h {each.get('five_hour')}%  week {each.get('seven_day')}%  extra {extra}  {'stop-new' if ABORT.exists() else 'running'}")
            if extra > baseline:
                stop(f"extra usage rose {baseline} -> {extra}")
            elif util >= KILL_AT:
                stop(f"usage at {util}%")
            elif util >= STOP_NEW_AT and not ABORT.exists():
                ABORT.touch()
                guard.log(f"STOP-NEW: usage at {util}% (latched: no new jobs or rounds)")
        except Exception as e:
            guard.log(f"meter read failed: {str(e)[:120]}")
            if time.time() - last_ok > 1200:
                stop("meter unreadable for 20 min")
        time.sleep(90)


if __name__ == "__main__":
    main()
