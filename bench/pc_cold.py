"""Cold launches without administrator rights: pc_screen's startup trial with the CLI's own files out of memory.

    PC_TAZUNA=0.4.17 python3 bench/pc_cold.py [--rounds N] STAGE OUT.jsonl CLI [CLI ...]

`purge` needs root. Instead, before a cold launch, every file of the CLI (its binary, or for a node CLI its whole
package and the node runtime) is mapped read-only and msync'd with MS_INVALIDATE, which drops its clean pages from the
file cache; mincore confirms it (`resident`, the share of those pages still in memory just before the launch). A warm
launch runs straight after the same CLI's previous launch. Each round runs cold and warm, alternating which goes first,
and rotates the CLI order. The installed files are launched, so macOS's check of a binary it has not seen is not part of
either. The system libraries stay in memory (the shared cache), so "cold" is the CLI's own files on first use after
they left memory, close to a first launch of the day but not a reboot. A file another running process maps (a running
`claude` while measuring Claude Code) can be faulted back in at once: `resident` shows it.

Windows has no mincore without rights: `resident` is null there, and `hard_faults` (pages the launch read from the disk)
tells cold from warm. What the bench user may not write stays in memory (node.exe in Program Files): `kept_bytes`.

STAGE/bin holds the CLIs as in pc_screen. Rows add `mode` (cold or warm), `resident`, `evicted_bytes` and the busy cores
before the launch; each launch waits for the host to be quiet. AC only; stops on unplug."""
import ctypes
import json
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import pc_preflight as pc  # noqa: E402
import pc_screen as screen  # noqa: E402

MS_INVALIDATE = 0x2
PROTOCOL = 'cold-start-v1'
if sys.platform == 'win32':
    import pc_windows
else:
    libc = ctypes.CDLL(None, use_errno=True)
    libc.mmap.restype = ctypes.c_void_p
    libc.mmap.argtypes = [ctypes.c_void_p, ctypes.c_size_t, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_longlong]
    libc.munmap.argtypes = [ctypes.c_void_p, ctypes.c_size_t]
    libc.msync.argtypes = [ctypes.c_void_p, ctypes.c_size_t, ctypes.c_int]
    libc.mincore.argtypes = [ctypes.c_void_p, ctypes.c_size_t, ctypes.POINTER(ctypes.c_ubyte)]
    PAGE = os.sysconf('SC_PAGE_SIZE')
TICKS = pc.host_clock()


def resident(path):
    """Share of the file's pages in memory."""
    size = os.path.getsize(path)
    if not size:
        return 1.0, 0
    pages = (size + PAGE - 1) // PAGE
    fd = os.open(path, os.O_RDONLY)
    try:
        addr = libc.mmap(None, size, 1, 1, fd, 0)  # PROT_READ, MAP_SHARED
        if addr in (None, ctypes.c_void_p(-1).value):
            raise OSError(ctypes.get_errno(), 'mmap')
        try:
            vec = (ctypes.c_ubyte * pages)()
            if libc.mincore(addr, size, vec):
                raise OSError(ctypes.get_errno(), 'mincore')
            return sum(1 for c in vec if c & 1), pages
        finally:
            libc.munmap(addr, size)
    finally:
        os.close(fd)


def files_of(stage, name):
    """The CLI's own files: its binary, or for a script its package and the interpreter it names."""
    if sys.platform == 'win32':
        argv = [Path(part) for part in pc.argv(pc.staged(stage, name))]
        if len(argv) == 1:
            return argv
        package = next(p for p in argv[1].parents if (p / 'package.json').is_file())
        return [argv[0]] + sorted(p for p in package.rglob('*') if p.is_file())
    exe = (stage / 'bin' / name).resolve()
    with open(exe, 'rb') as f:
        head = f.readline()
    if not head.startswith(b'#!'):
        return [exe]
    package = next((p for p in exe.parents if (p / 'package.json').is_file()), None)
    if package is None:
        raise ValueError(f'{name}: a script outside a package')
    words = head[2:].decode().split()
    interpreter = shutil.which(words[1] if Path(words[0]).name == 'env' else words[0])
    if interpreter is None:
        raise ValueError(f'{name}: no interpreter')
    return [Path(interpreter).resolve()] + sorted(p for p in package.rglob('*') if p.is_file() and not p.is_symlink())


