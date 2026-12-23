"""Offline Mac setup check, NOT a timing run: python3 bench/pc_preflight.py STAGING_DIR

STAGING_DIR/bin contains one executable or symlink per CLI. Inspect the screen hints for
onboarding, errors and sign-in prompts. A live process alone is not a ready composer.
"""
import ctypes
from contextlib import contextmanager
import json
import os
from pathlib import Path
import signal
import subprocess
import sys
import tempfile
import time

import idle_footprint as idle


CLIS = ('tazuna', 'claude', 'codex', 'opencode', 'pi', 'omp', 'freehand', 'vibe', 'hermes',
        'maki', 'dirge', 'kilo', 'cline', 'aider', 'crush', 'goose', 'gemini', 'copilot',
        'cursor-agent', 'kimi', 'dsh', 'qwen')


def busy_cores(before, after, cores):
    # Mach HOST_CPU_LOAD_INFO: user, system, idle, nice. Counters are unsigned 32-bit.
    delta = [(b - a) % (1 << 32) for a, b in zip(before, after)]
    if len(delta) != 4 or not sum(delta):
        raise ValueError('invalid CPU sample')
    return round(cores * (sum(delta) - delta[2]) / sum(delta), 2)


def host_clock():
    if sys.platform == 'linux':
        import pc_linux
        return pc_linux.host_clock()
    if sys.platform == 'win32':
        import pc_windows
        return pc_windows.host_clock()
    lib = ctypes.CDLL(None)
    host = lib.mach_host_self()

    def ticks():
        values, count = (ctypes.c_uint32 * 4)(), ctypes.c_uint(4)
        if lib.host_statistics(host, 3, values, ctypes.byref(count)) or count.value != 4:
            raise OSError('cannot sample host CPU')
        return list(values)

    return ticks


def ambient():
    ticks, cores = host_clock(), os.cpu_count()
    windows = []
    before = ticks()
    for _ in range(5):
        time.sleep(1)
        after = ticks()
        windows.append(busy_cores(before, after, cores))
        before = after
    # Context only: host activity isn't the CPU time of the CLI process tree.
    return {'logical_cpus': cores, 'busy_cores': windows}


def native(names):
    """Freehand 0.1.6 has no Windows version (it exits and points to WSL)."""
    return tuple(name for name in names if sys.platform != 'win32' or name != 'freehand')


def stamp(row):
    """A Windows row measured without the network block says so: a check of the scripts, never a result."""
    if sys.platform == 'win32':
        import pc_windows
        if pc_windows.OPEN:
            row['network'] = 'open'
    return row


def staged(root, name):
    """STAGE/bin/NAME; on Windows NAME.exe, or a NAME.json holding the command (node and its script, an exe with DLLs)."""
    if sys.platform != 'win32':
        return root / 'bin' / name
    exe = root / 'bin' / (name + '.exe')
    return exe if exe.is_file() else exe.with_suffix('.json')


def argv(exe):
    return json.loads(exe.read_text()) if exe.suffix == '.json' else [str(exe)]


