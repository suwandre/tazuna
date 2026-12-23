"""What each CLI tries to reach on the network at launch and while idle, with nothing let out.

    python3 bench/pc_network.py [--rounds N] [--seconds S] STAGE OUT.jsonl CLI [CLI ...]

Each launch runs in pc_screen's terminal and sandbox (outbound traffic only to localhost) with the CLI's defaults: the
telemetry and update switches the other screens set (DISABLE_TELEMETRY, DISABLE_AUTOUPDATER, PI_TELEMETRY, ...) are
removed. HTTP_PROXY, HTTPS_PROXY and ALL_PROXY (and NODE_USE_ENV_PROXY for Node) point at a local proxy that records the
host of each request or CONNECT and refuses it, so a CLI that uses the proxy shows where it wanted to go. A CLI that
ignores the proxy and connects directly is refused by the sandbox. The kernel's sandbox reports in the system log
(`log show`) are kept as `blocked`, best effort only: macOS rate-limits and folds them (a test with curl --noproxy left
none), so an empty list does not prove there was no direct attempt. Rust's reqwest, Go, Bun and Node with
NODE_USE_ENV_PROXY take the proxy from the environment by default. DNS lookups still go out through the
system resolver; nothing else leaves the Mac. The window is S seconds (default 60) from launch, no input; then the CLI
is quit as in pc_screen.

Rows: `proxied` (time from launch in ms, method, host:port), `blocked` (sandbox reports: process, port, count) and the
startup fields. With no credentials each CLI is at its first-run state, so this is the traffic of a fresh install."""
import json
import os
import re
import socket
import subprocess
import sys
import threading
import time
from datetime import datetime, timedelta
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import pc_preflight as pc  # noqa: E402
import pc_screen as screen  # noqa: E402

PROTOCOL = 'network-idle-v1'
DEFAULTS_OFF = ('PI_TELEMETRY', 'PI_SKIP_VERSION_CHECK', 'OPENCODE_DISABLE_AUTOUPDATE', 'DISABLE_AUTOUPDATER',
                'DISABLE_TELEMETRY', 'GOOSE_TELEMETRY_ENABLED', 'KILO_DISABLE_AUTOUPDATE')
REPORT = re.compile(r'(?:(\d+) duplicate reports for )?Sandbox: (.+?)\((\d+)\) deny\(\d+\) network-outbound (\S+)')


class Proxy:
    """Records the target of each proxied request and refuses it."""

    def __init__(self):
        self.server = socket.socket()
        self.server.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        self.server.bind(('127.0.0.1', 0))
        self.server.listen(64)
        self.port = self.server.getsockname()[1]
        self.seen, self.start = [], time.monotonic()
        threading.Thread(target=self.serve, daemon=True).start()

    def serve(self):
        while True:
            try:
                conn, _ = self.server.accept()
            except OSError:
                return
            threading.Thread(target=self.one, args=(conn,), daemon=True).start()

    def one(self, conn):
        with conn:
            conn.settimeout(5)
            try:
                head = conn.recv(4096).split(b'\r\n', 1)[0].decode('latin-1').split()
            except OSError:
                return
            if len(head) >= 2:
                method, target = head[0], head[1]
                if '://' in target:
                    target = target.split('://', 1)[1].split('/', 1)[0]
                self.seen.append([round((time.monotonic() - self.start) * 1000), method, target])
            try:
                conn.sendall(b'HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n')
            except OSError:
                pass

    def reset(self):
        self.seen, self.start = [], time.monotonic()

    def close(self):
        self.server.close()


