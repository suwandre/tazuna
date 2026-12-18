"""Offline Mac screening: python3 bench/pc_screen.py [--startup] STAGE RESULTS.jsonl CLI [CLI ...]

Use an output per experiment. Resume with the same CLI list; keep screen previews local.
Never submit a prompt. Requires pyte for the independent screen check.
"""
from contextlib import contextmanager
import fcntl
import json
import os
from pathlib import Path
import pty
import re
import select
import signal
from statistics import median
import struct
import subprocess
import sys
import termios
import time

import pyte

import idle_footprint as idle
import pc_preflight as pc
if sys.platform == 'linux':
    from pc_linux import Tree, check_clock
    import pc_linux
else:
    from pc_mac import Tree, check_clock
from pc_storage import size


MARK = b'zqv8'
PROTOCOL = 'single-marker-v1'
CLOCK = time.monotonic


def drawing(data):
    # pyte misinterprets private status queries and keyboard extensions as drawing commands.
    return re.sub(rb'\x1b\[[?>][0-9;:?]*[mnuy]', b'', data)


def display(data):
    screen = pyte.Screen(120, 40)
    pyte.ByteStream(screen).feed(drawing(data))
    return ' '.join(' '.join(screen.display).split())


def raw(fd):
    return not (termios.tcgetattr(fd)[3] & (termios.ECHO | termios.ICANON))


def idle_metrics(samples, elapsed, output):
    row = {'idle_s': round(elapsed, 3), 'terminal_bytes': output}
    for key in ('rss_mib', 'footprint_mib', 'processes', 'threads', 'fds'):
        row[key] = round(median(s[key] for s in samples), 3)
    for key in ('cpu_ms', 'interrupt_wakes', 'package_wakes', 'switches', 'read', 'written'):
        delta = samples[-1][key] - samples[0][key]
        if delta < 0:
            raise ValueError('counter reset: ' + key)
        row['idle_' + key] = round(delta, 4)
    row['cpu_pct'] = round(row['idle_cpu_ms'] / (10 * elapsed), 4)
    return row


class Terminal:
    def __init__(self, fd):
        self.fd = fd
        self.tail = b''
        self.data = bytearray()
        self.count = 0

    def read(self, timeout):
        if not select.select([self.fd], [], [], max(timeout, 0))[0]:
            return False
        try:
            block = os.read(self.fd, 65536)
        except OSError as e:
            raise EOFError('terminal closed') from e
        if not block:
            raise EOFError('terminal closed')
        self.tail, answer = idle.terminal_reply(self.tail, block, True)
        if answer:
            os.write(self.fd, answer)
        self.count += len(block)
        if len(self.data) < 4 * 1024 * 1024:
            self.data.extend(block)
        return True


def startup(tty, tree, pid, start, timeout, probe_delay=0):
    first = sent = found = None
    next_sample, peak = start, 0
    offset = 0
    while CLOCK() - start < timeout:
        now = CLOCK()
        if now >= next_sample:
            sample = tree.sample(pid)
            peak = max(peak, sample['rss_mib'])
            next_sample = now + .025
        # Re-sending a dropped marker measures our retry interval, not readiness.
        if first is not None and sent is None and now - first >= probe_delay and raw(tty.fd):
            offset = len(tty.data)
            os.write(tty.fd, MARK)
            sent = CLOCK()
        if not tty.read(min(.01, next_sample - CLOCK())):
            continue
        arrived = CLOCK()
        if first is None and idle.visible(tty.data):
            first = arrived
        if sent and MARK.decode() in idle.visible(tty.data[max(offset, len(tty.data) - 65536):]) and raw(tty.fd):
            found = arrived
            break
    last = tree.sample(pid)
    row = {'first_ms': round((first - start) * 1000, 1) if first else None,
           'sent_ms': round((sent - start) * 1000, 1) if sent else None, 'probe_delay_ms': round(probe_delay * 1000)}
    # Decode outside the timed interval; an emitted string is not proof it stayed on the screen.
    until = CLOCK() + .4
    while CLOCK() < until:
        tty.read(until - CLOCK())
    preview = display(bytes(tty.data))
    if not found or MARK.decode() not in preview or "choose a provider and model" in preview:
        return {**row, 'error': 'no visible input marker', 'preview': preview[-300:]}
    row.update(ready_ms=round((found - start) * 1000, 1), peak_mib=round(max(peak, last['rss_mib']), 3),
               startup_cpu_ms=round(last['cpu_ms'], 3), startup_read=last['read'], startup_written=last['written'])
    # Leave a blank composer for idle and exit checks. Never press Enter.
    if not raw(tty.fd):
        raise ValueError('terminal left raw mode')
    os.write(tty.fd, b'\x7f' * len(MARK))
    idx = preview.index(MARK.decode())
    row['preview'] = preview[max(0, idx - 80):idx + 100]
    return row


