"""A/B of tazuna builds on the repository-size screen (pc_repo.py): one generated repository, launches alternating.

    PC_TAZUNA=0.4.11 python bench/pc_ab_repo.py OUT.jsonl CASE ROUNDS LABEL STAGE [LABEL STAGE ...]

CASE is pc_repo's small, files (100,000 tracked files) or history (10,000 commits). Each round launches every stage once,
in the order given, the first stage of the next round after the last of this one. A stage holds bin/tazuna."""
import json, os, shutil, sys, tempfile
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent))
from pc_concurrent import Headroom
import pc_repo

out, case, rounds = Path(sys.argv[1]), sys.argv[2], int(sys.argv[3])
stages = list(zip(sys.argv[4::2], (Path(p).resolve() for p in sys.argv[5::2])))
with tempfile.TemporaryDirectory(prefix='pc-repo-') as tmp:
    repo = Path(tmp).resolve() / 'repo'
    repo.mkdir()
    if shutil.disk_usage(repo).free < 10 * 2**30:
        sys.exit('less than 10 GiB available')
    env = dict(HOME=tmp, PATH=os.environ['PATH'], GIT_CONFIG_NOSYSTEM='1')
    pc_repo.prepare(repo, *pc_repo.CASES[case], env)
    Headroom().check(0, force=True)
    for n in range(rounds):
        for label, stage in stages:
            try:
                row = dict(label=label, case=case, round=n, **pc_repo.isolated_trial(stage, 'tazuna', repo, env))
            except Exception as e:
                row = dict(label=label, case=case, round=n, error=f'{type(e).__name__}: {e}')
            print(json.dumps({k: row.get(k) for k in ('label', 'round', 'first_ms', 'ready_ms', 'sent_ms', 'error')}), flush=True)
            with out.open('a') as f:
                f.write(json.dumps(row) + '\n')
