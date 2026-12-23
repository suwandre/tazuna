"""M5 Mac offline concurrency screen: python3 bench/pc_concurrent.py STAGE OUTPUT.jsonl [SETUP ...]

Stagger launches. Measure all process trees together, first idle, then during a common stream.
Resume between groups; do not mix versions or change the group list within an output file.
"""
from collections import Counter
from contextlib import ExitStack
import argparse
import json
import os
from pathlib import Path
from statistics import median
import subprocess
import sys
import threading
import time

import guard
import pc_preflight as pc
import pc_screen as screen
import pc_work as work
from pc_sim import simulate


SETUPS = (*work.INTERACTIVE, 'opencode')
COUNTS = (1, 3, 5, 10)
PROTOCOL = 'concurrent-v1'
LIMIT_MIB = 3072


BUSY_LIMIT = float(os.environ.get('PC_BUSY_LIMIT', .6))

class Headroom:
    def __init__(self):
        self.ticks = pc.host_clock()
        self.before = self.ticks()
        self.last = time.monotonic()
        self.load = []
        self.peak = 0
        self.check(0, force=True)

    def check(self, rss, force=False):
        self.peak = max(self.peak, rss)
        if rss >= LIMIT_MIB:
            raise RuntimeError('stopping: benchmark RSS cap')
        now = time.monotonic()
        if now - self.last >= 1:
            after = self.ticks()
            busy = pc.busy_cores(self.before, after, os.cpu_count())
            self.load.append(busy)
            self.last, self.before = now, after
            # 60% of the Mac's 18 cores is a busy host; on a small VM the test alone can pass it (PC_BUSY_LIMIT)
            if busy >= BUSY_LIMIT * os.cpu_count():
                raise RuntimeError('stopping: host CPU busy')
        elif not force:
            return
        if guard.PAUSE.exists() or guard.ABORT.exists() or screen.pressure() != 1:
            raise RuntimeError('stopping: paused or memory pressure')


def aggregate(clients):
    total = Counter()
    for _, tree, pid, _ in clients:
        total.update(tree.sample(pid))
    return total


def phase(samples, start, stop):
    result = work.phase(samples, start, stop)
    result['footprint_mib'] = round(median(s['footprint_mib'] for t, s in samples if start <= t <= stop), 2)
    return result


def pump(clients, budget, duration, sent=None):
    terminals = [tty for tty, *_ in clients]
    frames = {tty: [(time.monotonic(), len(tty.data))] for tty in terminals}
    samples = []
    until = time.monotonic() + duration
    while time.monotonic() < until:
        now = time.monotonic()
        if not samples or now - samples[-1][0] >= .04:
            sample = aggregate(clients)
            samples.append((now, sample))
            budget.check(sample['rss_mib'])
        if sent is not None:
            calls = [fixture.calls[0] for _, _, _, fixture in clients if fixture.calls]
            if len(calls) == len(clients):
                if not sent and all('first' in c for c in calls) and now >= max(c['first'] for c in calls) + .5:
                    for tty in terminals:
                        if not tty.raw():
                            raise ValueError('terminal echo enabled')
                        sent[tty] = time.monotonic()
                        tty.write(b'rb3p')
                if all('end' in c for c in calls) and now >= max(c['end'] for c in calls) + .6:
                    break
            if any(f.errors for _, _, _, f in clients):
                raise ValueError('unexpected simulator request')
        for tty in screen.readable(terminals, .01):
            if tty.read(0):
                frames[tty].append((time.monotonic(), len(tty.data)))
    else:
        if sent is not None:
            raise TimeoutError('missing simultaneous reply')
    return samples, frames


def shared_window(calls):
    start = max(c['first'] for c in calls)
    stop = min(c['end'] for c in calls)
    if stop - start < 1.9:
        raise ValueError('less than 1.9 s of overlapping output')
    return start, stop


def shown(tty, fixture):
    try:
        work.visible_answer(screen.display(bytes(tty.data)), fixture.answer)
    except ValueError:
        return False
    return True


def stream(clients, budget, setup):
    for tty, _, _, fixture in clients:
        if not tty.raw() or screen.MARK.decode() in screen.display(bytes(tty.data)):
            raise ValueError('composer not cleared')
        tty.write(fixture.prompt.encode())
    pump(clients, budget, .5)
    for tty, _, _, fixture in clients:
        if not tty.raw() or fixture.prompt not in screen.display(bytes(tty.data)):
            raise ValueError('prompt not displayed')
    for tty, *_ in clients:
        tty.write(b'\r')
    sent = {}
    samples, frames = pump(clients, budget, 18, sent)
    calls = [fixture.calls[0] for _, _, _, fixture in clients]
    start, stop = shared_window(calls)
    # A screen still behind 0.6 s after the last reply's end is slow, not wrong (as pc_edges.answer): up to 5 s more.
    late, ended = None, max(c['end'] for c in calls)
    while not all(shown(tty, fixture) for tty, _, _, fixture in clients):
        if time.monotonic() - ended > 5.6:
            raise ValueError('final answer mismatch')
        pump(clients, budget, .05)
        late = round(1000 * (time.monotonic() - ended))
    latencies, partial, traffic = [], 0, 0
    for tty, _, _, fixture in clients:
        fixture.check_calls()
        call = fixture.calls[0]
        if not call['stream'] or call['api'] != work.APIS.get(setup, 'chat'):
            raise ValueError('unexpected transport')
        data = bytes(tty.data)
        work.visible_answer(screen.display(data), fixture.answer)
        if tty not in sent or not start <= sent[tty] < stop:
            raise ValueError('missed typing probe')
        trace = frames[tty]
        latencies.append(work.echo_ms(data, trace, b'rb3p', sent[tty], stop))
        middle = screen.display(data[:max(n for t, n in trace if t <= (start + stop) / 2)])
        partial += 'pc-0000' in middle and 'pc-done' not in middle
        traffic += sum(n - prev for (_, prev), (t, n) in zip(trace, trace[1:]) if start <= t <= stop)
        tty.write(b'\x7f' * 4)
    return dict(stream=phase(samples, start, stop), echo_ms=latencies, partial=partial, terminal_bytes=traffic,
                overlap_s=round(stop - start, 3), late_ms=late, auxiliary=sum(len(f.auxiliary) for *_, f in clients))


