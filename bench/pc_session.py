"""Offline Mac conversation growth: python3 bench/pc_session.py STAGE OUTPUT.jsonl [SETUP ...]

One live, persistent CLI per 100-turn session. Resume between sessions, never mid-conversation.
"""
import os
from pathlib import Path
import sys
import time

import pyte

import guard
import pc_preflight as pc
import pc_screen as screen
from pc_sim import simulate
from pc_storage import size
import pc_work as work


SETUPS = pc.native(('tazuna', 'tazuna-claude', 'claude', 'pi', 'freehand', 'codex'))
CHECKPOINTS = (0, 1, 10, 25, 50, 100)
PROTOCOL = 'pc-session-v1'
TIMING = dict(delay=.05, interval=.001, chunks=101)


def conversation(tty, tree, pid, fixture, home, scratch, api, *, budget=None):
    fixture.start()
    display = pyte.Screen(120, 40)
    decoder = pyte.ByteStream(display)

    def drain(seconds):
        until = time.monotonic() + seconds
        while time.monotonic() < until:
            tty.read(until - time.monotonic())
        # Incremental replay: do not retain a full transcript in the sampler or hit
        # the short startup probe's 4 MiB capture limit across 100 replies.
        decoder.feed(screen.drawing(bytes(tty.data)))
        tty.data.clear()
        return ' '.join(' '.join(display.display).split())

    checkpoints = []
    for turn in range(fixture.turns + 1):
        if guard.PAUSE.exists() or guard.ABORT.exists():
            raise RuntimeError('usage guard paused or aborted')
        if budget:
            budget.check(tree.sample(pid)['rss_mib'])
        if not turn:
            if screen.MARK.decode() in drain(.5):
                raise ValueError('initial input not cleared')
        else:
            prompt = fixture.prompt_at(turn)
            if not tty.raw():
                raise ValueError('terminal echo enabled')
            tty.write(prompt.encode())
            until = time.monotonic() + 2
            # Allow the CLI to finish paste detection before sending a separate Enter.
            while prompt not in drain(.25):
                if time.monotonic() > until:
                    raise ValueError(f'prompt not displayed at turn {turn}')
            if not tty.raw():
                raise ValueError('left raw mode')
            tty.write(b'\r')
            expected = ''.join(fixture.parts_at(turn))
            until = time.monotonic() + 12
            while True:
                text = drain(.1)
                if fixture.errors or len(fixture.calls) > turn:
                    raise ValueError(f'unexpected request or history at turn {turn}')
                if len(fixture.calls) == turn and 'end' in fixture.calls[-1]:
                    call = fixture.calls[-1]
                    if call['api'] != api or not call['stream']:
                        raise ValueError('unexpected transport')
                    if expected[-7:] in text:
                        break
                if time.monotonic() > until:
                    raise TimeoutError(f'missing reply at turn {turn}')
            work.visible_answer(drain(.15), expected)
        if turn in CHECKPOINTS or turn == fixture.turns:
            drain(.5)
            sample = tree.sample(pid)
            checkpoints.append(dict(turn=turn, rss_mib=round(sample['rss_mib'], 3),
                                    footprint_mib=round(sample['footprint_mib'], 3), home_bytes=size(home),
                                    scratch_bytes=size(scratch), terminal_bytes=tty.count))
    fixture.check_calls()
    return dict(checkpoints=checkpoints, calls=len(fixture.calls), auxiliary=len(fixture.auxiliary))


def trial(root, setup, turns=100):
    if setup not in SETUPS or not 2 <= turns <= 100:
        raise ValueError('expected a supported setup and 2..100 turns')
    cli = setup.split('-')[0]
    with pc.workspace(root, cli) as (exe, home, repo, env), simulate(
            interactive=True, defer_start=True, turns=turns, **TIMING) as fixture:
        cmd = work.command(setup, fixture, exe, home, repo, env, interactive=True)
        if setup == 'pi':
            cmd.remove('--no-session')  # measure normal history persistence, unlike the streaming pilot
        result = screen.launch(cmd[3:], repo, env, False, sandbox=cmd[:3], exercise=lambda tty, tree, pid:
                               conversation(tty, tree, pid, fixture, home, Path(env['TMPDIR']), work.APIS.get(setup, 'chat')))
        if result.get('error'):
            raise ValueError(result['error'])
        fixture.check_calls()
        if result['exit_ms'] is None or (result['remaining'] and not screen.WINDOWS):  # there recorded in left_running
            raise ValueError('session did not exit cleanly')
        result.pop('preview', None)
        result['launch_peak_mib'] = result.pop('peak_mib', None)  # sampled up to the first input only
        result['home_after_exit'] = size(home)
        return result


def run(root, output, setups):
    if not setups or len(setups) != len(set(setups)) or set(setups) - set(SETUPS):
        raise ValueError('choose distinct setups from: ' + ', '.join(SETUPS))
    work.run_matrix(root, output, setups, PROTOCOL, TIMING, (False,), lambda setup, _: trial(root, setup))


if __name__ == '__main__':
    if sys.platform not in ('darwin', 'linux', 'win32') or len(sys.argv) < 3 or not (Path(sys.argv[1]) / 'bin').is_dir():
        sys.exit(__doc__)
    run(Path(sys.argv[1]).resolve(), Path(sys.argv[2]), sys.argv[3:] or list(SETUPS))
