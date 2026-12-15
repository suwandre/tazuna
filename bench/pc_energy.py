"""Mac energy: python3 bench/pc_energy.py [--battery | --active] [--rounds N] STAGE OUTPUT.jsonl [CLI ...]

The OS process energy estimate and the laptop battery meter are separate experiments.
No elevated privileges. Do not change display, power or sleep settings during a round.
"""
import argparse
import json
import os
from pathlib import Path
import plistlib
import re
import subprocess
import sys
import time

from pc_concurrent import Headroom, SETUPS, command
from pc_mac import EnergyTree
from pc_sim import simulate
import pc_preflight as pc
import pc_screen as screen
import pc_work as work


CLIS = ('tazuna', 'claude', 'pi', 'codex', 'freehand', 'opencode')
PROTOCOL = 'idle-energy-v1'
FLOOR = 45


def battery():
    # Keep only aggregate counters. The registry record also contains device identifiers.
    raw = plistlib.loads(subprocess.check_output(['ioreg', '-ar', '-c', 'AppleSmartBattery'], timeout=5))[0]
    if raw['ExternalConnected'] or raw['IsCharging']:
        raise RuntimeError('not discharging on battery; stop the round')
    level = raw['CurrentCapacity']
    if not FLOOR < level <= 100:
        raise RuntimeError('battery reserve reached or unknown level')
    data = raw['PowerTelemetryData']
    return dict(percent=level, stamp=raw['UpdateTime'], count=data['SystemLoadAccumulatorCount'],
                load=data['AccumulatedSystemLoad'], errors=data['PowerTelemetryErrorCount'])


def input_idle():
    # Time only; never read, record or synthesize any system keyboard or mouse events.
    rows = subprocess.check_output(['ioreg', '-r', '-c', 'IOHIDSystem'], timeout=5)
    found = re.search(rb'"HIDIdleTime" = (\d+)', rows)
    if not found:
        raise RuntimeError('cannot check user inactivity')
    return int(found[1]) / 1e9


def system_watts(before, after, elapsed):
    count = after['count'] - before['count']
    delta = after['load'] - before['load']
    seconds = after['stamp'] - before['stamp']
    if (not 55 <= count <= 65 or abs(seconds - count) > 2 or abs(elapsed - seconds) > 4
            or delta <= 0 or before['errors'] != after['errors']):
        raise ValueError('stale, interrupted or invalid battery interval')
    # On this Mac, one accumulated SystemLoad (mW) reading per second.
    return round(delta / count / 1000, 4)


def process_metrics(samples, elapsed):
    energy = work.energy_metrics(samples[0], samples[-1], elapsed)
    metrics = screen.idle_metrics(samples, elapsed, 0)
    return dict(seconds=round(elapsed, 3), cpu_pct=metrics['cpu_pct'], rss_mib=metrics['rss_mib'],
                interrupt_wakes_s=round(metrics['idle_interrupt_wakes'] / elapsed, 3), **energy)


def check_energy():
    tree = EnergyTree()
    before = tree.sample(os.getpid())['energy_nj']
    end = time.process_time() + .05
    while time.process_time() < end:
        pass
    if tree.sample(os.getpid())['energy_nj'] <= before:
        raise RuntimeError('no working ri_energy_nj counter')


def quiet_reason(elapsed, idle, load, gap):
    if idle < elapsed + 5:
        return 'input near or during window'
    if gap > 2:
        return 'sampler stalled'
    if not load or max(load) > 3 or sum(load) / len(load) > 2:
        return 'background load'
    return None


def observe(tty, tree, pid, budget, meter):
    def drain(seconds):
        stop = time.monotonic() + seconds
        while time.monotonic() < stop:
            tty.read(stop - time.monotonic())

    for _ in range(5):
        drain(1)
        budget.check(tree.sample(pid)['rss_mib'])
    if screen.MARK.decode() in screen.display(bytes(tty.data)):
        raise ValueError('marker not cleared')
    last = battery()
    if meter:
        # Wait for the first fresh boundary after startup. Never charge the prior
        # minute (or launching the client) to this idle window.
        deadline = time.monotonic() + 85
        while time.monotonic() < deadline:
            drain(2)
            budget.check(tree.sample(pid)['rss_mib'])
            current = battery()
            if current['count'] > last['count']:
                last = current
                break
        else:
            raise RuntimeError('battery telemetry did not advance')
    ticks = pc.host_clock()
    previous = ticks()
    start = prev = time.monotonic()
    samples = [tree.sample(pid)]
    load, gap = [], 0
    next_check = start + 2
    while True:
        drain(.5)
        now = time.monotonic()
        gap = max(gap, now - prev)
        prev = now
        samples.append(tree.sample(pid))
        budget.check(samples[-1]['rss_mib'])
        if now >= next_check:
            current = ticks()
            load.append(pc.busy_cores(previous, current, os.cpu_count()))
            previous, next_check = current, now + 2
            if meter:
                after = battery()
                if after['count'] != last['count']:
                    break
        if not meter and now - start >= 30:
            after = battery()
            break
        if now - start > 85:
            raise RuntimeError('missing battery boundary')
    elapsed = now - start
    result = process_metrics(samples, elapsed)
    result.update(mean_cores=round(sum(load) / len(load), 3), max_cores=max(load),
                  quiet_exclusion=quiet_reason(elapsed, input_idle(), load, gap), battery_percent=after['percent'])
    if meter:
        result['system_w'] = system_watts(last, after, elapsed)
        result['meter_samples'] = after['count'] - last['count']
    return result


