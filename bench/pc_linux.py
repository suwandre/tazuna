"""Linux twin of pc_mac: process-tree counters from /proc, the host CPU clock, memory pressure and the network check.

The counters keep pc_mac's keys so the screens run unchanged; their meaning differs where Linux has no equivalent:
- cpu_ms: per thread on-CPU time from /proc/PID/task/TID/schedstat (nanoseconds), never below utime + stime from
  /proc/PID/stat (whole process, dead threads included, in clock ticks).
- interrupt_wakes: voluntary context switches (each is a sleep that ended in a wakeup); package_wakes is 0. macOS
  counts interrupt wakeups, so wakeups are never compared across systems.
- footprint_mib: RssAnon + RssShmem (private and shared anonymous memory); rss_mib is VmRSS.
- read, written: read_bytes and write_bytes from /proc/PID/io (storage I/O, like macOS's diskio counters).
Results from Linux are their own baseline: never pooled with the Mac's.

The network sandbox: the screens run as a user whose outbound traffic the firewall rejects except on loopback
(nftables `meta skuid`; set up by bench/linux/setup.sh). SANDBOX is a no-op prefix of the same length as the Mac's
sandbox-exec prefix, and check_network() refuses to start a round when a public address is reachable.
"""
from collections import Counter
import os
from pathlib import Path
import socket

TICK_MS = 1000 / os.sysconf('SC_CLK_TCK')
PAGE = os.sysconf('SC_PAGE_SIZE')
# Three elements, like ['sandbox-exec', '-p', POLICY]: the screens slice cmd[:3] / cmd[3:].
SANDBOX = ['env', '-u', 'TZ_BENCH_UNSET']


def stat(pid):
    """(start ticks, cpu ms, threads) from /proc/PID/stat, or None when the process is gone."""
    try:
        text = Path(f'/proc/{pid}/stat').read_text()
    except (FileNotFoundError, ProcessLookupError):
        return None
    fields = text[text.rindex(')') + 2:].split()
    # fields[0] is field 3 (state): utime 14, stime 15, num_threads 20, starttime 22
    return int(fields[19]), (int(fields[11]) + int(fields[12])) * TICK_MS, int(fields[17])


def status(pid):
    out = {}
    try:
        for line in Path(f'/proc/{pid}/status').read_text().splitlines():
            key, _, value = line.partition(':')
            if key in ('VmRSS', 'RssAnon', 'RssShmem', 'voluntary_ctxt_switches', 'nonvoluntary_ctxt_switches'):
                out[key] = int(value.split()[0])
    except (FileNotFoundError, ProcessLookupError):
        return None
    return out


def io(pid):
    try:
        pairs = (line.split(': ') for line in Path(f'/proc/{pid}/io').read_text().splitlines())
        values = {k: int(v) for k, v in pairs}
        return values['read_bytes'], values['write_bytes']
    except (FileNotFoundError, ProcessLookupError, PermissionError, KeyError):
        return 0, 0


def threads_ns(pid):
    total = {}
    try:
        for task in os.scandir(f'/proc/{pid}/task'):
            try:
                total[int(task.name)] = int(Path(task.path, 'schedstat').read_text().split()[0])
            except (FileNotFoundError, ProcessLookupError, ValueError):
                pass
    except (FileNotFoundError, ProcessLookupError):
        pass
    return total


CHILDREN_FILE = Path(f'/proc/self/task/{os.getpid()}/children').exists()


def parents():
    """{ppid: [pid, ...]} from every /proc/PID/stat: for kernels without CONFIG_PROC_CHILDREN."""
    tree = {}
    for entry in os.scandir('/proc'):
        if entry.name.isdigit():
            try:
                text = Path(entry.path, 'stat').read_text()
            except (FileNotFoundError, ProcessLookupError):
                continue
            tree.setdefault(int(text[text.rindex(')') + 2:].split()[1]), []).append(int(entry.name))
    return tree


def children(pid, table=None):
    if table is not None:
        return table.get(pid, [])
    kids = []
    try:
        for task in os.scandir(f'/proc/{pid}/task'):
            try:
                kids += map(int, Path(task.path, 'children').read_text().split())
            except (FileNotFoundError, ProcessLookupError):
                pass
    except (FileNotFoundError, ProcessLookupError):
        pass
    return kids


def fd_count(pid):
    try:
        return len(os.listdir(f'/proc/{pid}/fd'))
    except (FileNotFoundError, ProcessLookupError, PermissionError):
        return 0


