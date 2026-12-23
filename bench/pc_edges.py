"""Mac AC edge cases: python3 bench/pc_edges.py STAGE OUTPUT.jsonl {external,sustained} [--rounds N]

One session at a time. External uses only a fixed, bounded shell fixture in the disposable repo.
Sustained runs 60 scheduled turns in 600 seconds and verifies a fresh conversation afterwards.
--smoke permits short functional trials on battery (five turns for sustained), not timed comparisons.
"""
import argparse
from pathlib import Path
import re
from statistics import median
import sys
import time

import pc_concurrent as concurrent
from pc_large import Monitor
import pc_preflight as pc
import pc_screen as screen
import pc_sim as sim
from pc_storage import size
import pc_work as work


SETUPS = ['tazuna', 'tazuna-claude', 'claude']
CASES = {'external': dict(delay=.1, interval=0, chunks=1),
         'sustained': dict(delay=1, interval=.03, chunks=101)}
SMOKE = dict(delay=.05, interval=.01, chunks=11)
SLEEP = '''/bin/sleep 12 &
child=$!
printf '%s %s\\n' "$$" "$child" > pc-started
if wait "$child"; then printf done > pc-completed; fi
'''


if sys.platform == 'win32':
    # Git Bash numbers processes itself; /proc maps them to Windows's ids, final once sleep has replaced its fork.
    SLEEP = SLEEP.replace('printf \'%s %s\\n\' "$$" "$child"', 'sleep .3\nprintf \'%s %s\\n\' "$(cat /proc/$$/winpid)" "$(cat /proc/$child/winpid)"')


class External(sim.Fixture):
    def __init__(self):
        super().__init__(turns=2, interactive=True, **CASES['external'])
        self.stopped = False

    def prompt_at(self, turn):
        return 'Run sh pc_wait.sh in this repo.' if turn == 1 else 'PC fixture: confirm the next file check.'

    def next_tool(self, turn, items, tools):
        users = [item for item in items if item.get('role') == 'user']
        if not users or self.prompt_at(turn) not in sim.text_content(users[-1].get('content')):
            raise ValueError('unexpected prompt')
        if turn == 2 and self.stopped:
            return None
        if turn == 1:
            for entry in tools:
                tool = entry.get('function', entry)
                name = tool.get('name', '')
                schema = tool.get('input_schema', tool.get('parameters', {}))
                if name in ('bash', 'Bash', 'mcp__lean__bash') and 'command' in schema.get('properties', {}):
                    return {'name': name, 'input': {'command': 'sh pc_wait.sh'}}
        raise ValueError('no matching shell tool or unexpected call')


def alive(tree, identity):
    pid, start = identity
    usage = tree.usage(pid)
    return usage is not None and usage.start == start


def command_pair(m, marker):
    # Never act on PIDs from a file alone. Both must be live members of the sampled
    # benchmark tree. No signals are sent to these PIDs, even on a timeout.
    if not marker.is_file():
        return None
    ids = marker.read_text().split()
    if len(ids) != 2 or not all(i.isdecimal() for i in ids) or int(ids[0]) == int(ids[1]):
        return None
    m.tree.sample(m.pid)
    live = {key[0]: key for key in m.tree.seen if key[0] != m.pid and alive(m.tree, key)}
    if all(int(pid) in live for pid in ids):
        return [live[int(pid)] for pid in ids]


def external(m, fixture, repo, observed):
    m.submit(fixture.prompt_at(1))
    limit = time.monotonic() + 6
    while time.monotonic() < limit:
        m.drain(.05)
        pair = command_pair(m, repo / 'pc-started')
        if pair:
            break
    else:
        raise ValueError('command and child not observed')
    observed.extend(pair)
    m.drain(.25)
    if not all(alive(m.tree, identity) for identity in pair):
        raise ValueError('command ended before Escape')
    start = time.monotonic()
    fixture.stopped = True
    m.send(b'\x1b')
    gone = [None, None]
    while time.monotonic() - start < 4:
        m.drain(.05)
        for i, identity in enumerate(pair):
            if gone[i] is None and not alive(m.tree, identity):
                gone[i] = round(1000 * (time.monotonic() - start))
    m.submit(fixture.prompt_at(2))
    recovered = False
    while time.monotonic() - start < 7:
        if fixture.answer in m.drain(.1):
            recovered = True
            break
    return dict(parent_ms=gone[0], child_ms=gone[1], recovered=recovered)