def blocked(since, until, pids):
    """Sandbox network denials logged between since and until by the given processes: [process, port, count]."""
    if sys.platform in ('linux', 'win32'):
        return None  # the firewall's rejects carry no process: there only the proxy's record counts
    fmt = '%Y-%m-%d %H:%M:%S'
    out = subprocess.run(['/usr/bin/log', 'show', '--style', 'compact', '--start', since.strftime(fmt), '--end',
                          (until + timedelta(seconds=2)).strftime(fmt), '--predicate',
                          'eventMessage CONTAINS "network-outbound"'], capture_output=True, text=True, timeout=120)
    counts = {}
    for line in out.stdout.splitlines():
        m = REPORT.search(line)
        if not m or int(m.group(3)) not in pids:
            continue
        key = (m.group(2), m.group(4).rsplit(':', 1)[-1])
        counts[key] = counts.get(key, 0) + (int(m.group(1)) if m.group(1) else 1)
    return [[name, port, n] for (name, port), n in sorted(counts.items())]


def trial(stage, name, proxy, seconds):
    with pc.workspace(stage, name) as (exe, home, work, env):
        args = pc.profile(name, home, work, env)
        for key in DEFAULTS_OFF:
            env.pop(key, None)
        url = f'http://127.0.0.1:{proxy.port}'
        for key in ('HTTP_PROXY', 'HTTPS_PROXY', 'ALL_PROXY'):
            env[key] = env[key.lower()] = url
        env['NO_PROXY'] = env['no_proxy'] = 'localhost,127.0.0.1,::1'
        env['NODE_USE_ENV_PROXY'] = '1'
        pids = set()

        def wait(tty, tree, pid):
            end = time.monotonic() + seconds - (time.monotonic() - proxy.start)
            while time.monotonic() < end:
                tree.sample(pid)
                pids.update(p for p, _ in tree.seen)
                time.sleep(.25)
            return {}

        since = datetime.now() - timedelta(seconds=1)
        proxy.reset()
        row = screen.launch([*pc.argv(exe), *args], work, env, False, 10, exercise=wait)
        row['proxied'] = list(proxy.seen)
        time.sleep(3)  # the log arrives a moment later
        row['blocked'] = blocked(since, datetime.now(), pids)
        row['pids'] = len(pids)
        return row


def run(stage, output, names, rounds, seconds):
    screen.check_clock()
    versions = {}
    for name in names:
        with pc.workspace(stage, name) as (exe, home, work, env):
            versions[name] = pc.version(exe, work, env)
    done = set()
    if output.exists():
        for row in map(json.loads, output.read_text().splitlines()):
            if row.get('protocol') != PROTOCOL or versions.get(row['setup']) != row['version']:
                raise ValueError('changed protocol or CLI version: start a new output')
            done.add((row['setup'], row['run']))
    proxy = Proxy()
    try:
        with output.open('a') as stream:
            for number in range(1, rounds + 1):
                shift = (number - 1) % len(names)
                for name in names[shift:] + names[:shift]:
                    if (name, number) in done:
                        continue
                    row = {'setup': name, 'version': versions[name], 'run': number, 'protocol': PROTOCOL,
                           'seconds': seconds}
                    try:
                        row.update(trial(stage, name, proxy, seconds))
                    except (EOFError, OSError, ValueError, OverflowError, subprocess.SubprocessError) as e:
                        row['error'] = str(e)
                    screen.check_staging(stage)
                    print(json.dumps(pc.stamp(row), ensure_ascii=False), file=stream, flush=True)
                    print(name, number, len(row.get('proxied', [])), row.get('blocked'), row.get('error', ''), flush=True)
    finally:
        proxy.close()


def main(args):
    rounds, seconds = 3, 60
    while args[:1] in (['--rounds'], ['--seconds']):
        if args[0] == '--rounds':
            rounds = int(args[1])
        else:
            seconds = int(args[1])
        args = args[2:]
    if sys.platform not in ('darwin', 'linux', 'win32') or len(args) < 3 or not (Path(args[0]) / 'bin').is_dir():
        sys.exit(__doc__)
    run(Path(args[0]).resolve(), Path(args[1]), args[2:], rounds, seconds)


if __name__ == '__main__':
    main(sys.argv[1:])