def trial(root, name, meter):
    budget = Headroom()
    battery()
    # The control also has a PTY, libproc sampling and the same meter polling.
    with pc.workspace(root, 'tazuna' if name == 'control' else name) as (exe, home, repo, env):
        cmd = ['/bin/sleep', '240'] if name == 'control' else [str(exe), *pc.profile(name, home, repo, env)]
        tree = EnergyTree()
        with screen.terminal(cmd, repo, env, pc.idle.SANDBOX) as (tty, pid):
            if name != 'control':
                ready = screen.startup(tty, tree, pid, time.monotonic(), 12)
                if ready.get('error'):
                    raise ValueError(ready['error'])
            result = observe(tty, tree, pid, budget, meter)
            if screen.shutdown(tty, pid)['exit_ms'] is None:
                raise ValueError('shutdown timeout')
        time.sleep(.3)
        if tree.remaining():
            raise RuntimeError('surviving benchmark process')
        return result


class ActiveTree(EnergyTree):
    def __init__(self):
        super().__init__()
        self.budget = Headroom()
        self.last = None
        self.gap = 0

    def sample(self, pid):
        now = time.monotonic()
        if self.last is not None:
            self.gap = max(self.gap, now - self.last)
        self.last = now
        sample = super().sample(pid)
        self.budget.check(sample['rss_mib'])
        return sample


def active_trial(root, name):
    battery()
    with pc.workspace(root, name.split('-')[0]) as (exe, home, repo, env), simulate(
            defer_start=True, interactive=True, delay=5, chunks=101, interval=.05) as fixture:
        cmd = command(name, fixture, exe, home, repo, env)
        tree = ActiveTree()
        start = time.monotonic()
        row = screen.launch(cmd[3:], repo, env, False, sandbox=cmd[:3],
                            exercise=lambda tty, _, pid: work.exercise(tty, tree, pid, fixture))
        elapsed = time.monotonic() - start
        if row.get('error') or row['remaining'] or row['exit_ms'] is None or tree.remaining():
            raise ValueError('interactive startup or shutdown failed')
        fixture.check_calls()
        call = fixture.calls[0]
        if not call['stream'] or call['api'] != work.APIS.get(name, 'chat'):
            raise ValueError('unexpected transport')
        if abs(call['first'] - call['start'] - 5) > .1 or abs(call['end'] - call['first'] - 5) > .1:
            raise ValueError('missed phase timing')
        load = tree.budget.load
        return dict(wait=row['wait'], stream=row['stream'], partial=row['partial_text'],
                    battery_percent=battery()['percent'], mean_cores=round(sum(load) / len(load), 3),
                    max_cores=max(load), quiet_exclusion=quiet_reason(elapsed, input_idle(), load, tree.gap))


def order(names, number, meter):
    if meter:
        pair = ['control', names[0]]
        return pair if number % 2 else pair[::-1]
    offset = (number - 1) % len(names)
    return names[offset:] + names[:offset]


def main(args):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('stage', type=Path)
    parser.add_argument('output', type=Path)
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument('--battery', action='store_true', help='paired whole-Mac control and one CLI')
    modes.add_argument('--active', action='store_true', help='local simulated wait and stream')
    parser.add_argument('--rounds', type=int, choices=range(1, 11), default=3)
    parser.add_argument('names', nargs='*')
    opts = parser.parse_args(args)
    supported = SETUPS if opts.active else CLIS
    names = opts.names or (['tazuna'] if opts.battery else list(supported))
    root = opts.stage.resolve()
    if sys.platform != 'darwin' or not (root / 'bin').is_dir():
        parser.error('requires a Mac and staged bin/')
    if (len(set(names)) != len(names) or set(names) - set(supported) or (opts.battery and len(names) != 1)):
        parser.error('choose distinct supported CLIs, exactly one for --battery')
    screen.check_staging(root)
    screen.check_clock()
    check_energy()
    battery()
    versions = work.setup_versions(root, names)
    mode = 'active' if opts.active else 'battery' if opts.battery else 'process'
    done = set()
    if opts.output.exists():
        for row in map(json.loads, opts.output.read_text().splitlines()):
            if row['protocol'] != PROTOCOL or row['mode'] != mode or row['versions'] != versions:
                raise ValueError('changed protocol, mode or versions; start a new file')
            done.add((row['run'], row['setup']))
    with opts.output.open('a') as out:
        for number in range(1, opts.rounds + 1):
            for name in order(names, number, opts.battery):
                if (number, name) in done:
                    continue
                screen.check_staging(root)
                row = dict(protocol=PROTOCOL, mode=mode, setup=name, versions=versions, run=number)
                if opts.active:
                    row.update(active_trial(root, name))
                    values = (row['wait']['process_mw'], row['stream']['process_mw'])
                else:
                    row.update(trial(root, name, opts.battery))
                    values = (row['process_mw'],)
                screen.check_staging(root)
                print(json.dumps(row), file=out, flush=True)
                print(number, name, *values, 'mW', row.get('system_w'), row['quiet_exclusion'] or 'quiet', flush=True)


if __name__ == '__main__':
    main(sys.argv[1:])
