"""A/B of two tazuna builds on the sustained protocol (pc_edges.Sustained), own loop on the local simulator.

    PC_TAZUNA=0.4.10 TURNS=60 python bench/pc_ab_sustained.py OUT.jsonl tazuna A STAGE_A B STAGE_B B STAGE_B A STAGE_A

Each LABEL STAGE pair is one run, in order (alternate them: ABBA). A stage holds bin/tazuna. Before each run the host has
to be quiet (under a quarter of its cores busy for 20 s); a run that pc_concurrent.Headroom stops for host load is tried
again, up to three times. Rows add the bytes written to the terminal and the load average at start and end."""
import json, sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent))
import pc_edges as edges
import pc_large

BYTES = [0]
_render = pc_large.Monitor.render
def render(self):
    BYTES[0] += len(self.tty.data)
    return _render(self)
pc_large.Monitor.render = render
_init = edges.Sustained.__init__
edges.Sustained.__init__ = lambda self, turns=int(__import__("os").environ.get("TURNS", "60")), **t: _init(self, turns=turns, **t)

out = Path(sys.argv[1])
setup = sys.argv[2]
import os, time
import pc_preflight as pc
TICKS = pc.host_clock()

def wait_quiet(limit=1800):
    # the host under a quarter of its cores for 20 s running (pc_concurrent.Headroom stops a run at 60%)
    calm, t0 = 0, time.monotonic()
    while time.monotonic() - t0 < limit:
        before = TICKS(); time.sleep(5)
        busy = pc.busy_cores(before, TICKS(), os.cpu_count())
        calm = calm + 1 if busy < .25 * os.cpu_count() else 0
        if calm >= 4:
            return round(time.monotonic() - t0)
    raise RuntimeError('host never went quiet')

def one(label, stage, attempt, waited):
    BYTES[0] = 0
    load0 = os.getloadavg()[0]
    try:
        r = edges.trial(Path(stage).resolve(), setup, 'sustained')
        return dict(label=label, setup=setup, cpu_ms=r['cpu_ms'], wakeups=r['wakeups'], seconds=r['seconds'], terminal_bytes=BYTES[0],
                    rss=[c['rss_mib'] for c in r['checkpoints']], cleared=r['cleared']['rss_mib'], remaining=r['remaining'],
                    load=[round(load0, 2), round(os.getloadavg()[0], 2)], attempt=attempt, waited_s=waited)
    except Exception as e:
        return dict(label=label, setup=setup, error=f'{type(e).__name__}: {e}', attempt=attempt, waited_s=waited)

for label, stage in zip(sys.argv[3::2], sys.argv[4::2]):
    for attempt in range(3):
        row = one(label, stage, attempt, wait_quiet())
        print(json.dumps(row), flush=True)
        with out.open('a') as f:
            f.write(json.dumps(row) + '\n')
        if 'host CPU busy' not in row.get('error', ''):
            break
