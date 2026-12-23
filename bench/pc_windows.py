"""Windows twin of pc_mac and pc_linux: a pseudoconsole, process-tree counters, the host CPU clock, memory and power.

  python -X utf8 bench/pc_windows.py      # self-test of this layer, about ten seconds, no CLI launched

The counters keep pc_mac's keys so the screens run unchanged; their meaning differs where Windows has no equivalent:
- cpu_ms: the process's cycle count over the time-stamp counter's rate. GetProcessTimes moves in 15.6 ms ticks, too
  coarse for an idle CLI.
- interrupt_wakes: context switches of its threads (Windows doesn't split voluntary ones off); package_wakes is 0.
- footprint_mib: the private working set (Task Manager's "Memory"); rss_mib is the whole working set.
- read, written: every byte through ReadFile and WriteFile, pipes and the console included, not storage I/O alone.
- fds: open handles of every kind.
Results from Windows are their own baseline: never pooled with the Mac's or Linux's.

The pseudoconsole (ConPTY) keeps a screen of its own and writes what changed on it, so the bytes that arrive here are
conhost's, not the CLI's. conhost runs outside the CLI's tree and is not counted in it.
"""
import ctypes as c
from ctypes import wintypes as w
from collections import Counter, deque
import os
import struct
import subprocess
import sys
import threading
import time

if not sys.flags.utf8_mode:
    sys.exit('run with python -X utf8: the rows and the screens are UTF-8')

# PC_OPEN_NETWORK=1 tries the scripts without the firewall. The rows say so and are not results.
OPEN = os.environ.get('PC_OPEN_NETWORK') == '1'

k = c.WinDLL('kernel32', use_last_error=True)
nt = c.WinDLL('ntdll')
P = c.POINTER


class Startup(c.Structure):
    # STARTUPINFOEXW
    _fields_ = [('cb', w.DWORD), ('reserved', w.LPWSTR), ('desktop', w.LPWSTR), ('title', w.LPWSTR),
                ('place', w.DWORD * 7), ('flags', w.DWORD), ('show', w.WORD), ('reserved2', w.WORD),
                ('reserved3', c.c_void_p), ('std', w.HANDLE * 3), ('attributes', c.c_void_p)]


class Process(c.Structure):
    _fields_ = [('process', w.HANDLE), ('thread', w.HANDLE), ('pid', w.DWORD), ('tid', w.DWORD)]


class JobLimits(c.Structure):
    # JOBOBJECT_EXTENDED_LIMIT_INFORMATION
    _fields_ = [('times', c.c_int64 * 2), ('flags', w.DWORD), ('sets', c.c_size_t * 2), ('active', w.DWORD),
                ('affinity', c.c_size_t), ('priority', w.DWORD), ('scheduling', w.DWORD), ('io', c.c_uint64 * 6),
                ('memory', c.c_size_t * 4)]


class Memory(c.Structure):
    _fields_ = [('length', w.DWORD), ('load', w.DWORD), ('total', c.c_uint64), ('available', c.c_uint64),
                ('rest', c.c_uint64 * 5)]


class Counters(c.Structure):
    # PROCESS_MEMORY_COUNTERS_EX2
    _fields_ = [('cb', w.DWORD), ('faults', w.DWORD), ('peak', c.c_size_t), ('working', c.c_size_t),
                ('pools', c.c_size_t * 4), ('commit', c.c_size_t * 3), ('private', c.c_size_t), ('shared', c.c_uint64)]


class Power(c.Structure):
    _fields_ = [('ac', c.c_ubyte), ('battery', c.c_ubyte), ('percent', c.c_ubyte), ('saver', c.c_ubyte),
                ('left', w.DWORD), ('full', w.DWORD)]


def declare(name, result, *args):
    f = getattr(k, name)
    f.restype, f.argtypes = result, args


declare('CreatePipe', w.BOOL, P(w.HANDLE), P(w.HANDLE), c.c_void_p, w.DWORD)
declare('CreatePseudoConsole', c.c_long, w.DWORD, w.HANDLE, w.HANDLE, w.DWORD, P(w.HANDLE))
declare('ResizePseudoConsole', c.c_long, w.HANDLE, w.DWORD)
declare('ClosePseudoConsole', None, w.HANDLE)
declare('InitializeProcThreadAttributeList', w.BOOL, c.c_void_p, w.DWORD, w.DWORD, P(c.c_size_t))
declare('UpdateProcThreadAttribute', w.BOOL, c.c_void_p, w.DWORD, c.c_size_t, c.c_void_p, c.c_size_t, c.c_void_p, c.c_void_p)
declare('DeleteProcThreadAttributeList', None, c.c_void_p)
declare('CreateProcessW', w.BOOL, w.LPCWSTR, w.LPWSTR, c.c_void_p, c.c_void_p, w.BOOL, w.DWORD, c.c_void_p, w.LPCWSTR,
        P(Startup), P(Process))
