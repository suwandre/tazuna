"""Offline AC-only Mac validation: python3 bench/pc_ac.py [--rounds N] STAGE OUTPUT.jsonl CASE [SETUP ...]

Use separate files for cancel, session and idle. Stops on unplug; resume between trials.
"""
import argparse
from pathlib import Path
import re
import sys
import time

import pc_concurrent as concurrent
from pc_large import Monitor
import pc_preflight as pc
import pc_screen as screen
import pc_sim as sim
import pc_work as work


TIMING = {'cancel': dict(delay=.2, interval=.04, chunks=151),
          'session': dict(delay=2, interval=.03, chunks=101),
          'idle': dict(settle=5, seconds=30)}
IDLE = pc.native(('tazuna', 'claude', 'codex', 'pi', 'freehand', 'maki', 'dirge', 'omp', 'opencode'))
READERS = ('tazuna', 'tazuna-claude', 'claude', 'pi', 'opencode')


class Cancel(sim.Fixture):
    def __init__(self):
        super().__init__(interactive=True, turns=2, **TIMING['cancel'])
        self.interrupt = None

    def parts_at(self, turn):
        return super().parts_at(turn) if turn == 1 else ['pc-recovered']

    def previous_reply(self, turn, items):
        # The first request must be in flight when interrupted. Clients may drop
        # partial turns from history, but the exact new prompt is still required.
        return self.interrupt is not None

    def disconnected(self, call):
        if self.interrupt is not None and self.calls and call is self.calls[0]:
            call['disconnect'] = time.monotonic()
        else:
            super().disconnected(call)

    def check_calls(self):
        if self.errors or len(self.calls) != 2 or 'end' not in self.calls[1]:
            raise ValueError('missing or unexpected recovery call')
        if not self.interrupt or 'first' not in self.calls[0] or self.calls[1]['start'] < self.interrupt:
            raise ValueError('invalid interrupt timing')


def cancel(m, fixture):
    m.submit(fixture.prompt_at(1))
    until = time.monotonic() + 10
    while time.monotonic() < until:
        text = m.drain(.02)
        if fixture.calls and 'first' in fixture.calls[0] and time.monotonic() - fixture.calls[0]['first'] >= 1:
            break
    else:
        raise TimeoutError('no stream to interrupt')
    first = fixture.calls[0]
    if first['kind'] != 'answer' or 'end' in first or fixture.errors:
        raise ValueError('no live reply at interrupt')
    fixture.interrupt = time.monotonic()
    m.send(b'\x1b')
    m.drain(.5)
    m.submit(fixture.prompt_at(2))
    # Keep the terminal open past the original deadline, so normal shutdown
    # cannot be mistaken for the cancellation of the first request.
    deadline = first['first'] + 6
    while time.monotonic() < deadline + .7:
        m.drain(.1)
    final = m.drain(.3)
    fixture.check_calls()
    work.visible_answer(final, fixture.answer)
    if 'disconnect' not in first and 'end' not in first:
        raise ValueError('first request still pending')
    disconnected = first.get('disconnect')
    return dict(partial_visible='pc-0000' in text, old_tail_visible='end-001' in final,
                early_close=disconnected is not None and disconnected < deadline,
                disconnect_ms=round((disconnected - fixture.interrupt)*1000, 1) if disconnected else None,
                followup_before_deadline=fixture.calls[1]['end'] < deadline,
                followup_ms=round((fixture.calls[1]['start'] - fixture.interrupt)*1000, 1))


class Session(sim.Fixture):
    """Three prompts, one local read. Call 2 requests the read; call 3 returns the diff."""
    def __init__(self):
        super().__init__(interactive=True, turns=3, **TIMING['session'])
        self.reads = 1

    def parts_at(self, turn):
        if turn == 3:
            return ['```diff\n'] + [f'{"-" if n < 50 else "+"}value{n:03d} = {n}\n' for n in range(100)] + ['```']
        return super().parts_at(turn)

    def next_tool(self, turn, items, tools):
        if turn == 3:
            if not sim.returned_file(items):
                raise ValueError('missing file contents')
            return None
        if turn == 4:
            if not self.matches_prompt(3, sim.text_content(items[-1].get('content'))):
                raise ValueError('missing final prompt')
            if not any(i.get('role') == 'assistant' and ''.join(self.parts_at(3)) in sim.text_content(i.get('content')) for i in items):
                raise ValueError('missing diff in history')
            return None
        if turn > 4:
            raise ValueError('extra request')
        super().next_tool(turn, items, tools)
        return self.read_tool(tools) if turn == 2 else None