def command(setup, fixture, exe, home, repo, env):
    cmd = work.command(setup, fixture, exe, home, repo, env, interactive=True)
    if setup == 'opencode':
        # --standalone also connects to its own server on a dynamic loopback port.
        cmd[:3] = pc.idle.SANDBOX
    if setup == 'omp':
        cmd.append('--no-title')  # otherwise an additional agent request breaks equivalence
    return cmd


def trial(root, setup, count):
    if setup not in SETUPS or count not in COUNTS:
        raise ValueError('unsupported group')
    budget = Headroom()
    clients = []
    barrier = threading.Barrier(count)
    result = {}
    with ExitStack() as stack:
        for _ in range(count):
            budget.check(aggregate(clients)['rss_mib'], force=True)
            exe, home, repo, env = stack.enter_context(pc.workspace(root, setup.split('-')[0]))
            fixture = stack.enter_context(simulate(defer_start=True, interactive=True, barrier=barrier, **work.TIMING))
            cmd = command(setup, fixture, exe, home, repo, env)
            tree, start = screen.Tree(), time.monotonic()
            tty, pid = stack.enter_context(screen.terminal(cmd[3:], repo, env, cmd[:3]))
            ready = screen.startup(tty, tree, pid, start, 10)
            if 'error' in ready:
                raise ValueError(ready['error'])
            clients.append((tty, tree, pid, fixture))
        # Never fork while the simulator threads are running.
        stack.callback(barrier.abort)
        for *_, fixture in clients:
            fixture.start()
        pump(clients, budget, 3)
        idle, _ = pump(clients, budget, 5)
        result['idle'] = phase(idle, idle[0][0], idle[-1][0])
        try:
            result.update(stream(clients, budget, setup))
        except (ValueError, TimeoutError) as e:
            result['stream_error'] = str(e)
        for tty, tree, pid, _ in clients:
            if screen.shutdown(tty, pid)['exit_ms'] is None:
                raise ValueError('shutdown timeout')
    time.sleep(.3)
    result['remaining'] = sum(len(tty.io.left) if screen.WINDOWS else tree.remaining() for tty, tree, _, _ in clients)
    # Linux: recorded, and the next check_staging ends it (omp's worker, Cline's hub); Windows: its job did; the Mac stops
    if result['remaining'] and sys.platform == 'darwin':
        raise RuntimeError('stopping: observed a surviving process')
    result.update(sampled_peak_mib=round(budget.peak, 2), busiest_cores=max(budget.load, default=None))
    return result


def eligible(rows, setup, count, repetition):
    if count == 1:
        return True
    previous = rows.get((setup, COUNTS[COUNTS.index(count) - 1], repetition))
    if not previous or previous.get('error') or previous.get('stream_error'):
        return False
    return previous['sampled_peak_mib'] * count / previous['count'] < LIMIT_MIB * .9


def run(root, output, setups, *, rounds=3):
    if not setups or len(setups) != len(set(setups)) or set(setups) - set(SETUPS):
        raise ValueError('expected distinct supported setups')
    screen.check_staging(root)
    screen.check_clock()
    versions = work.setup_versions(root, setups)
    rows = {}
    if output.exists():
        for row in map(json.loads, output.read_text().splitlines()):
            if (row['protocol'] != PROTOCOL or row['timing'] != work.TIMING or
                    versions.get(row['setup']) != row['version']):
                raise ValueError('changed setup or protocol; use a new file')
            rows[row['setup'], row['count'], row['run']] = row
    with output.open('a') as out:
        for run_id in range(1, rounds + 1):
            shift = (run_id - 1) * len(setups) // 3
            for count in COUNTS:
                for setup in setups[shift:] + setups[:shift]:
                    key = setup, count, run_id
                    if key in rows or not eligible(rows, *key):
                        continue
                    screen.check_staging(root)
                    row = dict(setup=setup, version=versions[setup], protocol=PROTOCOL, timing=work.TIMING,
                               count=count, run=run_id, power=screen.power_source())
                    try:
                        row.update(trial(root, setup, count))
                        if screen.power_source() != row['power']:
                            row['error'] = 'power source changed'
                    except (ValueError, OSError, EOFError, subprocess.SubprocessError) as e:
                        row['error'] = str(e)
                    screen.check_staging(root)
                    rows[key] = row
                    print(json.dumps(pc.stamp(row)), file=out, flush=True)
                    print(*key, row.get('error') or row.get('stream_error') or 'ok', flush=True)


def main(args):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('stage', type=Path)
    parser.add_argument('output', type=Path)
    parser.add_argument('setups', nargs='*')
    parser.add_argument('--rounds', type=int, choices=(1, 2, 3), default=3)
    opts = parser.parse_args(args)
    if sys.platform not in ('darwin', 'linux', 'win32') or not (opts.stage / 'bin').is_dir():
        parser.error('requires macOS and a staging directory with bin/')
    run(opts.stage.resolve(), opts.output, opts.setups or list(SETUPS), rounds=opts.rounds)


if __name__ == '__main__':
    main(sys.argv[1:])