declare('CreateJobObjectW', w.HANDLE, c.c_void_p, w.LPCWSTR)
declare('SetInformationJobObject', w.BOOL, w.HANDLE, c.c_int, c.c_void_p, w.DWORD)
declare('QueryInformationJobObject', w.BOOL, w.HANDLE, c.c_int, c.c_void_p, w.DWORD, P(w.DWORD))
declare('TerminateJobObject', w.BOOL, w.HANDLE, w.UINT)
declare('AssignProcessToJobObject', w.BOOL, w.HANDLE, w.HANDLE)
declare('OpenProcess', w.HANDLE, w.DWORD, w.BOOL, w.DWORD)
declare('QueryFullProcessImageNameW', w.BOOL, w.HANDLE, w.DWORD, w.LPWSTR, P(w.DWORD))
declare('WaitForSingleObject', w.DWORD, w.HANDLE, w.DWORD)
declare('CloseHandle', w.BOOL, w.HANDLE)
declare('ReadFile', w.BOOL, w.HANDLE, c.c_void_p, w.DWORD, P(w.DWORD), c.c_void_p)
declare('WriteFile', w.BOOL, w.HANDLE, c.c_char_p, w.DWORD, P(w.DWORD), c.c_void_p)
declare('QueryProcessCycleTime', w.BOOL, w.HANDLE, P(c.c_uint64))
declare('QueryThreadCycleTime', w.BOOL, w.HANDLE, P(c.c_uint64))
declare('GetCurrentThread', w.HANDLE)
declare('K32GetProcessMemoryInfo', w.BOOL, w.HANDLE, P(Counters), w.DWORD)
declare('GetProcessHandleCount', w.BOOL, w.HANDLE, P(w.DWORD))
declare('GetProcessIoCounters', w.BOOL, w.HANDLE, P(c.c_uint64 * 6))
declare('GetProcessTimes', w.BOOL, w.HANDLE, *[P(c.c_uint64)] * 4)
declare('CreateFileW', w.HANDLE, w.LPCWSTR, w.DWORD, w.DWORD, c.c_void_p, w.DWORD, w.DWORD, w.HANDLE)
declare('GetSystemTimes', w.BOOL, P(c.c_uint64), P(c.c_uint64), P(c.c_uint64))
declare('GlobalMemoryStatusEx', w.BOOL, P(Memory))
declare('GetSystemPowerStatus', w.BOOL, P(Power))
nt.NtQuerySystemInformation.restype = c.c_long
nt.NtResumeProcess.argtypes = [w.HANDLE]
nt.NtQuerySystemInformation.argtypes = [c.c_int, c.c_void_p, w.ULONG, P(w.ULONG)]


def check(ok):
    if not ok:
        raise c.WinError(c.get_last_error())
    return ok


# Waits and sleeps end on the scheduler's tick, 15.6 ms unless a process asks for 1 ms; this holds for the runner alone.
c.WinDLL('winmm').timeBeginPeriod(1)

READY = threading.Condition()
JOBS = {}  # root pid: its Job, which lists the tree without a look at the whole system


class Job:
    """A process and all it starts, whoever their parent is later; they end with it."""

    def __init__(self):
        self.handle = check(k.CreateJobObjectW(None, None))
        limits = JobLimits(flags=0x2000)  # KILL_ON_JOB_CLOSE: nothing outlives the runner, even one that crashed
        check(k.SetInformationJobObject(self.handle, 9, c.byref(limits), c.sizeof(limits)))

    def members(self):
        ids = (c.c_size_t * 1025)()  # two DWORD counts, then the ids
        check(k.QueryInformationJobObject(self.handle, 3, ids, c.sizeof(ids), None))
        return list(ids[1:1 + (ids[0] >> 32)])

    def end(self):
        k.TerminateJobObject(self.handle, 1)
        # It returns before they are gone, and until then their files are locked (OMP's worker and its .node library).
        until = time.monotonic() + 5
        while self.members() and time.monotonic() < until:
            time.sleep(.01)
        k.CloseHandle(self.handle)