class Tree:
    def __init__(self):
        self.seen = {}
        self.tids = {}

    def usage(self, pid):
        """pc_mac's liveness probe (pc_edges): an object with the start the seen keys use, or None when gone."""
        from types import SimpleNamespace
        s = stat(pid)
        return SimpleNamespace(start=s[0]) if s else None

    def remaining(self):
        return sum(1 for pid, start in self.seen if (s := stat(pid)) and s[0] == start)

    def sample(self, root):
        live = Counter()
        todo = [(pid, start) for pid, start in self.seen if pid != root]
        todo.append((root, None))
        visited = set()
        table = None if CHILDREN_FILE else parents()
        while todo:
            pid, start = todo.pop()
            if pid in visited:
                continue
            s = stat(pid)
            if start is not None and (not s or s[0] != start):
                continue
            st = status(pid) if s else None
            if not s or st is None or 'VmRSS' not in st:
                # a zombie has no VmRSS: count what it used, nothing live
                if pid == root and not s:
                    raise ProcessLookupError('cannot sample root')
                continue
            visited.add(pid)
            todo.extend((child, None) for child in children(pid, table))
            key = pid, s[0]
            tids = self.tids.setdefault(key, {})
            for tid, ns in threads_ns(pid).items():
                tids[tid] = max(ns, tids.get(tid, 0))
            cpu = max(sum(tids.values()) / 1e6, s[1])
            read, written = io(pid)
            live.update(processes=1, threads=s[2], fds=fd_count(pid), rss_mib=st['VmRSS'] / 1024,
                        footprint_mib=(st.get('RssAnon', 0) + st.get('RssShmem', 0)) / 1024)
            self.seen[key] = Counter(cpu_ms=cpu, interrupt_wakes=st.get('voluntary_ctxt_switches', 0), package_wakes=0,
                                     switches=st.get('voluntary_ctxt_switches', 0) + st.get('nonvoluntary_ctxt_switches', 0),
                                     read=read, written=written)
        for counters in self.seen.values():
            live.update(counters)
        return live


def check_clock():
    import time
    tree = Tree()
    start = tree.sample(os.getpid())['cpu_ms']
    t0 = time.process_time()
    while time.process_time() - t0 < .2:
        pass
    elapsed = tree.sample(os.getpid())['cpu_ms'] - start
    if not 0.9 < elapsed / (1000 * (time.process_time() - t0)) < 1.1:
        raise ValueError('/proc CPU clock differs from process_time')


def host_clock():
    """Ticks as pc_preflight.busy_cores expects them: user, system, idle, nice."""
    def ticks():
        cpu = list(map(int, Path('/proc/stat').read_text().splitlines()[0].split()[1:]))
        user, nice, system, idle, iowait, irq, softirq, steal = (cpu + [0] * 8)[:8]
        return [user, system + irq + softirq + steal, idle + iowait, nice]
    return ticks


def pressure():
    """1 normal, 2 warning, 4 critical, like macOS's kern.memorystatus_vm_pressure_level, from PSI's memory 'some'.
    A kernel without PSI reads as 1 when MemAvailable is over 10% of MemTotal, else 4."""
    try:
        line = Path('/proc/pressure/memory').read_text().splitlines()[0]
        avg10 = float(line.split()[1].split('=')[1])
    except (FileNotFoundError, IndexError, ValueError):
        info = {k: int(v.split()[0]) for k, v in (l.split(':') for l in Path('/proc/meminfo').read_text().splitlines())}
        return 1 if info['MemAvailable'] > .1 * info['MemTotal'] else 4
    return 1 if avg10 < 10 else 2 if avg10 < 40 else 4


def power_source():
    for supply in Path('/sys/class/power_supply').glob('*'):
        try:
            if (supply / 'type').read_text().strip() == 'Battery' and \
                    (supply / 'status').read_text().strip() == 'Discharging':
                return 'Battery Power'
        except OSError:
            pass
    return 'AC Power'


def check_network():
    """The bench user must not reach the internet (the firewall's job); loopback stays open."""
    for host in ('1.1.1.1', '8.8.8.8'):
        try:
            with socket.create_connection((host, 443), timeout=3):
                raise RuntimeError(f'outbound traffic is open ({host}:443): run bench/linux/setup.sh and use its user')
        except OSError:
            pass


def machine():
    for line in Path('/proc/cpuinfo').read_text().splitlines():
        if line.startswith('model name'):
            return line.split(':', 1)[1].strip()
    return 'unknown'
