"""How long the screen holds after Enter: pc_ac's scripted session (own loop, local simulator) on a pc_repo repository.

    PC_TAZUNA=0.4.13 python bench/pc_send_held.py OUT.jsonl CASE ROUNDS LABEL STAGE [LABEL STAGE ...]

For each message: the time from Enter until its text leaves the message box's row on screen (the box empties as the
message goes). Before 0.4.14 git status of the whole tree ran first on the screen's thread. Each round runs every stage
once, in the order given; a stage holds bin/tazuna. Needs AC (pc_ac)."""
import contextlib, json, os, sys, tempfile, time
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent))
import pc_ac, pc_preflight as pc, pc_repo
from pc_large import Monitor, CLOCK
import pc_screen as screen
out, case, rounds = Path(sys.argv[1]), sys.argv[2], int(sys.argv[3])
stages = list(zip(sys.argv[4::2], (Path(p).resolve() for p in sys.argv[5::2])))
held = []
def submit(self, prompt):
    self.send(prompt.encode())
    if prompt not in self.drain(.35):
        raise ValueError('prompt not displayed')
    rows = list(self.screen.display)
    box = max(i for i, r in enumerate(rows) if prompt[:30] in r)
    t0 = CLOCK()
    self.send(b'\r')
    while CLOCK() - t0 < 3:
        self.tty.read(.002)
        if self.tty.data:
            self.decoder.feed(screen.drawing(bytes(self.tty.data))); self.tty.data.clear()
            rows = list(self.screen.display)
            if prompt[:30] not in rows[box]:
                held.append(round((CLOCK() - t0) * 1000, 1)); return
    held.append(None)
Monitor.submit = submit
with tempfile.TemporaryDirectory(prefix='pc-held-') as tmp:
    repo = Path(tmp).resolve() / 'repo'; repo.mkdir()
    pc_repo.prepare(repo, *pc_repo.CASES[case], dict(HOME=tmp, PATH=os.environ['PATH'], GIT_CONFIG_NOSYSTEM='1'))
    original = pc.workspace
    @contextlib.contextmanager
    def large(stage, name):
        with original(stage, name) as (exe, home, _, env):
            yield exe, home, repo, env
    pc.workspace = large
    for n in range(rounds):
        for label, stage in stages:
            held.clear()
            try:
                r = pc_ac.trial(stage, 'tazuna', 'session'); err = None
            except Exception as e:
                err = f'{type(e).__name__}: {e}'
            row = dict(build=label, round=n + 1, case=case, held_ms=list(held), error=err)
            print(json.dumps(row), flush=True)
            with out.open('a') as f: f.write(json.dumps(row) + '\n')