def popen(cmd, **options):
    """subprocess.Popen in a job of its own, for the headless runs: (process, job). Suspended until it is in the job."""
    job = Job()
    p = subprocess.Popen(cmd, creationflags=0x8000004, **options)  # CREATE_NO_WINDOW, CREATE_SUSPENDED
    try:
        check(k.AssignProcessToJobObject(job.handle, int(p._handle)))
        JOBS[p.pid] = job
        if nt.NtResumeProcess(int(p._handle)):
            raise OSError('NtResumeProcess')
    except OSError:
        p.kill()
        job.end()
        raise
    return p, job


class Pty:
    """A CLI on a pseudoconsole of its own, in a job object that ends with it."""

    def __init__(self, cmd, work, env, rows=40, columns=120):
        self.blocks, self.ended, self.left, self.at = deque(), False, [], None
        self.console = w.HANDLE()
        self.job = Job()
        theirs_in, self.input, self.output, theirs_out = (w.HANDLE() for _ in range(4))
        check(k.CreatePipe(c.byref(theirs_in), c.byref(self.input), None, 0))
        check(k.CreatePipe(c.byref(self.output), c.byref(theirs_out), None, 0))
        if failed := k.CreatePseudoConsole(rows << 16 | columns, theirs_in, theirs_out, 0, c.byref(self.console)):
            raise OSError(f'CreatePseudoConsole: {failed & 0xffffffff:#x}')
        k.CloseHandle(theirs_in)
        k.CloseHandle(theirs_out)
        size = c.c_size_t()
        k.InitializeProcThreadAttributeList(None, 2, 0, c.byref(size))
        attributes = c.create_string_buffer(size.value)
        check(k.InitializeProcThreadAttributeList(attributes, 2, 0, c.byref(size)))
        jobs = (w.HANDLE * 1)(self.job.handle)
        check(k.UpdateProcThreadAttribute(attributes, 0, 0x20016, self.console, c.sizeof(w.HANDLE), None, None))
        check(k.UpdateProcThreadAttribute(attributes, 0, 0x2000d, jobs, c.sizeof(jobs), None, None))
        # Empty standard handles: without them a runner with redirected output hands its own files to the CLI.
        start = Startup(cb=c.sizeof(Startup), flags=0x100, attributes=c.cast(attributes, c.c_void_p))
        block = c.create_unicode_buffer(''.join(f'{key}={value}\0' for key, value in sorted(env.items())) + '\0')
        made = Process()
        try:
            check(k.CreateProcessW(None, c.create_unicode_buffer(subprocess.list2cmdline(cmd)), None, None, False,
                                   0x80400, block, str(work), c.byref(start), c.byref(made)))
        except OSError:
            self.process = None
            k.ClosePseudoConsole(self.console)
            for handle in (self.input, self.output):
                k.CloseHandle(handle)
            self.job.end()
            raise
        finally:
            k.DeleteProcThreadAttributeList(attributes)
        k.CloseHandle(made.thread)
        self.process, self.pid = made.process, made.pid
        JOBS[self.pid] = self.job
        self.reader = threading.Thread(target=self.pull, daemon=True)
        self.reader.start()

    def pull(self):
        buffer, n = c.create_string_buffer(65536), w.DWORD()
        while k.ReadFile(self.output, buffer, len(buffer), c.byref(n), None):
            with READY:
                self.blocks.append((time.monotonic(), c.string_at(buffer, n.value)))
                READY.notify_all()
        with READY:
            self.ended = True
            READY.notify_all()

    def wait(self, timeout):
        return bool(wait_any([self], timeout))

    def recv(self):
        """One block, its arrival in `at`: the runner may have been busy with a sample when it came."""
        with READY:
            if not self.blocks:
                raise EOFError('terminal closed')
            self.at, data = self.blocks.popleft()
        return data

    def write(self, data):
        n = w.DWORD()
        check(k.WriteFile(self.input, bytes(data), len(data), c.byref(n), None))
        return n.value

    def raw(self):
        """Neither echo nor line input on the CLI's console: it reads keys itself."""
        if self.exited():
            raise EOFError('CLI exited')
        return not console_mode(self.pid) & 6

    def resize(self, rows, columns):
        if failed := k.ResizePseudoConsole(self.console, rows << 16 | columns):
            raise OSError(f'ResizePseudoConsole: {failed & 0xffffffff:#x}')

    def exited(self):
        return k.WaitForSingleObject(self.process, 0) == 0

    def close(self):
        if self.process is None:
            return
        # As a PTY's hangup: what is still on the console is told to close, and what lives on 0.3 s later is a leftover.
        k.ClosePseudoConsole(self.console)
        time.sleep(.3)
        self.left = [image(pid) for pid in self.job.members()]
        JOBS.pop(self.pid, None)
        self.job.end()
        k.WaitForSingleObject(self.process, 3000)
        self.reader.join(3)
        for handle in (self.input, self.output, self.process):
            k.CloseHandle(handle)
        self.process = None


