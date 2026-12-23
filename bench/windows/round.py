"""The full PC round on Windows, one step after the other, each resuming its own output:

  python -X utf8 bench/windows/round.py [STEP ...]      # default: every step; logs and rows in C:\\tz-bench\\logs

Started as the bench user by as_bench.ps1. Keeps the PC awake while it runs; plug it in and leave it alone. The steps are
linux/round.sh's, without the energy screens (Mac only). A step that fails is logged and the round goes on.
"""
import ctypes
import os
from pathlib import Path
import subprocess
import sys
import time

BENCH = Path(__file__).resolve().parents[1]
ROOT = Path(os.environ.get('TZ_BENCH_ROOT', 'C:/tz-bench'))
STAGE, LOGS = ROOT / 'stage', ROOT / 'logs' / os.environ.get('PC_ROUND', 'round-090')
CLIS = 'tazuna claude codex opencode pi omp vibe maki dirge kilo aider crush goose gemini copilot'.split()
SIX = 'tazuna claude goose maki dirge pi'.split()


def steps():
    yield 'storage', 'pc_storage.py', []
    yield 'screen', 'pc_screen.py', CLIS
    yield 'startup', 'pc_screen.py --startup', 'tazuna claude dirge maki goose pi'.split()
    yield 'work', 'pc_work.py', []
    yield 'ui', 'pc_work.py --ui', []
    yield 'session', 'pc_session.py', []
    yield 'concurrent1', 'pc_concurrent.py --rounds 1', []
    yield 'concurrent', 'pc_concurrent.py', []
    for case in 'lines diff read pages paste64 paste1024'.split():
        yield 'large-' + case, 'pc_large.py', [case]
    yield 'typing', 'pc_typing.py', []
    yield 'resume', 'pc_resume.py', []
    for case in 'small files history'.split():
        yield 'repo-' + case, 'pc_repo.py', [case]
    yield 'ac-cancel', 'pc_ac.py', ['cancel']
    yield 'ac-session', 'pc_ac.py', ['session']
    yield 'ac-idle', 'pc_ac.py', ['idle']
    yield 'external', 'pc_edges.py', ['external']
    for n in '123':
        yield 'sustained' + n, 'pc_edges.py --rounds ' + n, ['sustained']
    yield 'cold', 'pc_cold.py --rounds 10', SIX
    yield 'network', 'pc_network.py --rounds 3', [*SIX, 'codex', 'opencode']


def main(names):
    todo = [step for step in steps() if not names or step[0] in names]
    if not todo or (names and len(todo) != len(set(names))):
        sys.exit('steps: ' + ' '.join(name for name, *_ in steps()))
    if missing := [name for name in CLIS if not any((STAGE / 'bin' / (name + end)).is_file() for end in ('.exe', '.json'))]:
        sys.exit('not installed (install.sh): ' + ' '.join(missing))  # each step would stop at its version check
    LOGS.mkdir(parents=True, exist_ok=True)
    env = dict(os.environ, TMP=str(ROOT / 'tmp'), TEMP=str(ROOT / 'tmp'), PYTHONPATH=str(ROOT / 'site'),
               PYTHONDONTWRITEBYTECODE='1', PC_TAZUNA=os.environ.get('PC_TAZUNA', '0.9.0'))
    ctypes.windll.kernel32.SetThreadExecutionState(0x80000001)  # no sleep until this process ends
    with (LOGS / 'round.log').open('a', encoding='utf-8') as log:
        def say(text):
            print(time.strftime('%F %T'), text, file=log, flush=True)
        for name, script, args in todo:
            script, *options = script.split()
            # sustained and concurrent add their later rounds to the same rows
            out = LOGS / (name.rstrip('123') + '.jsonl')
            start = time.monotonic()
            say('start ' + name)
            # ten tazuna and Claude Code pairs starting at once pass 60% of 32 threads by themselves (2026-12-22)
            limit = {'PC_BUSY_LIMIT': '.95'} if name.startswith('concurrent') else {}
            command = [sys.executable, '-X', 'utf8', str(BENCH / script), *options, str(STAGE)]
            with (LOGS / (name + '.out')).open('ab') as o, (LOGS / (name + '.err')).open('ab') as e:
                if name == 'storage':
                    with out.open('wb') as rows:
                        code = subprocess.run(command, env=env | limit, stdout=rows, stderr=e).returncode
                else:
                    code = subprocess.run([*command, str(out), *args], env=env | limit, stdout=o, stderr=e).returncode
            say(f'end {name} rc={code} {time.monotonic() - start:.0f}s')
        say('DONE')


if __name__ == '__main__':
    main(sys.argv[1:])