def session(m, fixture):
    before = m.tty.count
    m.sample()
    m.drain(5)
    for turn, call in [(1, 1), (2, 3), (3, 4)]:
        m.submit(fixture.prompt_at(turn))
        text = m.receive(fixture, call)
        if call == 3:
            if 'value099' not in text:
                raise ValueError('missing diff tail')
            m.send(b'\x1b[5~')
            earlier = m.drain(.5)
            m.send(b'\x1b[6~')
            visible_rows = re.findall(r'value(\d{3})', text)
            scrolled_rows = re.findall(r'value(\d{3})', earlier)
            if not scrolled_rows or min(scrolled_rows) >= min(visible_rows) or 'value099' not in m.drain(.5):
                raise ValueError('page cycle not observed')
        else:
            work.visible_answer(text, ''.join(fixture.parts_at(call)))
        m.drain(2)
    fixture.check_calls()
    m.drain(8)
    first, last = m.samples[0], m.samples[-1]
    elapsed = last[0] - first[0]
    metrics = screen.idle_metrics([s for _, s in m.samples], elapsed, m.tty.count - before)
    return dict(seconds=round(elapsed, 2), cpu_ms=round(metrics['idle_cpu_ms'], 2),
                peak_mib=round(m.budget.peak, 2), final_mib=round(last[1]['rss_mib'], 2),
                terminal_bytes=metrics['terminal_bytes'], wakeups=metrics['idle_interrupt_wakes'],
                disk_read=metrics['idle_read'], disk_written=metrics['idle_written'])


def idle(tty, tree, pid, budget):
    m = Monitor(tty, tree, pid, budget)
    if screen.MARK.decode() in m.drain(5):
        raise ValueError('input not cleared')
    start = time.monotonic()
    count = tty.count
    samples = [tree.sample(pid)]
    while time.monotonic() - start < 30:
        until = min(start + 30, time.monotonic() + .25)
        while time.monotonic() < until:
            tty.read(until - time.monotonic())
        samples.append(tree.sample(pid))
        budget.check(samples[-1]['rss_mib'])
    return screen.idle_metrics(samples, time.monotonic() - start, tty.count - count)


def trial(root, setup, case):
    if screen.power_source() != 'AC Power':
        raise RuntimeError('AC disconnected; resume after plugging in')
    budget = concurrent.Headroom()
    with pc.workspace(root, setup.split('-')[0]) as (exe, home, repo, env):
        if case == 'idle':
            cmd = [*pc.argv(exe), *pc.profile(setup, home, repo, env)]
            result = screen.launch(cmd, repo, env, False, exercise=lambda tty, tree, pid: idle(tty, tree, pid, budget))
        else:
            with sim.simulate(defer_start=True, factory=Cancel if case == 'cancel' else Session) as fixture:
                cmd = concurrent.command(setup, fixture, exe, home, repo, env)
                def exercise(tty, tree, pid):
                    fixture.start()
                    m = Monitor(tty, tree, pid, budget)
                    if screen.MARK.decode() in m.drain(.4):
                        raise ValueError('input not cleared')
                    return cancel(m, fixture) if case == 'cancel' else session(m, fixture)
                result = screen.launch(cmd[3:], repo, env, False, exercise=exercise, sandbox=cmd[:3])
                if not result.get('error'):
                    fixture.check_calls()
                    if not all(c['stream'] and c['api'] == work.APIS.get(setup, 'chat') for c in fixture.calls):
                        raise ValueError('unexpected model transport')
                    result['auxiliary'] = len(fixture.auxiliary)
        if result.get('error'):
            raise ValueError(result['error'])
        if result['remaining'] and not screen.WINDOWS:  # there recorded in left_running and ended with the job
            raise RuntimeError('surviving benchmark process')
        if result['exit_ms'] is None:
            raise ValueError('shutdown timeout')
        result.pop('preview', None)
        return result


def main(args):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('stage', type=Path)
    parser.add_argument('output', type=Path)
    parser.add_argument('case', choices=TIMING)
    parser.add_argument('setups', nargs='*')
    parser.add_argument('--rounds', type=int, choices=range(1, 11))
    opts = parser.parse_args(args)
    supported = {'idle': IDLE, 'cancel': concurrent.SETUPS, 'session': READERS}[opts.case]
    names = opts.setups or list(supported)
    if sys.platform not in ('darwin', 'linux', 'win32') or not (opts.stage / 'bin').is_dir():
        parser.error('requires macOS and a staged bin/')
    if len(set(names)) != len(names) or set(names) - set(supported):
        parser.error('choose distinct supported setups: ' + ', '.join(supported))
    root = opts.stage.resolve()
    work.run_matrix(root, opts.output, names, f'ac-{opts.case}-v1', TIMING[opts.case], (False,),
                    lambda name, _: trial(root, name, opts.case), rounds=opts.rounds or (10 if opts.case == 'idle' else 3))


if __name__ == '__main__':
    main(sys.argv[1:])