# Reading a console's mode takes attaching to it, one console at a time, and its Ctrl-C and close then reach the reader
# too: a helper without a console of its own does it, so the runner keeps its own console and its life.
ASK = '''
import ctypes as c, sys
k = c.WinDLL('kernel32', use_last_error=True)
k.CreateFileW.restype = c.c_void_p
k.CreateFileW.argtypes = [c.c_wchar_p, c.c_uint32, c.c_uint32, c.c_void_p, c.c_uint32, c.c_uint32, c.c_void_p]
k.GetConsoleMode.argtypes = [c.c_void_p, c.c_void_p]
k.CloseHandle.argtypes = [c.c_void_p]
k.FreeConsole()  # a venv's python.exe starts the real one, which gets a console
for line in sys.stdin:
    mode, ok = c.c_uint32(), False
    if k.AttachConsole(int(line)):
        h = k.CreateFileW('CONIN$', 0xc0000000, 3, None, 3, 0, None)
        ok = k.GetConsoleMode(h, c.byref(mode))
        error = c.get_last_error()
        k.CloseHandle(h)
        k.FreeConsole()
    else:
        error = c.get_last_error()
    print(mode.value if ok else -error, flush=True)
'''
HELPER = None


def console_mode(pid):
    global HELPER
    if HELPER is None or HELPER.poll() is not None:
        HELPER = subprocess.Popen([sys.executable, '-I', '-c', ASK], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                  stderr=subprocess.DEVNULL, text=True, creationflags=0x8000000)  # CREATE_NO_WINDOW
    HELPER.stdin.write(f'{pid}\n')
    HELPER.stdin.flush()
    answer = HELPER.stdout.readline()
    if not answer:
        raise OSError('console helper ended')
    if int(answer) < 0:
        raise c.WinError(-int(answer))
    return int(answer)


def wait_any(ptys, timeout):
    """The terminals with output (or closed) within the timeout: select() for pseudoconsoles."""
    def ready():
        return [p for p in ptys if p.blocks or p.ended]
    with READY:
        return READY.wait_for(ready, max(timeout, 0)) or []


def cycles_per_ms():
    """The rate of the counter behind QueryProcessCycleTime. A preempted window counts too few: keep the highest."""
    me, a, b, best = k.GetCurrentThread(), c.c_uint64(), c.c_uint64(), 0
    for _ in range(15):
        k.QueryThreadCycleTime(me, c.byref(a))
        start = time.perf_counter()
        while (elapsed := time.perf_counter() - start) < .01:
            pass
        k.QueryThreadCycleTime(me, c.byref(b))
        best = max(best, (b.value - a.value) / elapsed / 1000)
    return best


RATE = cycles_per_ms()
BUFFER = c.create_string_buffer(4 << 20)


def processes():
    """{pid: (offset, parent, created)} into BUFFER, one SYSTEM_PROCESS_INFORMATION each."""
    global BUFFER
    needed = w.ULONG()
    while (status := nt.NtQuerySystemInformation(5, BUFFER, len(BUFFER), c.byref(needed))) & 0xffffffff == 0xc0000004:
        BUFFER = c.create_string_buffer(needed.value + (1 << 20))
    if status:
        raise OSError(f'NtQuerySystemInformation: {status & 0xffffffff:#x}')
    found, at = {}, 0
    while True:
        step, = struct.unpack_from('<I', BUFFER, at)
        created, = struct.unpack_from('<q', BUFFER, at + 0x20)
        pid, parent = struct.unpack_from('<QQ', BUFFER, at + 0x50)
        found[pid] = at, parent, created
        if not step:
            return found
        at += step


