"""Mac offline large-input screen: python3 bench/pc_large.py STAGE OUTPUT.jsonl CASE [SETUP ...]

CASE: lines, diff, read, pages, paste64, paste1024. Use a separate output for each case.
"""
import os
from pathlib import Path
import re
import select
import sys
import time

import pyte

import pc_concurrent as concurrent
import pc_preflight as pc
import pc_screen as screen
import pc_sim as sim
import pc_work as work


READS = ('read', 'pages')
CASES = ('lines', 'diff', *READS, 'paste64', 'paste1024')
READERS = ('tazuna', 'tazuna-claude', 'claude', 'pi', 'opencode')
PASTE = {'paste64': 64 * 1024, 'paste1024': 1024 * 1024}
TAIL = 'qzEND72'
CLOCK = time.monotonic


def reply(case):
    if case == 'lines':
        return '\n'.join(f'row{i:04d}  Sample entry for the terminal layout benchmark.' for i in range(1000))
    if case == 'diff':
        changes = [f'{"-" if i < 500 else "+"}const row{i:04d} = {i};' for i in range(1000)]
        return '\n'.join(['```diff', '--- a/sample.js', '+++ b/sample.js', '@@ -1,500 +1,500 @@', *changes, '```'])
    raise ValueError('expected lines or diff')


