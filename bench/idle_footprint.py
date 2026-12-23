"""Offline interactive footprint on macOS: python3 bench/idle_footprint.py /path/to/tazuna [runs]

Starts each installed CLI without a prompt in a 120x40 PTY, in a clean HOME and an empty git repo. No external IP connections
(sandbox-exec), no credentials inherited. One process tree at a time. Rotates the starting CLI each repetition. Prints
one JSON row per launch; screen_hint is diagnostic, not proof that a composer accepted input.
"""
import json, os, platform, re, select, shutil, signal, statistics, struct, subprocess, sys, tempfile, time
from pathlib import Path
if sys.platform != 'win32':
    import fcntl, pty, termios

# On Windows the firewall does it (pc_windows.check_network): three placeholders, never run (`sandboxed`).
SANDBOX = ['env', '-u', 'TZ_BENCH_UNSET'] if sys.platform == 'linux' else ['', '', ''] if sys.platform == 'win32' else ['sandbox-exec', '-p', '(version 1)(allow default)(deny network-outbound (remote ip "*:*"))(allow network-outbound (remote ip "localhost:*"))']
# Strip terminal control strings including incomplete sequences at the end of the buffer. A cursor query is not a frame.
CONTROL = re.compile(rb'\x1b\][^\x07\x1b]*(?:\x07|\x1b\\|$)|\x1b[P_^].*?(?:\x1b\\|$)|\x1b\[[0-?]*[ -/]*[@-~]?|\x1b[()][A-Z0-9]?|\x1b.|[\x00-\x1f\x7f]', re.S)


def sandboxed(cmd):
    return cmd if sys.platform == 'win32' else SANDBOX + cmd


def visible(data):
    return CONTROL.sub(b'', data).decode('utf-8', 'ignore').strip()


def sample(root):
    rows = subprocess.check_output(['ps', '-axo', 'pid=,ppid=,rss=,time='], text=True)
    children, values = {}, {}
    for row in rows.splitlines():
        pid, ppid, rss, cpu = row.split()
        children.setdefault(int(ppid), []).append(int(pid))
        values[int(pid)] = (int(rss), sum(float(v) * unit for v, unit in zip(reversed(cpu.replace('-', ':').split(':')), (1, 60, 3600, 86400))))
    todo, rss, cpu = [root], 0, {}
    while todo:
        pid = todo.pop()
        if pid in values:
            r, cpu[pid] = values[pid]
            rss += r
            todo.extend(children.get(pid, []))
    return rss / 1024, cpu


# Match across PTY read boundaries, in order; answer each complete query only once.
QUERIES = {b'\x1b[6n': b'\x1b[1;1R', b'\x1b]11;?\x1b\\': b'\x1b]11;rgb:1818/1818/1818\x1b\\',
           b'\x1b]11;?\x07': b'\x1b]11;rgb:1818/1818/1818\x07', b'\x1b[c': b'\x1b[?1;2c', b'\x1b[?u': b'\x1b[?0u'}
QUERY = re.compile(b'|'.join(map(re.escape, QUERIES)))


def terminal_reply(tail, data, responsive):
    joined = tail + data
    reply = b''.join(QUERIES[m[0]] for m in QUERY.finditer(joined) if m.end() > len(tail) and (responsive or m[0] == b'\x1b[6n'))
    return joined[-(max(map(len, QUERIES)) - 1):], reply