class Tree:
    """Cheap counters by handle on every sample (0.04 ms a process); threads and context switches need a snapshot of the
    whole system (5 ms), taken when the last is over 0.2 s old, so those two lag by up to that much."""

    def __init__(self):
        self.seen, self.switches, self.handles, self.threads, self.faults = {}, {}, {}, {}, {}
        self.looked, self.gone = 0, Counter()  # gone: the counters of the processes that ended, added up

    def __del__(self):
        for handle in self.handles.values():
            k.CloseHandle(handle)

    def usage(self, pid):
        """pc_mac's liveness probe (pc_edges): an object with the start the seen keys use, or None when gone."""
        from types import SimpleNamespace
        entry = processes().get(pid)
        return SimpleNamespace(start=entry[2]) if entry else None

    def remaining(self):
        now = processes()
        return sum(1 for pid, start in self.seen if pid in now and now[pid][2] == start)

    def look(self, root):
        """The tree from the parent links, with threads and context switches."""
        now = processes()
        children = {}
        for pid, (_, parent, created) in now.items():
            # A parent's pid can be reused: a child is never older than its parent.
            if parent in now and now[parent][2] <= created:
                children.setdefault(parent, []).append(pid)
        todo = [pid for pid, start in self.seen if pid in now and now[pid][2] == start] + [root]
        todo += JOBS[root].members() if root in JOBS else []
        pids = set()
        while todo:
            pid = todo.pop()
            if pid in pids or pid not in now:
                continue
            pids.add(pid)
            todo.extend(children.get(pid, []))
            at, _, created = now[pid]
            self.threads[pid, created], = struct.unpack_from('<I', BUFFER, at + 4)
            self.faults[pid, created], = struct.unpack_from('<I', BUFFER, at + 0x10)
            switches = self.switches.setdefault((pid, created), {})
            for i in range(self.threads[pid, created]):
                base = at + 0x100 + i * 0x50
                tid, = struct.unpack_from('<Q', BUFFER, base + 0x30)
                switches[tid], = struct.unpack_from('<I', BUFFER, base + 0x40)
        self.looked = time.monotonic()
        return pids

    def open(self, pid):
        """(pid, created) of a live process, its handle kept: it still answers for the CPU time after the exit."""
        # SYNCHRONIZE too: without it the wait in `sample` fails, and every ended process counted as alive (2026-12-22)
        handle = k.OpenProcess(0x101000, False, pid)
        if not handle:
            return None
        times = [c.c_uint64() for _ in range(4)]
        check(k.GetProcessTimes(handle, *map(c.byref, times)))
        key = pid, times[0].value
        if key in self.handles or times[1].value:
            k.CloseHandle(handle)
            return key if key in self.handles else None
        self.handles[key] = handle
        return key

    def sample(self, root):
        pids = self.look(root) if root not in JOBS or time.monotonic() - self.looked > .2 else JOBS[root].members()
        known = {pid for pid, _ in self.handles}
        for pid in pids:
            if pid not in known:
                self.open(pid)
        live, alive = Counter(), set()
        for key in list(self.handles):
            handle, cycles = self.handles[key], c.c_uint64()
            state = k.WaitForSingleObject(handle, 0)
            check(state in (0, 0x102))  # ended, or running
            check(k.QueryProcessCycleTime(handle, c.byref(cycles)))
            io = (c.c_uint64 * 6)()
            k.GetProcessIoCounters(handle, c.byref(io))
            total = sum(self.switches.get(key, {}).values())
            self.seen[key] = Counter(cpu_ms=cycles.value / RATE, interrupt_wakes=total, package_wakes=0, switches=total,
                                     read=io[3], written=io[4], hard_faults=self.faults.get(key, 0))
            if state == 0:
                k.CloseHandle(self.handles.pop(key))
                self.gone.update(self.seen[key])
                continue
            live.update(self.seen[key])
            memory, handles = Counters(cb=c.sizeof(Counters)), w.DWORD()
            check(k.K32GetProcessMemoryInfo(handle, c.byref(memory), memory.cb))
            k.GetProcessHandleCount(handle, c.byref(handles))
            alive.add(key[0])
            live.update(processes=1, threads=self.threads.get(key, 1), fds=handles.value,
                        rss_mib=memory.working / 2**20, footprint_mib=memory.private / 2**20)
        if root not in alive:
            raise ProcessLookupError('cannot sample root')
        live.update(self.gone)
        return live


