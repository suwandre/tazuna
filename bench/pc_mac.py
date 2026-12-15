"""Mac process-tree counters for the offline PC screen. No process names or system-wide CPU totals."""
import ctypes as c
from collections import Counter
import os


class Task(c.Structure):
    # sys/proc_info.h: proc_taskinfo
    _fields_ = [('times', c.c_uint64 * 6), ('stats', c.c_int32 * 8), ('switches', c.c_int32),
                ('threads', c.c_int32), ('running', c.c_int32), ('priority', c.c_int32)]


class Usage(c.Structure):
    # sys/resource.h: rusage_info_v2, excluding the child totals (we sample each pid).
    _fields_ = [('uuid', c.c_uint8 * 16)] + [(field, c.c_uint64) for field in
               'user system package_wakes interrupt_wakes pageins wired rss footprint start exit'.split()] + [
               ('children', c.c_uint64 * 6), ('read', c.c_uint64), ('written', c.c_uint64)]


class EnergyUsage(Usage):
    # macOS sys/resource.h: rusage_info_v6 extends the V2 prefix. The 22 fields
    # before ri_energy_nj include QoS and cycle counters, not child energy.
    _fields_ = [('extended', c.c_uint64 * 22), ('energy_nj', c.c_uint64),
                ('penergy_nj', c.c_uint64), ('reserved', c.c_uint64 * 14)]


class Tree:
    flavor, record = 2, Usage

    def __init__(self):
        self.lib = c.CDLL('/usr/lib/libproc.dylib')
        ratio = (c.c_uint * 2)()
        if c.CDLL(None).mach_timebase_info(ratio) or not ratio[1]:
            raise OSError('missing Mach timebase')
        self.ms = ratio[0] / ratio[1] / 1e6
        self.seen = {}

    def usage(self, pid):
        u = self.record()
        if self.lib.proc_pid_rusage(pid, self.flavor, c.byref(u)) == 0:
            return u

    def remaining(self):
        return sum(1 for pid, start in self.seen if (u := self.usage(pid)) and u.start == start)

    def sample(self, root):
        live = Counter()
        # Keep following sampled helpers that reparent. A recycled PID is not our helper.
        todo = [(pid, start) for pid, start in self.seen if pid != root]
        todo.append((root, None))
        visited = set()
        kids = (c.c_int * 256)()
        fds = (c.c_uint64 * 4096)()  # proc_fdinfo is 8 bytes
        while todo:
            pid, start = todo.pop()
            if pid in visited:
                continue
            u, t = self.usage(pid), Task()
            if start is not None and (not u or u.start != start):
                continue
            visited.add(pid)
            if not u or self.lib.proc_pidinfo(pid, 4, 0, c.byref(t), c.sizeof(t)) != c.sizeof(t):
                if pid == root:
                    raise ProcessLookupError('cannot sample root')
                continue
            n = self.lib.proc_listchildpids(pid, kids, c.sizeof(kids))
            fd_bytes = self.lib.proc_pidinfo(pid, 1, 0, fds, c.sizeof(fds))
            if n >= len(kids) or fd_bytes >= c.sizeof(fds):
                raise OverflowError('process or descriptor list truncated')
            if n < 0 or fd_bytes < 0:
                raise OSError('cannot inspect process')
            todo.extend((child, None) for child in kids[:n])
            live.update(processes=1, threads=t.threads, fds=fd_bytes // 8,
                        rss_mib=u.rss / 2**20, footprint_mib=u.footprint / 2**20)
            self.seen[pid, u.start] = Counter(cpu_ms=(u.user + u.system) * self.ms,
                                              interrupt_wakes=u.interrupt_wakes, package_wakes=u.package_wakes,
                                              switches=t.switches, read=u.read, written=u.written)
            if self.flavor == 6:
                self.seen[pid, u.start]['energy_nj'] = u.energy_nj
        for counters in self.seen.values():
            live.update(counters)
        return live


class EnergyTree(Tree):
    flavor, record = 6, EnergyUsage


def check_clock():
    # Detect a changed time unit/ABI rather than publishing systematically wrong CPU numbers.
    import time
    tree = Tree()
    start = tree.sample(os.getpid())['cpu_ms']
    t0 = time.process_time()
    while time.process_time() - t0 < .05:
        pass
    elapsed = tree.sample(os.getpid())['cpu_ms'] - start
    if not 0.9 < elapsed / (1000 * (time.process_time() - t0)) < 1.1:
        raise ValueError('libproc CPU clock differs from process_time')