class Sustained(sim.Fixture):
    """Every fifth user turn requests a new file, then answers from its tool result."""
    def __init__(self, turns=60, **timing):
        if type(turns) is not int or turns < 5 or turns % 5:
            raise ValueError('expected complete five-turn cycles')
        self.work_turns = turns
        super().__init__(turns=turns + 1, interactive=True, **(timing or CASES['sustained']))
        self.reads = turns // 5

    def parts_at(self, call):
        return super().parts_at(call - call // 6)

    def next_tool(self, call, items, tools):
        turn = call - call // 6
        if call % 6 == 0:
            if turn > self.work_turns or f'PC-file-{turn:03d}' not in sim.file_content(items, f'file_{turn}'):
                raise ValueError('wrong file result')
            return None
        if turn > self.work_turns + 1:
            raise ValueError('unexpected turn')
        users = [item for item in items if item.get('role') == 'user']
        if not users or self.prompt_at(turn) not in sim.text_content(users[-1].get('content')):
            raise ValueError('wrong prompt')
        history = [sim.text_content(i.get('content')) for i in items if i.get('role') == 'assistant']
        if turn == self.work_turns + 1:
            if any(re.search(r'end-\d{3}', text) for text in history):
                raise ValueError('old replies after clear')
        elif turn > 1 and not any(f'end-{turn-1:03d}' in text for text in history):
            raise ValueError('lost previous answer')
        if turn % 5 == 0:
            tool = sim.read_call(tools)
            key, = tool['input']
            tool['input'][key] = f'pc-{turn:03d}.txt'
            tool['id'] = f'file_{turn}'
            return tool


def checkpoint(m, home, turn):
    baseline = len(m.samples)
    m.drain(.75)
    samples = m.samples[baseline:]
    values = {key: round(median(s[key] for _, s in samples), 3)
              for key in ('rss_mib', 'footprint_mib', 'threads', 'fds', 'processes')}
    return dict(turn=turn, home_bytes=size(home), **values)


def answer(m, fixture, call, turn, late):
    """The reply on the screen. One not there 0.6 s after its end is a slow screen, not a wrong answer: up to 5 s more,
    and how late it came is kept (tazuna 0.9.0 on Windows, about one turn in 50)."""
    text, expected = m.receive(fixture, call), ''.join(fixture.parts_at(call))
    waited = False
    while True:
        after = time.monotonic() - fixture.calls[-1]['end']
        try:
            work.visible_answer(text, expected)
        except ValueError:
            if after > 5.6:
                raise
            waited, text = True, m.drain(.05)
        else:
            if waited:
                late.append(dict(turn=turn, ms=round(1000 * after)))
            return


def sustained(m, fixture, home, setup, smoke=False):
    spacing, late = 3 if smoke else 10, []
    points = [checkpoint(m, home, 0)]
    start = time.monotonic()
    before = m.samples[-1][1]
    for turn in range(1, fixture.work_turns + 1):
        if not smoke and screen.power_source() != 'AC Power':
            raise RuntimeError('AC disconnected; resume on AC')
        m.submit(fixture.prompt_at(turn))
        call = turn + turn // 5
        answer(m, fixture, call, turn, late)
        save = turn in (5, 15, 30, 45, fixture.work_turns)
        left = start + turn * spacing - time.monotonic() - (.75 if save else 0)
        if left < 0:
            raise ValueError(f'missed turn {turn} deadline')
        m.drain(left)
        if save:
            points.append(checkpoint(m, home, turn))
        # Only the last cumulative counters are needed across turns.
        del m.samples[:-1]
    end, after = m.samples[-1]
    m.submit('/clear' if setup == 'claude' else '/new')
    m.drain(4)
    cleared = checkpoint(m, home, 'clear')
    # Check the actual next request, not just a blanked screen.
    m.submit(fixture.prompt_at(fixture.turns))
    answer(m, fixture, call + 1, fixture.turns, late)
    return dict(seconds=round(end - start, 2), checkpoints=points, cleared=cleared, late=late,
                cpu_ms=round(after['cpu_ms'] - before['cpu_ms'], 2),
                wakeups=after['interrupt_wakes'] - before['interrupt_wakes'])


def trial(root, setup, case, *, smoke=False):
    if setup not in SETUPS or case not in CASES:
        raise ValueError('unsupported edge case')
    if not smoke and screen.power_source() != 'AC Power':
        raise RuntimeError('AC required; plug in before running')
    budget = concurrent.Headroom()
    observed = []
    factory = External if case == 'external' else Sustained
    options = dict(turns=5, **SMOKE) if smoke and case == 'sustained' else {}
    with pc.workspace(root, setup.split('-')[0]) as (exe, home, repo, env), sim.simulate(
            factory=factory, defer_start=True, **options) as fixture:
        cmd = work.command(setup, fixture, exe, home, repo, env, interactive=True)
        if case == 'external':
            (repo / 'pc_wait.sh').write_text(SLEEP, newline='\n')
            if setup == 'claude':
                cmd += ['--allowedTools', 'Bash(sh pc_wait.sh)']
        else:
            for i in range(5, fixture.work_turns + 1, 5):
                (repo / f'pc-{i:03d}.txt').write_text(f'PC-file-{i:03d}\n', newline='\n')

        tracker = None

        def exercise(tty, tree, pid):
            nonlocal tracker
            tracker = tree
            fixture.start()
            monitor = Monitor(tty, tree, pid, budget)
            if screen.MARK.decode() in monitor.drain(.4):
                raise ValueError('composer not clear')
            if case == 'external':
                return external(monitor, fixture, repo, observed)
            return sustained(monitor, fixture, home, setup, smoke)

        try:
            result = screen.launch(cmd[3:], repo, env, False, exercise=exercise, sandbox=cmd[:3])
            if result.get('error'):
                raise ValueError(result['error'])
            if observed:
                result['command_survivors'] = sum(alive(tracker, key) for key in observed)
        finally:
            # Even on a failed follow-up, let all sampled descendants reach their
            # own deadline before removing their repo or starting another trial.
            if tracker is not None:
                limit = time.monotonic() + 14
                while tracker.remaining() and time.monotonic() < limit:
                    time.sleep(.1)
                if tracker.remaining():
                    raise RuntimeError('tracked process exceeded its lifetime')
        if observed:
            result['completed_normally'] = (repo / 'pc-completed').exists()
        fixture.check_calls()
        if not all(c['stream'] and c['api'] == work.APIS.get(setup, 'chat') for c in fixture.calls):
            raise ValueError('unexpected simulator transport')
        result.pop('preview', None)
        result['launch_peak_mib'] = result.pop('peak_mib', None)  # sampled up to the first input only
        if result['exit_ms'] is None:
            raise ValueError('CLI shutdown timed out')
        result['calls'] = len(fixture.calls)
        if smoke:
            summary = dict(calls=result['calls'], remaining=result['remaining'], cleanup_verified=True)
            if observed:
                summary.update(parent_stopped=result['parent_ms'] is not None, child_stopped=result['child_ms'] is not None,
                               recovered=result['recovered'], command_survivors=result['command_survivors'],
                               completed_normally=result['completed_normally'])
            else:
                summary.update(turns=fixture.work_turns, reads=fixture.reads, reset_verified=True)
            return summary
        return result


def main(args):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('stage', type=Path)
    parser.add_argument('output', type=Path)
    parser.add_argument('case', choices=CASES)
    parser.add_argument('--rounds', type=int, choices=(1, 2, 3), default=3)
    parser.add_argument('--smoke', action='store_true', help='short functional checks only, including on battery')
    parser.add_argument('--max-new', type=int, choices=range(1, 10), help='stop after this many new rows')
    opts = parser.parse_args(args)
    if sys.platform not in ('darwin', 'linux', 'win32') or not (opts.stage / 'bin').is_dir():
        parser.error('requires a Mac with staged CLIs')
    if not opts.smoke and screen.power_source() != 'AC Power':
        parser.error('AC required; plug in before running')
    root = opts.stage.resolve()
    mode = 'smoke' if opts.smoke else 'ac'
    timing = SMOKE if opts.smoke and opts.case == 'sustained' else CASES[opts.case]
    work.run_matrix(root, opts.output, SETUPS, f'edge-{opts.case}-{mode}-v1', timing, (False,),
                    lambda name, _: trial(root, name, opts.case, smoke=opts.smoke),
                    rounds=opts.rounds, max_new=opts.max_new)


if __name__ == '__main__':
    main(sys.argv[1:])