def image(pid):
    """The path of a live process's program, or its pid where Windows won't say."""
    handle = k.OpenProcess(0x1000, False, pid)
    if not handle:
        return str(pid)
    path, size = c.create_unicode_buffer(1024), w.DWORD(1024)
    ok = k.QueryFullProcessImageNameW(handle, 0, path, c.byref(size))
    k.CloseHandle(handle)
    return path.value if ok else str(pid)


def evict(path):
    """Drop a file's pages from memory: Windows purges what it caches of a file when it is opened unbuffered, a program's
    code too when that open asks to write. False where the user may not write it (node.exe in Program Files)."""
    for access in (0xc0000000, 0x80000000):
        handle = k.CreateFileW(str(path), access, 7, None, 3, 0x20000000, None)  # FILE_FLAG_NO_BUFFERING
        if handle != w.HANDLE(-1).value:
            k.CloseHandle(handle)
            return access == 0xc0000000
    raise c.WinError(c.get_last_error())


def staged(root):
    """Programs from the stage still running, whoever started them: one can leave its job (a service, a scheduled task)."""
    prefix = str(root).lower().rstrip('\\') + '\\'
    return [path for pid in processes() if (path := image(pid)).lower().startswith(prefix)]


def profile_env(home, scratch):
    """What a Windows program needs to start, with every folder of the user's pointed at the trial's."""
    keep = ('SYSTEMROOT', 'SYSTEMDRIVE', 'WINDIR', 'COMSPEC', 'PATHEXT', 'PROGRAMFILES', 'PROGRAMFILES(X86)', 'PROGRAMDATA',
            'NUMBER_OF_PROCESSORS', 'PROCESSOR_ARCHITECTURE', 'OS')
    env = {key: os.environ[key] for key in keep if key in os.environ}
    roaming, local = home / 'AppData/Roaming', home / 'AppData/Local'
    for folder in (roaming, local):
        folder.mkdir(parents=True, exist_ok=True)
    return dict(env, USERPROFILE=str(home), HOMEDRIVE=home.drive, HOMEPATH=str(home)[len(home.drive):], APPDATA=str(roaming),
                LOCALAPPDATA=str(local), TEMP=str(scratch), TMP=str(scratch))


def check_network():
    """The CLIs must not reach the internet (the firewall's job); loopback stays open."""
    if OPEN:
        return
    import socket
    for host in ('1.1.1.1', '8.8.8.8'):
        try:
            socket.create_connection((host, 443), timeout=3).close()
        except OSError:
            continue
        raise RuntimeError(f'outbound traffic is open ({host}:443): close it for the bench first')


def check_clock():
    # process_time moves in 15.6 ms ticks: long enough for one tick to stay well inside the tolerance.
    tree = Tree()
    start, t0 = tree.sample(os.getpid())['cpu_ms'], time.process_time()
    while time.process_time() - t0 < .5:
        pass
    elapsed = tree.sample(os.getpid())['cpu_ms'] - start
    if not 0.9 < elapsed / (1000 * (time.process_time() - t0)) < 1.1:
        raise ValueError('cycle clock differs from process_time')