def evict(path):
    size = os.path.getsize(path)
    if not size:
        return
    fd = os.open(path, os.O_RDONLY)
    if sys.platform == 'linux':
        # Linux drops a file's clean, unmapped pages on POSIX_FADV_DONTNEED; msync(MS_INVALIDATE) does not.
        try:
            os.posix_fadvise(fd, 0, 0, os.POSIX_FADV_DONTNEED)
        finally:
            os.close(fd)
        return
    try:
        addr = libc.mmap(None, size, 1, 1, fd, 0)
        if addr in (None, ctypes.c_void_p(-1).value):
            raise OSError(ctypes.get_errno(), 'mmap')
        try:
            if libc.msync(addr, size, MS_INVALIDATE):
                raise OSError(ctypes.get_errno(), 'msync')
        finally:
            libc.munmap(addr, size)
    finally:
        os.close(fd)


def share(files):
    if sys.platform == 'win32':
        return None
    shown = total = 0
    for f in files:
        r, p = resident(f)
        shown, total = shown + r, total + p
    return round(shown / total, 4) if total else 1.0


def quiet(limit=900):
    """Wait for 10 s under a quarter of the cores busy; returns the last window's busy cores."""
    calm, start = 0, time.monotonic()
    while time.monotonic() - start < limit:
        before = TICKS()
        time.sleep(2.5)
        busy = pc.busy_cores(before, TICKS(), os.cpu_count())
        calm = calm + 1 if busy < .25 * os.cpu_count() else 0
        if calm >= 4:
            return busy
    raise RuntimeError('host never went quiet')


def run(stage, output, names, rounds):
    screen.check_clock()
    versions = {}
    for name in names:
        with pc.workspace(stage, name) as (exe, home, work, env):
            versions[name] = pc.version(exe, work, env)
    if 'tazuna' in names and versions['tazuna'] != pc.TAZUNA:
        raise ValueError('wrong tazuna release')
    done = set()
    if output.exists():
        for row in map(json.loads, output.read_text().splitlines()):
            if row.get('protocol') != PROTOCOL or versions.get(row['setup']) != row['version']:
                raise ValueError('changed protocol or CLI version: start a new output')
            done.add((row['setup'], row['run'], row['mode']))
    files = {name: files_of(stage, name) for name in names}
    with output.open('a') as stream:
        for number in range(1, rounds + 1):
            shift = (number - 1) % len(names)
            modes = ('cold', 'warm') if number % 2 else ('warm', 'cold')
            for name in names[shift:] + names[:shift]:
                for mode in modes:
                    if (name, number, mode) in done:
                        continue
                    if screen.power_source() != 'AC Power':
                        raise RuntimeError('not on AC; resume on AC')
                    row = {'setup': name, 'version': versions[name], 'run': number, 'mode': mode, 'protocol': PROTOCOL}
                    try:
                        row['busy_before'] = quiet()
                        if mode == 'cold':
                            if sys.platform == 'win32':
                                row['kept_bytes'] = sum(f.stat().st_size for f in files[name] if not pc_windows.evict(f))
                            else:
                                for f in files[name]:
                                    evict(f)
                        row['evicted_bytes'] = sum(f.stat().st_size for f in files[name]) if mode == 'cold' else 0
                        row['resident'] = share(files[name])
                        row['power_before'] = screen.power_source()
                        row['pressure_before'] = screen.pressure()
                        row.update(screen.trial(stage, name, number, startup_only=True))
                        row['pressure_after'] = screen.pressure()
                        row['power_after'] = screen.power_source()
                        if row['power_before'] != row['power_after']:
                            row['error'] = 'power source changed during trial'
                    except (EOFError, OSError, ValueError, OverflowError, subprocess.SubprocessError) as e:
                        row['error'] = str(e)
                    screen.check_staging(stage)
                    print(json.dumps(pc.stamp(row), ensure_ascii=False), file=stream, flush=True)
                    print(name, number, mode, row.get('ready_ms'), row.get('resident'), row.get('error', ''), flush=True)


def main(args):
    rounds = 8
    if args[:1] == ['--rounds']:
        rounds, args = int(args[1]), args[2:]
    if sys.platform not in ('darwin', 'linux', 'win32') or len(args) < 3 or not (Path(args[0]) / 'bin').is_dir() or not 1 <= rounds <= 20:
        sys.exit(__doc__)
    run(Path(args[0]).resolve(), Path(args[1]), args[2:], rounds)


if __name__ == '__main__':
    main(sys.argv[1:])
