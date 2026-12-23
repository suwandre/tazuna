"""Does every screen run on this Windows PC? Each one once and short, several at a time, so no number here is a result:

  python -X utf8 bench/windows/check.py [--only KIND,KIND] STAGE [SETUP ...]   # default: tazuna tazuna-claude claude

Prints one line a check and exits 1 if any failed. The full rows go to C:\\tz-bench\\logs\\check.jsonl: compare them with
another machine's, as a number can be wrong where every check passes (61 processes for one Claude Code, 2026-12-22). Run it
before a round and after a new version of a CLI.
"""
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import subprocess
import sys
import time

ROOT = Path(os.environ.get('TZ_BENCH_ROOT', 'C:/tz-bench'))
# Started as the bench user, it has that user's environment, not the caller's.
os.environ.update(TMP=str(ROOT / 'tmp'), TEMP=str(ROOT / 'tmp'), PYTHONPATH=str(ROOT / 'site'), PYTHONDONTWRITEBYTECODE='1')
os.environ.setdefault('PC_TAZUNA', '0.9.0')
sys.path[:0] = [str(Path(__file__).resolve().parents[1]), str(ROOT / 'site')]


def checks(setups):
    import pc_ac
    import pc_concurrent
    import pc_large
    import pc_repo
    import pc_session
    import pc_work
    for s in setups:
        cli = s.split('-')[0]
        yield 'launch', s if s in pc_repo.CLIS or s == cli else cli
        if s in pc_work.SETUPS:
            yield 'text', s
            if s in pc_work.READERS:
                yield 'read', s
        if s in pc_work.INTERACTIVE:
            yield 'ui', s
        if s in pc_session.SETUPS:
            yield 'session', s
            yield 'resume', s
        if s in pc_concurrent.SETUPS:
            yield 'three', s
            yield 'typing', s
            for case in pc_large.CASES:
                if case not in pc_large.READS or s in pc_large.READERS:
                    yield 'large-' + case, s
        if s in ('tazuna', 'tazuna-claude', 'claude'):
            for case in ('cancel', 'session'):
                yield 'ac-' + case, s
            yield 'external', s
            yield 'sustained', s
        if s == cli:
            yield 'network', s


def one(root, kind, setup):
    import pc_ac
    import pc_concurrent
    import pc_edges
    import pc_large
    import pc_network
    import pc_resume
    import pc_screen
    import pc_session
    import pc_typing
    import pc_work
    # Other checks run beside this one: their staged programs and their load are no reason to stop.
    pc_screen.check_staging = lambda _: []
    pc_concurrent.BUSY_LIMIT = 1.1
    if kind == 'launch':
        return pc_screen.trial(root, setup, 4)
    if kind in ('text', 'read', 'ui'):
        return pc_work.trial(root, setup, kind == 'read', kind == 'ui')
    if kind.startswith('large-'):
        return pc_large.trial(root, setup, kind[6:])
    if kind.startswith('ac-'):
        return pc_ac.trial(root, setup, kind[3:])
    if kind in ('external', 'sustained'):
        return pc_edges.trial(root, setup, kind, smoke=True)
    if kind == 'network':
        proxy = pc_network.Proxy()
        return pc_network.trial(root, setup, proxy, 8)
    return {'session': lambda: pc_session.trial(root, setup, 5), 'resume': lambda: pc_resume.trial(root, setup, 3),
            'three': lambda: pc_concurrent.trial(root, setup, 3), 'typing': lambda: pc_typing.trial(root, setup)}[kind]()


def profile():
    """What lies in this user's own folders, where no CLI should write: some ask Windows for them, whatever USERPROFILE."""
    home = Path.home()
    return {p for d in ('.', '.config', '.local/share', 'AppData/Local', 'AppData/Roaming') if (home / d).is_dir()
            for p in (home / d).iterdir()}


def main(args):
    if args[:1] == ['--one']:
        try:
            row = one(Path(args[1]).resolve(), *args[2:])
        except Exception as e:
            import traceback
            row = {'error': f'{type(e).__name__}: {e}', 'at': traceback.format_exc().strip().splitlines()[-3].strip()}
        print(json.dumps(row, ensure_ascii=False))
        return 0
    only = []
    if args[:1] == ['--only']:
        only, args = args[1].split(','), args[2:]
    if not args or not (Path(args[0]) / 'bin').is_dir():
        sys.exit(__doc__)
    import pc_windows
    pc_windows.check_network()

    def run(check):
        start = time.monotonic()
        try:
            p = subprocess.run([sys.executable, '-X', 'utf8', __file__, '--one', args[0], *check], capture_output=True,
                               text=True, encoding='utf-8', timeout=100)
            row = json.loads(p.stdout.splitlines()[-1]) if p.stdout.strip() else {'error': p.stderr[-300:]}
        except subprocess.TimeoutExpired:
            row = {'error': 'over 100 s'}
        failed = row.get('error') or row.get('stream_error')
        if check[0] == 'large-read' and row.get('lines') is not None:
            failed = None  # the CLIs cap a 10,000-line read on every system: the row records how much came
        print(json.dumps({'case': check[0], 'setup': check[1], **row}, ensure_ascii=False), file=full, flush=True)
        detail = {k: v for k, v in row.items() if k in ('error', 'stream_error', 'at', 'preview')} if failed else {
            k: v for k, v in row.items() if k in ('ready_ms', 'remaining', 'left_running', 'lines', 'complete', 'recovered', 'command_survivors')}
        print('FAIL' if failed else 'ok  ', *check, f'{time.monotonic() - start:.0f}s', json.dumps(detail, ensure_ascii=False), flush=True)
        return not failed

    todo = [c for c in dict.fromkeys(checks(args[1:] or ['tazuna', 'tazuna-claude', 'claude'])) if not only or c[0] in only]
    before = profile()
    full = (ROOT / 'logs' / 'check.jsonl').open('w', encoding='utf-8')
    # Eight at once on 32 threads made input take seconds, and checks failed that pass alone (2026-12-22).
    with ThreadPoolExecutor(3) as pool:
        good = list(pool.map(run, todo))
    print(f'{sum(good)} of {len(good)} passed')
    if strays := sorted(str(p) for p in profile() - before):
        print('new in the real profile: ' + ', '.join(strays))
    return 0 if all(good) else 1


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
