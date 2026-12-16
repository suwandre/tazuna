"""tazuna's measured changes since the 0.4.9 PC round, and the regression limits taken from them.

Each change is an A/B on the Mac that is already in bench/realwork: the build before, the build that shipped it, the
same protocol. A value is a list of per-run samples; the summary is their median. The limit for a later run of the same
bench is the shipped median plus max(10%, twice the shipped samples' spread), spread being (max - min) / median. Only
lower-is-better metrics are listed, so a later median above the limit is a regression. Read by docs/pc_report.py (the
report's history section) and bench/pc_regress.py (the check)."""
import json
import math
from pathlib import Path
from statistics import median

DATA = Path(__file__).resolve().parent.parent / 'bench/realwork'
FLOOR = 0.10


def label(row):
    return row.get('label', row.get('build'))


def ok(row):
    return not row.get('error') and not row.get('quiet_exclusion')


class Change:
    def __init__(self, key, short, metric, unit, digits, version, before, after, value, *, where='', conditions, command,
                 keep=lambda r: True):
        self.short = short  # the chart's row name
        self.key, self.metric, self.unit, self.digits, self.version = key, metric, unit, digits, version
        self.before, self.after = before, after  # (file stem, label or None for every row)
        self.value, self.where, self.conditions, self.command, self.keep = value, where, conditions, command, keep

    def samples(self, rows, wanted=None):
        """Per-run values of the rows with this label (any label if None) that pass this change's filter."""
        out = []
        for r in rows:
            if (wanted is not None and label(r) != wanted) or not ok(r) or not self.keep(r):
                continue
            for v in self.value(r):
                if type(v) not in (int, float) or not math.isfinite(v) or v < 0:
                    raise ValueError(f'{self.key}: invalid sample {v!r}')
                out.append(v)
        return out

    def side(self, which, data=DATA):
        stem, wanted = which
        rows = [json.loads(line) for line in (data / f'{stem}.jsonl').read_text(encoding='utf-8').splitlines()]
        values = self.samples(rows, wanted)
        if len(values) < 2:
            raise ValueError(f'{self.key}: {stem} has {len(values)} qualifying samples for {wanted!r}')
        return values

    def summary(self, data=DATA):
        before, after = self.side(self.before, data), self.side(self.after, data)
        shipped = median(after)
        spread = (max(after) - min(after)) / shipped if shipped else 0
        margin = max(FLOOR, 2 * spread)
        return dict(before=median(before), after=shipped, samples=(len(before), len(after)), spread=spread,
                    margin=margin, limit=shipped * (1 + margin))


def per_run(key, scale=1):
    return lambda r: [r[key] * scale]