def settled(tty, tree, pid, settle_until):
    while CLOCK() < settle_until:
        tty.read(settle_until - CLOCK())
    if MARK.decode() in display(bytes(tty.data)):
        raise ValueError('input not cleared')
    start, count = CLOCK(), tty.count
    samples = [tree.sample(pid)]
    while CLOCK() - start < 15:
        end = min(CLOCK() + .25, start + 15)
        while CLOCK() < end:
            tty.read(end - CLOCK())
        samples.append(tree.sample(pid))
    return idle_metrics(samples, CLOCK() - start, tty.count - count)


def shutdown(tty, pid):
    start, sent = CLOCK(), 0
    while CLOCK() - start < 2:
        if os.waitpid(pid, os.WNOHANG)[0]:
            return {'exit_ms': round((CLOCK() - start) * 1000, 1), 'interrupts': sent}
        if sent < 2 and CLOCK() - start >= .25 * sent:
            os.write(tty.fd, b'\x03')
            sent += 1
        try:
            tty.read(.005)
        except EOFError:
            time.sleep(.002)
    return {'exit_ms': None, 'interrupts': sent}


@contextmanager
def terminal(cmd, work, env, sandbox):
    pid, fd = pty.fork()
    if not pid:
        try:
            os.chdir(work)
            fcntl.ioctl(0, termios.TIOCSWINSZ, struct.pack('HHHH', 40, 120, 0, 0))
            os.execvpe(sandbox[0], sandbox + cmd, env)
        finally:
            os._exit(127)
    try:
        yield Terminal(fd), pid
    finally:
        os.close(fd)
        try:
            ended, _ = os.waitpid(pid, os.WNOHANG)
        except ChildProcessError:
            ended = pid  # shutdown already reaped this child
        if not ended:
            try:
                os.killpg(pid, signal.SIGKILL)
            except (ProcessLookupError, PermissionError):
                pass
            try:
                os.kill(pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            os.waitpid(pid, 0)


def launch(cmd, work, env, measure_idle, timeout=10, probe_delay=0, *, exercise=None, sandbox=idle.SANDBOX):
    ticks = pc.host_clock()
    tree = Tree()
    before = ticks()
    start = CLOCK()
    with terminal(cmd, work, env, sandbox) as (tty, pid):
        row = startup(tty, tree, pid, start, timeout, probe_delay)
        if 'error' in row:
            return row
        if measure_idle:
            row.update(settled(tty, tree, pid, max(start + 5, CLOCK() + 1)))
        if exercise is not None:
            try:
                row.update(exercise(tty, tree, pid))
            except BaseException:
                # Let the CLI stop its own engine and tool servers before the PTY closes.
                try:
                    shutdown(tty, pid)
                except (OSError, EOFError):
                    pass
                raise
        after = ticks()
        row['host_busy_cores'] = pc.busy_cores(before, after, os.cpu_count()) if before != after else None
        row.update(shutdown(tty, pid))
    time.sleep(.3)
    row['remaining'] = tree.remaining()
    return row


def trial(root, name, number, probe_delay=0, *, startup_only=False):
    with pc.workspace(root, name) as (exe, home, work, env):
        args = pc.profile(name, home, work, env)
        if name == 'gemini':
            config = home / '.gemini'
            config.mkdir()
            (config / 'trustedFolders.json').write_text(json.dumps({str(work): 'TRUST_FOLDER'}))
            (config / 'settings.json').write_text(json.dumps({'security': {'auth': {'selectedType': 'gemini-api-key'}}}))
        if name == 'copilot':
            config = home / '.copilot'
            config.mkdir()
            (config / 'config.json').write_text(json.dumps({'trustedFolders': [str(work)]}))
        if name == 'qwen':
            env['OPENAI_API_KEY'] = 'sk-offline-footprint'
            args = ['--auth-type', 'openai', '--model', 'gpt-4o']
        if name == 'crush':
            config = home / '.config/crush'
            config.mkdir(parents=True)
            model = {'provider': 'openai', 'model': 'gpt-4o'}
            (config / 'crush.json').write_text(json.dumps({'models': {'large': model, 'small': model}}))
        if name == 'goose':
            env['GOOSE_TELEMETRY_ENABLED'] = 'false'
        if name == 'aider':
            env.update(GIT_AUTHOR_NAME='Bench', GIT_COMMITTER_NAME='Bench', GIT_AUTHOR_EMAIL='bench@example.org',
                       GIT_COMMITTER_EMAIL='bench@example.org', LITELLM_LOCAL_MODEL_COST_MAP='True')
        before = size(home) if name != 'hermes' else None
        row = launch([str(exe), *args], work, env, not startup_only and number <= 3,
                     25 if name == 'kilo' else 10, probe_delay)
        if before is not None:
            row['home_delta'] = size(home) - before
        row['scratch_bytes'] = size(Path(env['TMPDIR']))
        return row


def pressure():
    if sys.platform == 'linux':
        return pc_linux.pressure()
    return int(subprocess.check_output(['sysctl', '-n', 'kern.memorystatus_vm_pressure_level']))


def power_source():
    if sys.platform == 'linux':
        return pc_linux.power_source()
    status = subprocess.check_output(['pmset', '-g', 'batt'], text=True).splitlines()[0]
    for source in ('AC Power', 'Battery Power', 'UPS Power'):
        if source in status:
            return source
    return 'unknown'


def check_staging(root):
    """A daemon can reparent between two samples. On the Mac fail closed for staged executables, never signal an
    unrelated process by name, and never record the user's processes. On Linux (a bench machine and user of its own)
    a staged process left running is ended and returned, so the row records it: omp leaves `__omp_worker_daemon`
    there (2026-12-18). Only the bench user's processes started from the stage (or a script in it) are touched."""
    if sys.platform != 'linux':
        commands = subprocess.check_output(['ps', '-axo', 'comm='], text=True)
        if any(cmd.strip().startswith(str(root) + '/') for cmd in commands.splitlines()):
            raise RuntimeError('staged process still running; inspect before continuing this round')
        return []
    pc_linux.check_network()
    left = []
    for line in subprocess.check_output(['ps', '-o', 'pid=,args=', '-u', str(os.getuid())], text=True).splitlines():
        pid, _, args = line.strip().partition(' ')
        if int(pid) != os.getpid() and any(w.startswith(str(root) + '/') for w in args.split()[:2]):
            left.append(args[:200])
            try:
                os.kill(int(pid), signal.SIGKILL)
            except ProcessLookupError:
                pass
    if left:
        print('ended staged processes left running: ' + '; '.join(left), file=sys.stderr, flush=True)
        time.sleep(.5)
    return left


def run(root, output, names, *, startup_only=False):
    # v2 of the launch round (2026-12-17) launches each CLI once, unrecorded, before its first recorded launch: in v1 the
    # first launch of a CLI was partly cold (Maki, Goose, Dirge and Claude Code 28-46 ms slower; PC.md, outliers).
    # Cold launches are pc_cold.py's.
    protocol = 'single-marker-v2-startup' if startup_only else PROTOCOL
    rounds = 20 if startup_only else 5
    if not names or len(set(names)) != len(names) or set(names) - (set(pc.CLIS) - {'cursor-agent', 'dsh'}):
        raise ValueError('expected distinct interactive CLI names; exclude login-only Cursor and headless dsh')
    check_staging(root)
    check_clock()
    versions = {}
    for name in names:
        with pc.workspace(root, name) as (exe, home, work, env):
            versions[name] = pc.version(exe, work, env)
    if 'tazuna' in names and versions['tazuna'] != pc.TAZUNA:
        raise ValueError('wrong tazuna release')
    check_staging(root)
    done = set()
    if output.exists():
        for row in map(json.loads, output.read_text().splitlines()):
            if row.get('protocol') != protocol or versions.get(row['setup']) != row['version']:
                raise ValueError('changed protocol or CLI version: start a new output')
            done.add((row['setup'], row['run']))
    if startup_only:
        for name in names:
            if not any(setup == name for setup, _ in done):
                try:
                    trial(root, name, 0, startup_only=True)
                except (EOFError, OSError, ValueError, OverflowError, subprocess.SubprocessError, termios.error):
                    pass
                check_staging(root)
    with output.open('a') as stream:
        for number in range(1, rounds + 1):
            shift = (number - 1) % len(names) if rounds >= len(names) else (number - 1) * len(names) // rounds
            for name in names[shift:] + names[:shift]:
                if (name, number) in done:
                    continue
                row = {'setup': name, 'version': versions[name], 'run': number, 'protocol': protocol}
                try:
                    row['power_before'] = power_source()
                    row['pressure_before'] = pressure()
                    row.update(trial(root, name, number, startup_only=startup_only))
                    row['pressure_after'] = pressure()
                    row['power_after'] = power_source()
                    if row['power_before'] != row['power_after']:
                        row['error'] = 'power source changed during trial'
                except (EOFError, OSError, ValueError, OverflowError, subprocess.SubprocessError, termios.error) as e:
                    row['error'] = str(e)
                if left := check_staging(root):
                    row['left_running'] = left
                print(json.dumps(row, ensure_ascii=False), file=stream, flush=True)
                if 'error' in row:
                    print(name, number, row['error'], flush=True)


def main(args):
    startup = args[:1] == ['--startup']
    if startup:
        args = args[1:]
    if sys.platform not in ('darwin', 'linux') or len(args) < 3 or not (Path(args[0]) / 'bin').is_dir():
        sys.exit(__doc__)
    run(Path(args[0]).resolve(), Path(args[1]), args[2:], startup_only=startup)


if __name__ == '__main__':
    main(sys.argv[1:])
