"""Git work per turn in a large repository: python3 bench/pc_git_turns.py STAGE OUT.jsonl [CASE]

Runs pc_ac's scripted session (three prompts, one read, a 100-line diff; own loop on the local simulator) in a generated
repository (pc_repo CASE, default files: 100,000 tracked files) and logs every git call with a shim. The stage's bin/
holds tazuna and a `git` shim that runs the real git and appends start, end, the caller's command line and git's
arguments to $GIT_SHIM_LOG. One row per git call, with the caller (ui, engine) and the turn it fell in."""
import contextlib, json, os, shutil, subprocess, sys, tempfile, time
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent))
import pc_ac
import pc_preflight as pc
import pc_repo

root, out = Path(sys.argv[1]).resolve(), Path(sys.argv[2])
case = sys.argv[3] if len(sys.argv) > 3 else 'files'
if not (root / 'bin' / 'git').is_file():
    sys.exit('the stage needs the git shim in bin/')
with tempfile.TemporaryDirectory(prefix='pc-gitturns-') as tmp:
    repo = Path(tmp).resolve() / 'repo'
    repo.mkdir()
    log = Path(tmp) / 'git.log'
    genv = dict(HOME=tmp, PATH=os.environ['PATH'], GIT_CONFIG_NOSYSTEM='1')
    pc_repo.prepare(repo, *pc_repo.CASES[case], genv)
    original = pc.workspace

    @contextlib.contextmanager
    def large(stage, name):
        # pc_preflight.workspace with the generated repository in place of an empty one
        with original(stage, name) as (exe, home, _, env):
            env['GIT_SHIM_LOG'] = str(log)
            yield exe, home, repo, env

    pc.workspace = large
    marks = []
    _submit = pc_ac.Monitor.submit if hasattr(pc_ac, 'Monitor') else None
    from pc_large import Monitor
    _orig_submit = Monitor.submit
    def submit(self, text):
        marks.append(time.time())
        return _orig_submit(self, text)
    Monitor.submit = submit
    import pc_work
    _visible = pc_work.visible_answer
    def visible(screen, expected):
        try:
            return _visible(screen, expected)
        except ValueError:
            print('--- screen ---\n' + screen[-1500:] + '\n--- expected ---\n' + expected[:300], file=sys.stderr)
            raise
    pc_work.visible_answer = visible
    started = time.time()
    try:
        result = pc_ac.trial(root, 'tazuna', 'session')
    except Exception as e:
        result = dict(error=f'{type(e).__name__}: {e}')
    rows = []
    for line in log.read_text().splitlines():
        t0, t1, ppid, caller, args = line.split('\t')
        t0, t1 = float(t0), float(t1)
        # the shim cannot read its caller's command line inside the sandbox: the engine is the one that runs `git -C DIR`
        role = 'engine' if args.startswith('-C ') else 'ui'
        args = args.replace(str(repo), '<repo>').replace(str(repo).replace('/private', '', 1), '<repo>')
        turn = sum(1 for m in marks if m <= t0)
        rows.append(dict(at_ms=round((t0 - started) * 1000), ms=round((t1 - t0) * 1000, 1), role=role, turn=turn, git=args))
    with out.open('a') as f:
        f.write(json.dumps(dict(case=case, version=subprocess.check_output([root / 'bin' / 'tazuna', '--version'], text=True).strip(),
                                session=result, calls=rows)) + '\n')
    for r in rows:
        print(r)
