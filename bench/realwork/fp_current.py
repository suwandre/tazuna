"""Repeat the fp_045 tiny-fix comparison with the installed release binaries (macOS; 3 runs per setup).

  python3 bench/realwork/fp_current.py > bench/realwork/fp-<version>-mac.jsonl

Uses the same two plan routes as fp_045. Requires a fresh guard meter reading before and throughout each Claude run;
never probes for a reading, starts a paid fallback, or passes Claude credentials to the Qwen setups. No judge.
"""
import json, os, platform, shutil, signal, subprocess, sys, tempfile, time
from pathlib import Path

import fp_045 as fp

sys.path.insert(0, str(fp.HERE.parent))
import guard


def check_meter():
    if guard.ABORT.exists() or guard.PAUSE.exists():
        raise RuntimeError('usage guard paused or aborted')
    event = guard.latest_event()
    if not event:
        raise RuntimeError('no fresh Claude meter reading')
    _, util, _, extra = guard.reading(event[1])
    if extra or util >= min(guard.PAUSE_AT, guard.KILL_AT):
        raise RuntimeError(f'Claude meter blocked the run: {util}% used, overage={bool(extra)}')


def measured(argv, env, claude):
    if claude:
        check_meter()
    p = subprocess.Popen([sys.executable, fp.FOOT, *argv], env=env, stdout=subprocess.PIPE, text=True, start_new_session=True)
    until = time.monotonic() + 180
    try:
        while True:
            try:
                stdout, _ = p.communicate(timeout=2)
                break
            except subprocess.TimeoutExpired:
                if claude:
                    check_meter()
                if time.monotonic() >= until:
                    raise RuntimeError('tiny fix exceeded three minutes')
        if p.returncode:
            raise RuntimeError(f'footprint sampler exited {p.returncode}')
        return json.loads(stdout)
    finally:
        if p.poll() is None:
            os.killpg(p.pid, signal.SIGKILL)
            p.wait()


def main():
    if sys.platform != 'darwin' or len(sys.argv) != 1:
        sys.exit(__doc__)
    tazuna = shutil.which('tazuna')
    if not tazuna:
        sys.exit('tazuna not found')
    tv = subprocess.check_output([tazuna, '--version'], text=True).strip().split()[-1]
    fp.BINS = {tv: tazuna}
    keys = fp.keys()
    with tempfile.TemporaryDirectory(prefix='fp-current-') as tmp:
        for label, argv, extra in fp.setups(tmp, keys[fp.KEYENV]):
            claude = label == 'Claude Code' or 'claude CLI' in label
            key = 'CLAUDE_CODE_OAUTH_TOKEN' if claude else fp.KEYENV
            ver = fp.version('Claude Code') if claude else (tv if label.startswith('tazuna ') else fp.version(label))
            for i in range(3):
                with tempfile.TemporaryDirectory(dir=tmp) as home:
                    env = dict(PATH=os.environ['PATH'], LANG='en_US.UTF-8', HOME=home, CLAUDE_CONFIG_DIR=str(Path(home, 'claude')),
                               **{key: keys[key]}, **extra)
                    if label == 'OpenCode':  # provider package cache used in fp_045
                        env['HOME'] = str(fp.run.BENCH_HOMES / 'opencode-sub')
                    result = measured(argv, env, claude)
                    print(json.dumps(dict(setup=label, version=ver, run=i, machine='mac', macos=platform.mac_ver()[0], result=result)), flush=True)
                    if not result['fixed'] or not result['peak_rss_mb']:
                        sys.exit(f'{label}: did not observe both a fix and the harness; stopping, no retries')


if __name__ == '__main__':
    main()
