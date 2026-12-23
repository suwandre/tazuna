"""Warm Mac workspace screen: python3 bench/pc_repo.py STAGE OUTPUT.jsonl CASE [CLI ...]

Use a fresh output per case: small, files, history. Build only in a private temporary directory.
"""
from pathlib import Path
import os
import shutil
import subprocess
import sys
import tempfile
import time

from pc_concurrent import Headroom
import pc_preflight as pc
import pc_screen as screen
from pc_storage import size
import pc_work as work


CASES = {'small': (1, 1), 'files': (100000, 1), 'history': (1, 10000)}
CLIS = pc.native(('tazuna', 'claude', 'codex', 'pi', 'freehand', 'maki', 'dirge', 'omp', 'opencode'))


def commits(files, count):
    # Empty files isolate working-tree enumeration from source size and language servers.
    for n in range(count):
        yield f'commit refs/heads/main\ncommitter Bench <bench@example.org> {1700000000+n} +0000\ndata 4\nstep\n'
        if not n:
            for i in range(files):
                yield f'M 100644 inline src/d{i//500:03d}/file{i:06d}.txt\ndata 0\n\n'
        else:
            text = str(n)
            yield f'M 100644 inline src/d000/file000000.txt\ndata {len(text)}\n{text}\n'
        yield '\n'
    yield 'done\n'


def prepare(repo, files, count, env):
    def git(*args, data=None):
        # bytes: text mode would send git CRLF on Windows, where 100,000 files also take longer to write
        data = None if data is None else data.encode()
        limit = 600 if sys.platform == 'win32' else 90
        return subprocess.check_output(['git', *args], cwd=repo, env=env, input=data, timeout=limit).decode()
    git('init', '-q', '-b', 'main')
    git('fast-import', '--quiet', data=''.join(commits(files, count)))
    git('read-tree', 'HEAD')
    git('-c', 'checkout.workers=1', 'checkout-index', '-a')
    if (int(git('rev-list', '--count', 'HEAD')) != count or len(git('ls-files').splitlines()) != files
            or git('status', '--porcelain')):
        raise ValueError('incorrect fixture size or dirty working tree')


def trial(root, cli, repo):
    budget = Headroom()
    with pc.workspace(root, cli) as (exe, home, _, env):
        args = pc.profile(cli, home, repo, env)
        def settle(tty, tree, pid):
            samples = []
            start = time.monotonic()
            while time.monotonic() - start < 5:
                now = time.monotonic()
                if not samples or now - samples[-1][0] >= .1:
                    sample = tree.sample(pid)
                    budget.check(sample['rss_mib'])
                    samples.append((now, sample))
                tty.read(.02)
            if screen.MARK.decode() in screen.display(bytes(tty.data)):
                raise ValueError('input not cleared')
            return dict(settled=work.phase(samples, start + 3, samples[-1][0]))
        row = screen.launch([*pc.argv(exe), *args], repo, env, False, exercise=settle)
        if row.get('error'):
            raise ValueError(row['error'])
        if row['remaining'] and not screen.WINDOWS:  # there recorded in left_running and ended with the job
            raise RuntimeError('surviving workspace process')
        row.pop('preview', None)
        return row


def isolated_trial(root, cli, repo, env):
    # Every run starts from the same warm tree. Only move files created by this
    # launch in this benchmark's disposable repo, never an existing cache.
    cache = repo / '.dirge'
    if cache.exists() or cache.is_symlink():
        raise RuntimeError('unexpected pre-existing cache')
    try:
        return trial(root, cli, repo)
    finally:
        if cli == 'dirge' and cache.is_dir() and not cache.is_symlink():
            with tempfile.TemporaryDirectory(dir=repo.parent) as tmp:
                cache.rename(Path(tmp) / 'cache')
        if subprocess.check_output(['git', 'status', '--porcelain', '--ignored'], cwd=repo, env=env, timeout=60):
            raise RuntimeError('fixture changed; discard round')


def main(args):
    if sys.platform not in ('darwin', 'linux', 'win32') or len(args) < 3 or not (Path(args[0]) / 'bin').is_dir() or args[2] not in CASES:
        sys.exit(__doc__)
    root, output, case = Path(args[0]).resolve(), Path(args[1]), args[2]
    names = args[3:] or list(CLIS)
    if len(names) != len(set(names)) or set(names) - set(CLIS):
        sys.exit('choose distinct supported CLIs: ' + ', '.join(CLIS))
    budget = Headroom()
    with tempfile.TemporaryDirectory(prefix='pc-repo-') as tmp:
        repo = Path(tmp).resolve() / 'repo'
        repo.mkdir()
        if shutil.disk_usage(repo).free < 10 * 2**30:
            sys.exit('less than 10 GiB available')
        env = dict(HOME=tmp, PATH=os.environ['PATH'], GIT_CONFIG_NOSYSTEM='1')
        if sys.platform == 'win32':
            import pc_windows
            env.update(pc_windows.profile_env(Path(tmp) / 'home', Path(tmp)))
        prepare(repo, *CASES[case], env)
        budget.check(0, force=True)
        before = size(repo / '.git')
        work.run_matrix(root, output, names, f'repo-{case}-v2', dict(settle=5), (False,),
                        lambda cli, _: isolated_trial(root, cli, repo, env))
        print(case, CASES[case], 'Git logical bytes before runs:', before)


if __name__ == '__main__':
    main(sys.argv[1:])