def host_clock():
    """Ticks as pc_preflight.busy_cores expects them: user, system, idle, nice. In ms, as it wraps at 32 bits."""
    def ticks():
        idle, kernel, user = c.c_uint64(), c.c_uint64(), c.c_uint64()
        check(k.GetSystemTimes(c.byref(idle), c.byref(kernel), c.byref(user)))
        # the kernel's time includes the idle time
        return [user.value // 10000, (kernel.value - idle.value) // 10000, idle.value // 10000, 0]
    return ticks


def pressure():
    """1 normal, 4 critical, like macOS's level: normal while over 10% of the memory is available."""
    memory = Memory(length=c.sizeof(Memory))
    check(k.GlobalMemoryStatusEx(c.byref(memory)))
    return 1 if memory.available > .1 * memory.total else 4


def power_source():
    power = Power()
    check(k.GetSystemPowerStatus(c.byref(power)))
    return {0: 'Battery Power', 1: 'AC Power'}.get(power.ac, 'unknown')


# A child that turns raw input on, spins 300 ms of CPU, starts a grandchild, then echoes keys until q.
CHILD = '''
import ctypes, subprocess, sys, time, msvcrt
k = ctypes.WinDLL('kernel32'); k.GetStdHandle.restype = ctypes.c_void_p
h = ctypes.c_void_p(k.GetStdHandle(-10)); m = ctypes.c_uint32()
k.GetConsoleMode(h, ctypes.byref(m)); k.SetConsoleMode(h, m.value & ~7)
t = time.perf_counter()
while time.perf_counter() - t < .3: pass
g = subprocess.Popen([sys.executable, '-c', 'import time; time.sleep(60)'])
print('up', flush=True)
while (x := msvcrt.getwch()) != 'q': print('<' + x + '>', end='', flush=True)
'''


def drain(pty, text, timeout=5):
    data, end = b'', time.monotonic() + timeout
    while text not in data:
        if time.monotonic() > end:
            raise TimeoutError(f'no {text!r} in {data[-300:]!r}')
        if pty.wait(.05):
            data += pty.recv()
    return data


def ended_children():
    """A program that ran 40 short ones is one process again, their CPU time kept."""
    code = "import subprocess, sys\nfor _ in range(40): subprocess.run(['cmd', '/c', 'exit'])\nprint('x', flush=True)\nsys.stdin.read()"
    p = subprocess.Popen([sys._base_executable, '-I', '-c', code], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
    try:
        tree, done = Tree(), threading.Event()
        threading.Thread(target=lambda: (p.stdout.read(1), done.set()), daemon=True).start()
        while not done.is_set():
            tree.sample(p.pid)
            time.sleep(.001)
        time.sleep(.3)
        row = tree.sample(p.pid)
        return dict(seen=len(tree.seen), processes=row['processes'], gone_cpu_ms=round(tree.gone['cpu_ms']))
    finally:
        p.stdin.close()
        p.wait(5)


def selftest():
    import json
    import statistics
    check_clock()
    out = dict(cycles_per_ms=round(RATE), pressure=pressure(), power=power_source())
    env = dict(os.environ)
    shell = Pty(['cmd.exe', '/d', '/q', '/k', 'echo ready'], os.getcwd(), env)
    try:
        drain(shell, b'ready')
        out['cmd_raw'] = shell.raw()  # a shell reads whole lines: False
    finally:
        shell.close()
    pty, tree = Pty([sys.executable, '-c', CHILD], os.getcwd(), env), Tree()
    try:
        drain(pty, b'up')
        out['child_raw'] = pty.raw()  # True
        asked = []
        for _ in range(20):
            t = time.perf_counter()
            pty.raw()
            asked.append(1000 * (time.perf_counter() - t))
        out['raw_ms'] = round(statistics.median(asked), 2)
        first = tree.sample(pty.pid)
        out['child'] = {key: round(first[key], 1) for key in ('cpu_ms', 'processes', 'threads', 'fds', 'rss_mib', 'footprint_mib')}
        costs, echoes = [], []
        for i in range(40):
            t = time.perf_counter()
            tree.sample(pty.pid)
            costs.append(1000 * (time.perf_counter() - t))
            key = b'abcdefghij'[i % 10:i % 10 + 1]
            t = time.perf_counter()
            pty.write(key)
            drain(pty, key)
            echoes.append(1000 * (time.perf_counter() - t))
        out['sample_ms'] = round(statistics.median(costs), 2)
        out['echo_ms'] = [round(statistics.median(echoes), 2), round(max(echoes), 2)]
        before = tree.sample(pty.pid)
        time.sleep(2)
        after = tree.sample(pty.pid)
        out['idle_2s'] = {key: round(after[key] - before[key], 3) for key in ('cpu_ms', 'switches')}
        pty.resize(30, 96)
        out['ended'] = ended_children()
        pty.write(b'q')
        t = time.perf_counter()
        while not pty.exited() and time.perf_counter() - t < 3:
            time.sleep(.002)
        time.sleep(.2)
        # the grandchild sleeps on after its parent: still seen by the tree and by the job
        out['after_exit'] = dict(exited=pty.exited(), remaining=tree.remaining(), members=len(pty.job.members()))
    finally:
        pty.close()
    time.sleep(.2)
    out['after_close'] = tree.remaining()
    print(json.dumps(out, indent=1))
    ok = (not out['cmd_raw'] and out['child_raw'] and out['child']['processes'] >= 2 and out['child']['cpu_ms'] >= 290
          and out['ended']['seen'] > 20 and out['ended']['processes'] == 1 and out['ended']['gone_cpu_ms'] > 0
          and out['after_exit']['exited'] and out['after_exit']['remaining'] >= 1 and not out['after_close'])
    sys.exit(0 if ok else 'self-test failed')


if __name__ == '__main__':
    selftest()