def launch(cmd, work, env, *, responsive=False, seconds=10):
    if seconds <= 5:
        raise ValueError('seconds must include an idle window after second 5')
    t0 = time.monotonic()
    pid, fd = pty.fork()
    if not pid:
        try:
            os.chdir(work)
            fcntl.ioctl(0, termios.TIOCSWINSZ, struct.pack('HHHH', 40, 120, 0, 0))
            os.execvpe(SANDBOX[0], SANDBOX + cmd, env)
        finally:
            os._exit(127)
    first = None
    screen = bytearray()
    tail = b''
    next_sample = 0.02  # sample short-lived startup helpers more often than the settled UI
    rss, idle, cpu = [], [], {}
    baseline = status = None
    try:
        while True:
            elapsed = time.monotonic() - t0
            if elapsed >= next_sample:
                r, c = sample(pid)
                if c:
                    rss.append(r)
                    cpu.update(c)  # keep cumulative CPU of observed children after they exit
                    if elapsed >= 5:
                        idle.append(r)
                        if baseline is None:
                            baseline = (elapsed, sum(cpu.values()))
                if elapsed >= seconds:
                    break
                next_sample = elapsed + (0.05 if elapsed < 2 else 0.25)
            if select.select([fd], [], [], max(0, next_sample - (time.monotonic() - t0)))[0]:
                try:
                    data = os.read(fd, 65536)
                except OSError:
                    data = b''
                if not data:
                    break
                tail, reply = terminal_reply(tail, data, responsive)
                if reply:
                    os.write(fd, reply)
                screen.extend(data)
                if first is None and visible(screen):
                    first = round((time.monotonic() - t0) * 1000)
    finally:
        try:
            ended, status = os.waitpid(pid, os.WNOHANG)
            if not ended:
                status = None
                os.killpg(pid, signal.SIGKILL)
        except (PermissionError, ProcessLookupError):
            pass
        os.close(fd)  # release the terminal before waiting; macOS can block exit on pending output
        if status is None:
            # A CLI can leave the PTY process group. Always reap the actual child as well.
            try:
                os.kill(pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            os.waitpid(pid, 0)
    ok = status is None and elapsed >= seconds and first is not None and baseline is not None and idle
    hint = visible(screen).replace(str(work.parent), '<tmp>').replace(str(Path.home()), '~')
    hint = re.sub(r'(.)\1{5,}', r'\1\1\1', ' '.join(hint.split()))
    return {'first_text_ms': first, 'peak_rss_mib': round(max(rss), 1) if rss else None,
            'idle_rss_mib': round(statistics.median(idle), 1) if ok else None,
            'idle_cpu_pct': round(100 * (sum(cpu.values()) - baseline[1]) / (elapsed - baseline[0]), 2) if ok else None,
            'screen_hint': hint if len(hint) <= 380 else hint[:190] + ' … ' + hint[-190:], 'complete': bool(ok)}


def profile(name, home, work, env):
    # Trust only the synthetic empty project; skip first-run login/onboarding, without borrowing any real credentials.
    if name in ('claude', 'tazuna'):
        env.update(ANTHROPIC_API_KEY='sk-ant-offline-footprint', CLAUDE_CONFIG_DIR=str(home / '.claude'),
                   CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC='1', ANTHROPIC_BASE_URL='http://127.0.0.1:1', API_TIMEOUT_MS='1000')
        cfg = Path(env['CLAUDE_CONFIG_DIR']); cfg.mkdir(exist_ok=True)
        (cfg / '.claude.json').write_text(json.dumps({'hasCompletedOnboarding': True, 'theme': 'dark',
            'customApiKeyResponses': {'approved': [env['ANTHROPIC_API_KEY'][-20:]]},
            # Claude Code writes Windows paths with forward slashes here
            'projects': {p: {'hasTrustDialogAccepted': True} for p in {str(work), work.as_posix()}}}))
    elif name == 'codex':
        cfg = home / '.codex'; cfg.mkdir(exist_ok=True)
        if sys.platform == 'win32':
            env['CODEX_HOME'] = str(cfg)  # it asks Windows for the user's folder, not USERPROFILE
        (cfg / 'auth.json').write_text(json.dumps({'OPENAI_API_KEY': 'sk-offline-footprint'}))
        (cfg / 'config.toml').write_text(f'[projects.{json.dumps(str(work))}]\ntrust_level = "trusted"\n')
    elif name in ('hax', 'dirge'):
        if sys.platform == 'win32':  # as codex
            env.update(DIRGE_CONFIG_DIR=str(home / '.config/dirge'), DIRGE_DATA_DIR=str(home / '.local/share/dirge'))
        env['OPENAI_API_KEY'] = 'sk-offline-footprint'
        return ['--provider=openai', '--model=gpt-6']
    elif name in ('fx', 'pz', 'orcacode', 'maki'):
        env.update(OPENAI_API_KEY='sk-offline-footprint', ANTHROPIC_API_KEY='sk-ant-offline-footprint')
        if name == 'fx':
            env['AI_GATEWAY_API_KEY'] = 'offline-footprint'
    elif name in ('omp', 'pi'):
        env['OPENAI_API_KEY'] = 'sk-offline-footprint'
        if name == 'omp':
            cfg = home / '.omp' / 'agent'; cfg.mkdir(parents=True, exist_ok=True)
            (cfg / 'config.yml').write_text('setupVersion: 3\n')
    elif name == 'freehand':
        cfg = home / '.freehand'; cfg.mkdir(exist_ok=True)
        env.update(FREEHAND_HOME=str(cfg), OPENAI_API_KEY='sk-offline-footprint')
        (cfg / 'config.json').write_text(json.dumps({'projects': {str(work): 'trusted'}}))
    return {'opencode': ['--standalone'], 'codex': ['--no-daemon']}.get(name, [])


def main():
    if sys.platform != 'darwin' or len(sys.argv) not in (2, 3):
        sys.exit(__doc__)
    tazuna = os.path.abspath(sys.argv[1])
    if not os.path.isfile(tazuna) or not os.access(tazuna, os.X_OK):
        sys.exit('not an executable: ' + tazuna)
    cmds = [('tazuna', tazuna)]
    for name in ('claude', 'codex', 'freehand', 'pi', 'omp', 'opencode'):
        if exe := shutil.which(name):
            cmds.append((name, exe))
        else:
            print('skipping missing CLI: ' + name, file=sys.stderr)
    try:
        runs = int(sys.argv[2]) if len(sys.argv) == 3 else 3
    except ValueError:
        sys.exit('runs must be an integer')
    if runs < 1:
        sys.exit('runs must be positive')
    measure(cmds, runs)


def measure(cmds, runs, *, responsive=False, seconds=10):
    machine = subprocess.check_output(['sysctl', '-n', 'machdep.cpu.brand_string'], text=True).strip()
    for i in range(runs):
        start = i % len(cmds)
        for name, exe in cmds[start:] + cmds[:start]:
            # Keep the repo outside the user's home (no ancestor instructions); Codex won't put its helpers in $TMPDIR.
            with tempfile.TemporaryDirectory(dir=Path.home(), prefix='.idle-footprint-') as tmp, tempfile.TemporaryDirectory() as repo:
                home, work = Path(tmp, 'home'), Path(repo, 'repo').resolve()
                home.mkdir(); work.mkdir()
                env = dict(PATH=os.environ['PATH'], HOME=str(home), TERM='xterm-256color', LANG='en_US.UTF-8',
                           PI_TELEMETRY='0', PI_SKIP_VERSION_CHECK='1', OPENCODE_DISABLE_AUTOUPDATE='1',
                           DISABLE_AUTOUPDATER='1', DISABLE_TELEMETRY='1')
                subprocess.run(['git', 'init', '-q'], cwd=work, env=env, check=True)
                version = subprocess.check_output(SANDBOX + [exe, '--version'], env=env, cwd=work,
                                                  stderr=subprocess.DEVNULL, text=True, timeout=20).strip()
                result = launch([exe, *profile(name, home, work, env)], work, env, responsive=responsive, seconds=seconds)
                print(json.dumps({'setup': name, 'version': version, 'run': i + 1, 'cpu': machine,
                                  'macos': platform.mac_ver()[0], 'responsive': responsive, 'seconds': seconds, **result}, ensure_ascii=False), flush=True)


if __name__ == '__main__':
    main()
