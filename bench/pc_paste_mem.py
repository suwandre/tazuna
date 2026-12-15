"""A/B of tazuna builds on pc_large's paste screen, with each tazuna process's memory sampled through the run.

    PC_TAZUNA=0.4.11 python bench/pc_paste_mem.py OUT.jsonl CASE ROUNDS LABEL STAGE [LABEL STAGE ...]

CASE is paste64 or paste1024 (one line of 64 KiB or 1 MiB, no newlines, then a typed marker and enter). Each round runs
every stage once, in the order given. A stage holds bin/tazuna. pc_large measures the paste's echo and the peak working
set; this adds the screen process's RSS before the paste, with the paste in the box (the last sample before the engine
starts) and its peak after sending, from ps every 30 ms or so (ps itself takes most of that)."""
import json, subprocess, sys, threading, time
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent))
import pc_large

out, case, rounds = Path(sys.argv[1]), sys.argv[2], int(sys.argv[3])
stages = list(zip(sys.argv[4::2], (Path(p).resolve() for p in sys.argv[5::2])))
if case not in pc_large.PASTE or not stages:
    sys.exit(__doc__)


def sample(root, series, stop):
    exe, t0 = str(root / 'bin' / 'tazuna'), time.monotonic()
    while not stop.is_set():
        row = {}
        for line in subprocess.run(['ps', '-axo', 'rss=,command='], capture_output=True, text=True).stdout.splitlines():
            rss, cmd = line.split(None, 1)
            if cmd.split()[0] != exe:
                continue
            kind = 'engine' if ' engine ' in cmd else 'mcp' if cmd.endswith(' mcp') else 'ui'
            row[kind] = row.get(kind, 0) + int(rss) / 1024
        series.append((time.monotonic() - t0, row))
        time.sleep(.03)


with out.open('a') as f:
    for n in range(rounds):
        for label, stage in stages:
            series, stop = [], threading.Event()
            th = threading.Thread(target=sample, args=(stage, series, stop), daemon=True)
            th.start()
            try:
                r = pc_large.trial(stage, 'tazuna', case)
            except Exception as e:
                r = dict(error=f'{type(e).__name__}: {e}')
            stop.set()
            th.join()
            ui = [row['ui'] for _, row in series if 'ui' in row]
            in_box = [row['ui'] for _, row in series if 'ui' in row and 'engine' not in row]
            rec = dict(build=label, round=n + 1, case=case, **{k: r.get(k) for k in ('paste_echo_ms', 'write_ms', 'peak_work_mib', 'error')},
                       ui_first_mib=round(ui[0], 1) if ui else None, ui_in_box_mib=round(in_box[-1], 1) if in_box else None,
                       ui_peak_mib=round(max(ui), 1) if ui else None,
                       engine_peak_mib=round(max((row.get('engine', 0) for _, row in series), default=0), 1), samples=len(series))
            print(json.dumps(rec), flush=True)
            f.write(json.dumps(rec) + '\n')
            f.flush()
