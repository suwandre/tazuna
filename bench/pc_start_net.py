"""A launch's network and CPU in its first seconds, builds alternating, with the network on.

    python3 bench/pc_start_net.py ROUNDS SECONDS OUT.jsonl LABEL STAGE [LABEL STAGE ...]

Each build gets its own isolated home, primed by one launch held for SECONDS so its data folder holds the lists a
launch fetches. Then each round launches every build once in that home, in the order given (alternate them), types
nothing, and after SECONDS quits as pc_screen does. HTTP(S)_PROXY points at a local proxy that forwards each CONNECT and
counts the bytes both ways, by host. Rows: bytes in and out by host, the process tree's CPU time and peak RSS over the
window, and the startup fields. No sandbox: the hosts are contacted for real."""
import json
import os
import select
import socket
import sys
import tempfile
import threading
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import pc_preflight as pc  # noqa: E402
import pc_screen as screen  # noqa: E402


class Proxy:
    """Forwards CONNECT tunnels and counts bytes per host."""

    def __init__(self):
        self.server = socket.socket()
        self.server.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        self.server.bind(('127.0.0.1', 0))
        self.server.listen(64)
        self.port = self.server.getsockname()[1]
        self.lock = threading.Lock()
        self.reset()
        threading.Thread(target=self.serve, daemon=True).start()

    def reset(self):
        with self.lock:
            self.bytes = {}

    def add(self, host, sent, got):
        with self.lock:
            s, g = self.bytes.get(host, (0, 0))
            self.bytes[host] = (s + sent, g + got)

    def serve(self):
        while True:
            try:
                conn, _ = self.server.accept()
            except OSError:
                return
            threading.Thread(target=self.tunnel, args=(conn,), daemon=True).start()

    def tunnel(self, conn):
        with conn:
            try:
                head = b''
                while b'\r\n\r\n' not in head and len(head) < 65536:
                    chunk = conn.recv(4096)
                    if not chunk:
                        return
                    head += chunk
                words = head.split(b'\r\n', 1)[0].decode('latin-1').split()
                if len(words) < 2 or words[0] != 'CONNECT':
                    conn.sendall(b'HTTP/1.1 405 Method Not Allowed\r\nContent-Length: 0\r\n\r\n')
                    return
                host, _, port = words[1].rpartition(':')
                with socket.create_connection((host, int(port)), timeout=15) as up:
                    conn.sendall(b'HTTP/1.1 200 Connection Established\r\n\r\n')
                    rest = head.split(b'\r\n\r\n', 1)[1]
                    if rest:
                        up.sendall(rest)
                        self.add(host, len(rest), 0)
                    while True:
                        ready, _, _ = select.select([conn, up], [], [], 30)
                        if not ready:
                            return
                        for s in ready:
                            data = s.recv(65536)
                            if not data:
                                return
                            (up if s is conn else conn).sendall(data)
                            self.add(host, len(data) if s is conn else 0, 0 if s is conn else len(data))
            except OSError:
                return


def launch(stage, home, proxy, seconds):
    exe = stage / 'bin' / 'tazuna'
    with tempfile.TemporaryDirectory() as repo:
        work = Path(repo).resolve()
        env = dict(PATH=str(stage / 'bin') + os.pathsep + os.environ['PATH'], HOME=str(home), LANG='en_US.UTF-8',
                   TERM='xterm-256color', TMPDIR=tempfile.gettempdir() + '/')
        url = f'http://127.0.0.1:{proxy.port}'
        for key in ('HTTP_PROXY', 'HTTPS_PROXY', 'ALL_PROXY'):
            env[key] = env[key.lower()] = url
        env['NO_PROXY'] = env['no_proxy'] = 'localhost,127.0.0.1,::1'
        os.system(f'git init -q {work}')
        peak = [0.0]
        cpu = [0.0]

        def wait(tty, tree, pid):
            end = time.monotonic() + seconds
            while time.monotonic() < end:
                live = tree.sample(pid)
                peak[0] = max(peak[0], live['rss_mib'])
                cpu[0] = live['cpu_ms']
                time.sleep(.1)
            return {}

        proxy.reset()
        row = screen.launch([str(exe)], work, env, False, 10, exercise=wait, sandbox=['/usr/bin/env'])
        time.sleep(1)
        row.update(window_cpu_ms=round(cpu[0], 1), window_peak_mib=round(peak[0], 2),
                   hosts={h: list(v) for h, v in sorted(proxy.bytes.items())},
                   bytes_in=sum(v[1] for v in proxy.bytes.values()), bytes_out=sum(v[0] for v in proxy.bytes.values()))
        return row


def main(args):
    if len(args) < 5 or len(args) % 2 == 0:
        sys.exit(__doc__)
    rounds, seconds, out = int(args[0]), float(args[1]), Path(args[2])
    builds = [(label, Path(stage).resolve()) for label, stage in zip(args[3::2], args[4::2])]
    proxy = Proxy()
    with tempfile.TemporaryDirectory(prefix='pc-start-net-') as tmp:
        homes = {}
        for label, stage in builds:
            if label not in homes:
                homes[label] = Path(tmp) / label
                homes[label].mkdir()
                launch(stage, homes[label], proxy, seconds)  # primes the data folder
        with out.open('a') as stream:
            for number in range(1, rounds + 1):
                for label, stage in builds:
                    row = dict(build=label, round=number, seconds=seconds, ac=screen.power_source() == 'AC Power')
                    try:
                        row.update(launch(stage, homes[label], proxy, seconds))
                    except (OSError, ValueError, EOFError) as e:
                        row['error'] = str(e)
                    print(json.dumps(row), file=stream, flush=True)
                    print(label, number, row.get('bytes_in'), row.get('window_cpu_ms'), row.get('window_peak_mib'),
                          row.get('error', ''), flush=True)


if __name__ == '__main__':
    main(sys.argv[1:])
