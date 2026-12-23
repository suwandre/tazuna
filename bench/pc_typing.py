"""100 single-key input probes per phase: python3 bench/pc_typing.py STAGE OUTPUT.jsonl [SETUP ...]"""
from pathlib import Path
import random
import re
import sys
import time

import pc_concurrent as concurrent
from pc_large import Monitor
import pc_preflight as pc
import pc_screen as screen
import pc_sim as sim
import pc_work as work


TIMING = dict(delay=12, chunks=201, interval=.06)
SEED = 'keystart'
KEYS = ''.join(random.Random(49).choices('abcdefghijkmnoprstuvwxyz', k=100))


def press(m, text):
    # Check the suffix of the growing draft, not a raw byte match: a TUI can
    # move the cursor or change colour between adjacent keys.
    if not m.tty.raw():
        raise ValueError('terminal echo enabled')
    sent = time.monotonic()
    m.tty.write(text[-1:].encode())
    while time.monotonic() - sent < 1:
        if m.tty.read(.01):
            arrived = time.monotonic()
            if text[-8:] in re.sub(r'[\s│]', '', m.render()):
                return sent, arrived
        m.sample()
    raise TimeoutError('missing key echo')


def typing(m, fixture, phase):
    m.send(SEED.encode())
    if SEED not in m.drain(.2):
        raise ValueError('draft not visible during ' + phase)
    text = SEED
    times = []
    for key in KEYS:
        text += key
        m.sample()
        if m.tty.data:
            m.render()
        sent, arrived = press(m, text)
        times.append(round(1000 * (arrived - sent), 3))
        while time.monotonic() < sent + .08:
            m.tty.read(sent + .08 - time.monotonic())
    if phase != 'idle':
        call = fixture.calls[0]
        if (phase == 'wait' and 'first' in call) or (phase == 'stream' and 'end' in call):
            raise ValueError('input probes exceeded ' + phase)
    m.send(b'\x7f' * len(text))
    if SEED in m.drain(.4):
        raise ValueError('draft not cleared after ' + phase)
    return times


def wait_for(m, fixture, key):
    until = time.monotonic() + 16
    while not fixture.calls or key not in fixture.calls[0]:
        if fixture.errors or time.monotonic() > until:
            raise ValueError('missing phase: ' + key)
        m.sample()
        m.tty.read(.01)
    m.render()


def exercise(tty, tree, pid, fixture, budget):
    fixture.start()
    m = Monitor(tty, tree, pid, budget)
    if screen.MARK.decode() in m.drain(.4):
        raise ValueError('composer not cleared')
    timings = {'idle': typing(m, fixture, 'idle')}
    m.submit(fixture.prompt)
    for phase, key in [('wait', 'start'), ('stream', 'first')]:
        wait_for(m, fixture, key)
        timings[phase] = typing(m, fixture, phase)
    partial = 'pc-0000' in m.render()
    wait_for(m, fixture, 'end')
    work.visible_answer(m.drain(.5), fixture.answer)
    fixture.check_calls()
    return {'echo_ms': timings, 'partial': partial}


def trial(root, setup):
    budget = concurrent.Headroom()
    with pc.workspace(root, setup.split('-')[0]) as (exe, home, repo, env), sim.simulate(
            interactive=True, defer_start=True, **TIMING) as fixture:
        cmd = concurrent.command(setup, fixture, exe, home, repo, env)
        row = screen.launch(cmd[3:], repo, env, False, sandbox=cmd[:3],
                            exercise=lambda tty, tree, pid: exercise(tty, tree, pid, fixture, budget))
        if row.get('error'):
            raise ValueError(row['error'])
        fixture.check_calls()
        call = fixture.calls[0]
        if call['api'] != work.APIS.get(setup, 'chat') or not call['stream']:
            raise ValueError('unexpected transport')
        if (row['remaining'] and not screen.WINDOWS) or row['exit_ms'] is None:
            raise ValueError('unclean shutdown')
        return dict(echo_ms=row['echo_ms'], partial=row['partial'], host_busy_cores=row['host_busy_cores'],
                    wait_s=round(call['first'] - call['start'], 3), stream_s=round(call['end'] - call['first'], 3))


def main(args):
    if sys.platform not in ('darwin', 'linux', 'win32') or len(args) < 2 or not (Path(args[0]) / 'bin').is_dir():
        sys.exit(__doc__)
    root = Path(args[0]).resolve()
    setups = args[2:] or list(concurrent.SETUPS)
    if len(setups) != len(set(setups)) or set(setups) - set(concurrent.SETUPS):
        sys.exit('choose distinct supported setups: ' + ', '.join(concurrent.SETUPS))
    work.run_matrix(root, Path(args[1]), setups, 'typing-v1', TIMING, (False,), lambda setup, _: trial(root, setup))


if __name__ == '__main__':
    main(sys.argv[1:])