def paste(length):
    # No newlines, control characters, file mentions, paths or executable instructions.
    return ''.join(f'word{i:06d} ' for i in range(length // 11 + 1))[:length - 1] + 'Z'


class Large(sim.Fixture):
    def __init__(self, case):
        self.case = case
        long = case in ('lines', 'diff')
        self.large = reply(case) if long else ''
        super().__init__(read=case in READS, turns=2 if long else 1, chunks=1,
                         delay=.1, interval=.02, interactive=True)
        if case == 'pages':
            self.reads = 10
            self.prompt = 'PC fixture: read fixture.txt in ten pages.'
        if case in PASTE:
            self.prompt = paste(PASTE[case]) + TAIL
        self.returned = 0
        self.complete = True

    def matches_prompt(self, turn, text):
        if self.case in PASTE:
            # Some editors add a boundary between a paste and subsequent typing.
            _, found, rest = text.partition(self.prompt.removesuffix(TAIL))
            return bool(found) and TAIL in rest
        return super().matches_prompt(turn, text)

    def parts_at(self, turn):
        if self.large and turn == 1:
            # 100 equal-time blocks; include all newlines and code fences exactly once.
            n = len(self.large)
            return [self.large[i*n//100:(i+1)*n//100] for i in range(100)]
        return ['pc-done']

    def previous_reply(self, turn, items):
        return any(i.get('role') == 'assistant' and self.large in sim.text_content(i.get('content')) for i in items)

    def read_tool(self, tools):
        tool = sim.read_call(tools, limit=10000 // self.reads)
        if self.reads > 1:
            tool['input']['offset'] = 1 + 1000 * len(self.calls)
            tool['id'] = f'page_{len(self.calls)}'
        return tool

    def verify_read(self, items):
        page = len(self.calls) - 1
        text = sim.file_content(items, sim.CALL if self.reads == 1 else f'page_{page}')
        ids = re.findall(r'check(\d{5})!', text)
        length = 10000 // self.reads
        expected = [f'{i:05d}' for i in range(page * length, (page + 1) * length)]
        self.returned += len(set(ids).intersection(expected))
        self.complete &= ids == expected
        # Finish the turn normally even for a clipped result. The runner records
        # coverage, not a performance score, when the tool did not return all lines.
        return True


class Monitor:
    def __init__(self, tty, tree, pid, budget):
        self.tty, self.tree, self.pid, self.budget = tty, tree, pid, budget
        self.screen = pyte.Screen(120, 40)
        self.decoder = pyte.ByteStream(self.screen)
        self.samples = []
        self.midpoint = ''

    def sample(self):
        now = CLOCK()
        if not self.samples or now - self.samples[-1][0] >= .025:
            sample = self.tree.sample(self.pid)
            self.budget.check(sample['rss_mib'])
            self.samples.append((now, sample))
        if len(self.tty.data) >= 4 * 1024 * 1024:
            raise ValueError('terminal capture limit')

    def render(self):
        self.decoder.feed(screen.drawing(bytes(self.tty.data)))
        self.tty.data.clear()
        return ' '.join(' '.join(self.screen.display).split())

    def drain(self, seconds):
        end = CLOCK() + seconds
        while CLOCK() < end:
            self.sample()
            self.tty.read(min(.01, end - CLOCK()))
        return self.render()

    def send(self, data):
        # Do not block on a full PTY while the CLI is also writing output.
        fd = self.tty.fd
        if not self.tty.raw():
            raise ValueError('terminal echo enabled')
        remaining = memoryview(data)
        deadline = CLOCK() + 10
        while remaining:
            self.sample()
            if CLOCK() > deadline:
                raise TimeoutError('input backpressure')
            if screen.WINDOWS:
                # a thread of its own empties the output, so a write only waits for conhost to take the input
                remaining = remaining[self.tty.write(remaining[:4096]):]
                self.tty.read(0)
                continue
            read, write, _ = select.select([fd], [fd], [], .01)
            if read:
                self.tty.read(0)
            if write:
                os.set_blocking(fd, False)
                try:
                    remaining = remaining[os.write(fd, remaining[:4096]):]
                except BlockingIOError:
                    pass
                finally:
                    os.set_blocking(fd, True)

    def submit(self, prompt):
        self.send(prompt.encode())
        text = self.drain(.35)
        # tazuna on Windows takes in one or two keys a redraw (0.9.0): 47 characters are not there in 0.35 s.
        until = CLOCK() + 3
        while screen.WINDOWS and prompt not in text and CLOCK() < until:
            text = self.drain(.05)
        if prompt not in text:
            raise ValueError('prompt not displayed')
        self.send(b'\r')

    def receive(self, fixture, turn, *, observe_midpoint=False):
        until = CLOCK() + 15
        mid_end = None
        while CLOCK() < until:
            self.sample()
            if fixture.errors:
                raise ValueError('simulator rejected request or incomplete content')
            if observe_midpoint and mid_end is None and fixture.calls:
                first = fixture.calls[0].get('first')
                if first is not None and CLOCK() >= first + .99:
                    # Save an offset, not a replay on the timed path.
                    mid_end = len(self.tty.data)
            if len(fixture.calls) == turn and 'end' in fixture.calls[-1]:
                if CLOCK() - fixture.calls[-1]['end'] > .6:
                    if mid_end is not None:
                        self.decoder.feed(screen.drawing(bytes(self.tty.data[:mid_end])))
                        del self.tty.data[:mid_end]
                        self.midpoint = ' '.join(self.screen.display)
                    return self.render()
            self.tty.read(.01)
        raise TimeoutError(f'missing response {turn}')


def large_output(m, fixture):
    m.submit(fixture.prompt_at(1))
    before = m.tty.count
    text = m.receive(fixture, 1, observe_midpoint=True)
    if 'row0999' not in text:
        raise ValueError('last row not visible')
    call = fixture.calls[0]
    if abs(call['end'] - call['first'] - 1.98) > .1:
        raise ValueError('stream pacing outside tolerance')
    result = dict(stream=work.phase(m.samples, call['first'], call['end']),
                  terminal_bytes=m.tty.count - before, answer_bytes=len(fixture.large.encode()))
    # Check actual viewport movement, not just whether the program reacted to the key.
    def rows(s):
        return {int(i) for i in re.findall(r'row(\d{4})', s)}
    result['partial'] = bool(rows(m.midpoint)) and 999 not in rows(m.midpoint)
    m.send(b'\x1b[5~')
    up = rows(m.drain(.35))
    m.send(b'\x1b[6~')
    down = rows(m.drain(.35))
    result['page_cycle'] = bool(up and min(up) < min(rows(text)) and 999 in down)
    resized = []
    for width, height in ((96, 30), (120, 40)):
        m.screen.resize(lines=height, columns=width)
        m.tty.resize(height, width)
        resized.append(999 in rows(m.drain(.4)))
    result['tail_after_resize'] = all(resized)
    # A terminal viewport cannot prove 1,000 lines were retained. Require the next
    # request to carry the entire previous assistant reply before sending its ACK.
    m.submit(fixture.prompt_at(2))
    work.visible_answer(m.receive(fixture, 2), 'pc-done')
    return result


def large_paste(m, fixture):
    data = fixture.prompt.removesuffix(TAIL).encode()
    start = CLOCK()
    m.send(b'\x1b[200~' + data + b'\x1b[201~')
    flushed = CLOCK()
    m.send(TAIL.encode())
    frames = []
    while CLOCK() - start < 10:
        m.sample()
        if m.tty.read(.01):
            frames.append((CLOCK(), len(m.tty.data)))
            if TAIL in pc.idle.visible(m.tty.data[-8192:]):
                break
    if not frames:
        raise TimeoutError('paste produced no output')
    elapsed = work.echo_ms(bytes(m.tty.data), frames, TAIL.encode(), start, frames[-1][0])
    if TAIL not in m.drain(.3):
        raise ValueError('missing paste marker')
    m.send(b'\r')
    work.visible_answer(m.receive(fixture, 1), 'pc-done')
    return dict(input_bytes=len(data), write_ms=round(1000 * (flushed - start), 2), paste_echo_ms=elapsed)


def exercise(tty, tree, pid, fixture, setup, budget):
    fixture.start()
    m = Monitor(tty, tree, pid, budget)
    if screen.MARK.decode() in m.drain(.4):
        raise ValueError('composer not cleared')
    if fixture.large:
        result = large_output(m, fixture)
    elif fixture.read:
        m.submit(fixture.prompt)
        work.visible_answer(m.receive(fixture, fixture.reads + 1), 'pc-done')
        result = dict(lines=fixture.returned, complete=fixture.complete)
        if fixture.complete:
            gaps = [b['start'] - a['end'] for a, b in zip(fixture.calls, fixture.calls[1:])]
            result['tool_ms'] = round(1000 * sum(gaps), 1)
    else:
        result = large_paste(m, fixture)
    fixture.check_calls()
    if not all(c['stream'] and c['api'] == work.APIS.get(setup, 'chat') for c in fixture.calls):
        raise ValueError('unexpected transport')
    result.update(peak_work_mib=round(budget.peak, 3), calls=len(fixture.calls), auxiliary=len(fixture.auxiliary))
    return result


def trial(root, setup, case):
    if case not in CASES or setup not in (READERS if case in READS else concurrent.SETUPS):
        raise ValueError('unsupported large workload')
    budget = concurrent.Headroom()
    with pc.workspace(root, setup.split('-')[0]) as (exe, home, repo, env), sim.simulate(
            factory=Large, case=case, defer_start=True) as fixture:
        cmd = concurrent.command(setup, fixture, exe, home, repo, env)
        if fixture.read:
            (repo / sim.FILE).write_text(''.join(f'check{i:05d}!\n' for i in range(10000)), newline='\n')
        result = screen.launch(cmd[3:], repo, env, False, sandbox=cmd[:3], exercise=lambda tty, tree, pid:
                               exercise(tty, tree, pid, fixture, setup, budget))
        if result.get('error'):
            raise ValueError(result['error'])
        fixture.check_calls()
        if (result['remaining'] and not screen.WINDOWS) or result['exit_ms'] is None:
            raise ValueError('unclean shutdown')
        result.pop('preview', None)
        if fixture.read and not result['complete']:
            return dict(lines=result['lines'], complete=False, error='incomplete or reordered tool output')
        return result


def main(args):
    if sys.platform not in ('darwin', 'linux', 'win32') or len(args) < 3 or not (Path(args[0]) / 'bin').is_dir() or args[2] not in CASES:
        sys.exit(__doc__)
    root, path, case = Path(args[0]).resolve(), Path(args[1]), args[2]
    supported = READERS if case in READS else concurrent.SETUPS
    setups = args[3:] or list(supported)
    if len(setups) != len(set(setups)) or set(setups) - set(supported):
        sys.exit('choose distinct supported setups: ' + ', '.join(supported))
    work.run_matrix(root, path, setups, f'large-{case}-v1', dict(delay=.1, interval=.02),
                    (case in READS,), lambda setup, _: trial(root, setup, case))


if __name__ == '__main__':
    main(sys.argv[1:])