def version(exe, work, env):
    p = subprocess.Popen(idle.sandboxed([*argv(exe), '--version']), cwd=work, env=env,
                         stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                         start_new_session=True)
    try:
        out, err = p.communicate(timeout=20)
        output = out or err
    except subprocess.TimeoutExpired:
        try:
            if sys.platform == 'win32':
                p.kill()
            else:
                os.killpg(p.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        p.wait()
        raise TimeoutError('version check timed out') from None
    finally:
        p.stdout.close()
        p.stderr.close()
    lines = [idle.visible(line) for line in output.splitlines() if idle.visible(line)]
    if p.returncode or not lines:
        raise ValueError(f'version check failed (exit {p.returncode})')
    return lines[0][:120]


def profile(name, home, work, env):
    args = idle.profile(name, home, work, env)
    if name in ('hermes', 'kilo', 'goose', 'aider', 'crush'):
        env['OPENAI_API_KEY'] = 'sk-offline-footprint'
    if name == 'vibe':
        env['MISTRAL_API_KEY'] = 'offline-footprint'
        return ['--trust']
    if name == 'aider':
        return ['--no-check-update', '--no-analytics', '--no-show-release-notes', '--no-gitignore',
                '--model', 'gpt-4o']
    if name == 'cline':
        return ['--tui', '--provider', 'openai', '--key', 'sk-offline-footprint']
    if name == 'goose':
        return ['session', '--provider', 'openai', '--model', 'gpt-4o']
    if name == 'gemini':
        env['GEMINI_API_KEY'] = 'offline-footprint'
    return args


# The release under test. PC_TAZUNA=0.4.10 measures another one, into new output files.
TAZUNA = 'tazuna ' + os.environ.get('PC_TAZUNA', '0.4.9')


@contextmanager
def temporary(**where):
    """tempfile.TemporaryDirectory; on Windows a file can stay locked for a moment after its process or a scan of it."""
    folder = tempfile.TemporaryDirectory(**where)
    try:
        yield folder.name
    finally:
        until = time.monotonic() + (5 if sys.platform == 'win32' else 0)
        while True:
            try:
                folder.cleanup()
                break
            except PermissionError:
                if time.monotonic() > until:
                    raise
                time.sleep(.1)


@contextmanager
def workspace(root, name):
    exe = staged(root, name)
    if not exe.is_file() or not os.access(exe, os.X_OK):
        raise FileNotFoundError('missing executable')
    with temporary(dir=root) as tmp, temporary() as repo:
        home, work = Path(tmp) / 'home', Path(repo).resolve()
        home.mkdir()
        # Codex refuses to create its helpers when HOME is inside TMPDIR.
        scratch = Path(tmp) / 'scratch'
        scratch.mkdir()
        env = dict(PATH=str(root / 'bin') + os.pathsep + os.environ['PATH'], HOME=str(home),
                   TMPDIR=str(scratch) + '/', LANG='en_US.UTF-8', TERM='xterm-256color', PI_TELEMETRY='0',
                   PI_SKIP_VERSION_CHECK='1', OPENCODE_DISABLE_AUTOUPDATE='1',
                   DISABLE_AUTOUPDATER='1', DISABLE_TELEMETRY='1')
        if sys.platform == 'win32':
            import pc_windows
            env.update(pc_windows.profile_env(home, scratch))
        if name == 'hermes':
            # The launcher rewrites its interpreter path under HOME. Keep the dedicated
            # benchmark home across probes, never symlink its runtime into a temporary one.
            home = root / 'tools/hermes'
            if not (home / '.hermes/installs').is_dir() or home.resolve() == Path.home():
                raise FileNotFoundError('missing staged Hermes runtime')
            env['HOME'] = str(home)
        if name == 'kilo':
            env['KILO_DISABLE_AUTOUPDATE'] = '1'
        subprocess.run(['git', 'init', '-q'], cwd=work, env=env, check=True)
        yield exe, home, work, env


def probe(root, name):
    try:
        with workspace(root, name) as paths:
            return check(name, *paths)
    except FileNotFoundError as e:
        return {'error': str(e)}


def check(name, exe, home, work, env):
    release = version(exe, work, env)
    if name == 'dsh':
        # The bundled 0.3.0-rc.2 ships web and headless, not the example custom tui profile.
        env['DSH_HOME'] = str(home / '.dsh')
        subprocess.run(idle.SANDBOX + [str(exe), 'headless', '--help'], cwd=work, env=env,
                       stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                       check=True, timeout=20)
        return {'version': release, 'headless_only': True}
    args = profile(name, home, work, env)
    if name == 'tazuna' and release != TAZUNA:
        return {'version': release, 'error': f'expected {TAZUNA}'}
    result = idle.launch([str(exe), *args], work, env, responsive=True,
                         seconds=18 if name == 'kilo' else 7)
    return {'version': release, 'complete': result['complete'], 'screen_hint': result['screen_hint']}


def main():
    if sys.platform not in ('darwin', 'linux') or len(sys.argv) != 2:
        sys.exit(__doc__)
    root = Path(sys.argv[1]).resolve()
    if not (root / 'bin').is_dir():
        sys.exit('expected a staging directory with bin/')
    print(json.dumps({'preflight_only': True, **ambient()}), flush=True)
    failed = False
    for name in CLIS:
        try:
            result = probe(root, name)
        except (OSError, ValueError, subprocess.SubprocessError) as e:
            result = {'error': str(e)}
        print(json.dumps({'setup': name, **result}, ensure_ascii=False), flush=True)
        failed |= not (result.get('complete') or result.get('headless_only', False))
    if failed:
        sys.exit(1)


if __name__ == '__main__':
    main()