SUSTAINED = 'PC_TAZUNA=<ver> TURNS={turns} python3 bench/pc_ab_sustained.py OUT.jsonl {setup} NEW <stage> NEW <stage>'
CHANGES = [
    Change('steady-cpu', '10 min CPU, own', 'Ten minutes of steady work, own loop: CPU time', 's', 1, '0.4.10 → 0.4.12',
           ('pc-ab-sustained-0412-ac-mac', '0.4.10'), ('pc-ab-sustained-0412-ac-mac', '0.4.12'), per_run('cpu_ms', 1e-3),
           conditions='AC, Mac quiet', command=SUSTAINED.format(turns=60, setup='tazuna')),
    Change('steady-cpu-claude', '10 min CPU, Claude', 'Ten minutes of steady work, via Claude CLI: CPU time', 's', 1, '0.4.10 → 0.4.12',
           ('pc-ab-sustained-claude-0412-ac-mac', '0.4.10'), ('pc-ab-sustained-claude-0412-ac-mac', '0.4.12'),
           per_run('cpu_ms', 1e-3), conditions='AC, Mac quiet', command=SUSTAINED.format(turns=60, setup='tazuna-claude')),
    Change('steady-wakeups', '10 min wakeups', 'Ten minutes of steady work, own loop: wakeups', '/s', 1, '0.4.10 → 0.4.12',
           ('pc-ab-sustained-0412-ac-mac', '0.4.10'), ('pc-ab-sustained-0412-ac-mac', '0.4.12'),
           lambda r: [r['wakeups'] / r['seconds']], conditions='AC, Mac quiet',
           command=SUSTAINED.format(turns=60, setup='tazuna')),
    Change('steady-bytes', '10 min output', 'Ten minutes of steady work, own loop: terminal output', 'MB', 2, '0.4.12 → 0.4.13',
           ('pc-ab-sustained-bytes-mac', '0.4.12'), ('pc-ab-sustained-bytes-mac', 'bytes'), per_run('terminal_bytes', 1e-6),
           conditions='AC, Mac quiet', command=SUSTAINED.format(turns=60, setup='tazuna')),
    Change('turns-bytes', '10 turns output', 'Ten streamed turns, own loop: terminal output', 'KB', 0, '0.4.15 → 0.4.16',
           ('pc-scroll-bytes-mac', '0.4.15'), ('pc-scroll-bytes-mac', '0.4.16 candidate'), per_run('terminal_bytes', 1e-3),
           conditions='AC, Mac quiet', command=SUSTAINED.format(turns=10, setup='tazuna')),
    Change('idle-wakeups', 'Wakeups at rest', 'Opening screen at rest: wakeups', '/s', 1, '0.4.10 → 0.4.11',
           ('pc-ac-idle-0411-mac', None), ('pc-ac-idle-rest-mac', None), lambda r: [r['idle_interrupt_wakes'] / r['idle_s']],
           keep=lambda r: r.get('setup') == 'tazuna',
           where='the before build is 0.4.11 without the change, i.e. 0.4.10\'s loop', conditions='AC',
           command='PC_TAZUNA=<ver> python3 bench/pc_ac.py <stage> OUT.jsonl idle tazuna --rounds 5'),
    Change('paste-peak', '1 MiB paste peak', '1 MiB paste: peak memory of the screen process', 'MiB', 1, '0.4.11 → 0.4.12',
           ('pc-paste-mem-paste1024-mac', '0.4.11'), ('pc-paste-mem-paste1024-mac', '0.4.12'), per_run('ui_peak_mib'),
           conditions='battery', command='PC_TAZUNA=<ver> python3 bench/pc_paste_mem.py OUT.jsonl paste1024 5 NEW <stage>'),
    Change('send-later', 'Later message wait', '100,000 files: a later message waits to leave the box', 'ms', 1, '0.4.13 → 0.4.14',
           ('pc-send-held-files-mac', '0.4.13'), ('pc-send-held-files-mac', '0.4.14'), lambda r: r['held_ms'][1:],
           where='the two later messages of five sessions per build, pooled', conditions='AC, Mac in use',
           command='PC_TAZUNA=<ver> python3 bench/pc_send_held.py OUT.jsonl files 5 NEW <stage>'),
    Change('send-first', 'First message wait', '100,000 files: the first message waits to leave the box', 'ms', 1, '0.4.15 → 0.4.16',
           ('pc-send-held-first-mac', '0.4.15'), ('pc-send-held-first-mac', '0.4.16 candidate'),
           lambda r: [r['held_ms'][0]], conditions='AC, Mac in use',
           command='PC_TAZUNA=<ver> python3 bench/pc_send_held.py OUT.jsonl files 5 NEW <stage>'),
    Change('git-turn', 'Git per turn', '100,000 files: git per turn', 'ms', 0, '0.4.15 → 0.4.16',
           ('pc-git-turns-files-0416-mac', '0.4.15'), ('pc-git-turns-files-0416-mac', '0.4.16 candidate'),
           lambda r: [sum(c['ms'] for c in r['calls'] if c['turn'] == t) for t in (1, 2)],
           where='turns 1 and 2 of one session per build, every caller', conditions='AC',
           command='python3 bench/pc_git_turns.py <stage with git shim> OUT.jsonl files'),
    Change('start-empty', 'Launch, empty repo', 'Launch in an empty repository: a typed key shows', 'ms', 1, '0.4.16 → 0.4.17',
           ('pc-start-ab-batt-mac', '0.4.16'), ('pc-start-ab-batt-mac', '0.4.17 candidate'), per_run('key_shown_ms'),
           keep=lambda r: r['case'] == 'empty', conditions='battery',
           command='python3 bench/pc_start_ab.py 5 OUT.jsonl NEW <stage>'),
    Change('start-files', 'Launch, 100k files', 'Launch at 100,000 files: a typed key shows', 'ms', 1, '0.4.16 → 0.4.17',
           ('pc-start-ab-batt-mac', '0.4.16'), ('pc-start-ab-batt-mac', '0.4.17 candidate'), per_run('key_shown_ms'),
           keep=lambda r: r['case'] == 'files', conditions='battery',
           command='python3 bench/pc_start_ab.py 3 OUT.jsonl NEW <stage> --files'),
    Change('launch-input', 'Launch round input', 'Launch round: input ready', 'ms', 1, '0.4.9 → 0.4.17',
           ('pc-startup-049-mac', None), ('pc-startup-0417-mac', None), per_run('ready_ms'),
           keep=lambda r: r.get('setup') == 'tazuna', where='twenty fresh launches each, the other CLIs interleaved',
           conditions='AC', command='PC_TAZUNA=<ver> python3 bench/pc_screen.py --startup <stage> OUT.jsonl tazuna'),
]
BY_KEY = {c.key: c for c in CHANGES}
