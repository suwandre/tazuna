"""Build the public PC report from the pinned Mac measurements. No CLI launches or model calls."""
import argparse
from collections import defaultdict
from decimal import Decimal, ROUND_HALF_UP
from html import escape
import json
import math
from pathlib import Path
from statistics import median

if __package__:
    from .charts import FONT, THEMES, W, text
    from .pc_history import CHANGES
else:
    from charts import FONT, THEMES, W, text
    from pc_history import CHANGES


DOCS = Path(__file__).resolve().parent
DATA = DOCS.parent / 'bench/realwork'
VERSION = '0.4.9'
ROUND = '049-mac'
DATE = '2026-12-14'
MIB = 1024 ** 2
NAMES = {
    'tazuna': 'tazuna', 'tazuna-claude': 'tazuna via Claude CLI', 'tazuna-messages': 'tazuna (Messages)',
    'tazuna-responses': 'tazuna (Responses)', 'claude': 'Claude Code', 'pi': 'pi', 'omp': 'OMP',
    'opencode': 'OpenCode', 'freehand': 'Freehand', 'codex': 'Codex', 'dirge': 'Dirge', 'goose': 'Goose',
    'maki': 'Maki', 'aider': 'Aider', 'vibe': 'Mistral Vibe', 'kilo': 'Kilo Code', 'cline': 'Cline',
    'gemini': 'Gemini CLI', 'copilot': 'GitHub Copilot', 'cursor-agent': 'Cursor CLI', 'kimi': 'Kimi Code',
    'dsh': 'DeepSeek Harness', 'hermes': 'Hermes', 'qwen': 'Qwen Code', 'crush': 'Crush',
}


def filename(case):
    return f'pc-{case}-{ROUND}.jsonl'


def load(data, case):
    path = data / filename(case)
    rows = []
    for i, line in enumerate(path.read_text(encoding='utf-8').splitlines(), 1):
        try:
            row = json.loads(line)
        except json.JSONDecodeError as exc:
            raise ValueError(f'{path.name}:{i}: {exc.msg}') from exc
        if not isinstance(row, dict) or (row.get('setup') not in NAMES and not (case == 'energy' and row.get('setup') == 'control')):
            raise ValueError(f'{path.name}:{i}: unknown setup')
        rows.append(row)
    if not rows:
        raise ValueError(f'{path.name}: empty measurement file')
    return rows


def checked(values):
    values = list(values)
    if not values or any(type(v) not in (int, float) or not math.isfinite(v) or v < 0 for v in values):
        raise ValueError('missing or invalid measurement')
    return values


def p95(values):
    samples = sorted(checked(values))
    return samples[math.ceil(.95 * len(samples)) - 1]


def med(rows, key):
    return median(checked(key(r) if callable(key) else r[key] for r in rows))


def groups(rows, *, protocol, power=None, runs=3, coverage=False, **filters):
    """Group only one protocol and condition. A failed repetition never improves a median."""
    samples = defaultdict(list)
    seen = set()
    for r in rows:
        if any(r[k] != value for k, value in filters.items()):
            continue
        name = r['setup']
        if r['protocol'] != protocol:
            raise ValueError(f'{name}: unexpected protocol {r["protocol"]}')
        key = (name, r.get('batch'), r['run'])
        if key in seen:
            raise ValueError(f'duplicate trial {key}')
        seen.add(key)
        if r.get('quiet_exclusion') or r.get('stream_error'):
            continue
        if r.get('error') and not (coverage and r['error'] == 'incomplete or reordered tool output'):
            continue
        if r.get('complete') is False and not coverage:
            raise ValueError(f'{name}: incomplete measurement')
        if protocol == 'large-pages-v1' and (not r['complete'] or r['lines'] != 10000):
            raise ValueError(f'{name}: incomplete paged read')
        if protocol == 'concurrent-v1' and (r['overlap_s'] < 1.9 or len(r['echo_ms']) != r['count']):
            raise ValueError(f'{name}: incomplete concurrency group')
        if power and (r.get('power', r.get('power_before')) != power or r.get('power_after', power) != power):
            raise ValueError(f'{name}: unexpected power source')
        # For the command-stop probes the post-exit survivor count is itself the
        # outcome. Do not drop failed cancellations, but require eventual cleanup.
        # Smoke rows record it; the AC runner writes a row only after every tracked
        # process has exited and stops with an exception otherwise.
        stop_probe = protocol.startswith('edge-external-')
        cleaned = r.get('cleanup_verified', protocol == 'edge-external-ac-v1')
        if stop_probe and (not cleaned or r['calls'] != 2):
            raise ValueError(f'{name}: unverified command trial')
        if (r.get('remaining') and not stop_probe) or any(r.get(k, 1) != 1 for k in ('pressure', 'pressure_before', 'pressure_after')):
            raise ValueError(f'{name}: surviving process or elevated memory pressure')
        samples[name].append(r)
    for name, group in samples.items():
        if len(group) != runs or len({r.get('version') for r in group}) != 1:
            raise ValueError(f'{name}: expected {runs} qualifying runs of one version')
        if any(r.get('timing') != rows[0].get('timing') for r in group):
            raise ValueError(f'{name}: inconsistent workload timing')
    return dict(samples)


def paired_deltas(rows):
    pairs = groups(rows, protocol='idle-energy-v1', mode='battery')
    def by_run(name):
        return {r['run']: r['system_w'] for r in pairs[name]}
    baseline, measured = by_run('control'), by_run('tazuna')
    if len(baseline) != 3 or baseline.keys() != measured.keys():
        raise ValueError('unmatched battery controls')
    checked(baseline.values())
    checked(measured.values())
    return ', '.join(f'{1000 * (measured[i] - baseline[i]):+.1f}' for i in sorted(baseline))


def fmt(value, digits):
    if value is None:
        return '—'
    if isinstance(value, str):
        return value
    checked([value])
    rounded = Decimal(str(value)).quantize(Decimal(1).scaleb(-digits), rounding=ROUND_HALF_UP)
    return f'{rounded:,.{digits}f}'


def svg(title, subtitle, columns, rows, theme, same_scale=False, head='Terminal', tag=None):
    """Two zero-based bars per row. Use separate scales for different units."""
    palette = THEMES[theme]
    height = 105 + len(rows) * 34
    out = [text(16, 25, title, 17, weight=650), text(W-16, 24, f'M5 Pro  /  {tag or "v" + VERSION}', 12, 'ink2', 'end'),
           text(16, 47, subtitle, 12, 'ink2'), text(16, 81, head, 12, 'ink2', weight=600)]
    maxima = [max((v[j] for _, v in rows if v[j] is not None), default=0) for j in (0, 1)]
    if same_scale:
        maxima = [max(maxima)] * 2
    description = []
    for j, x in enumerate((192, 478)):
        out.append(text(x, 81, columns[j][0], 12, 'ink2', weight=600))
    for i, (name, values) in enumerate(rows):
        y = 106 + i * 34
        highlight = name.startswith('tazuna') and head == 'Terminal'
        fill = 'hi' if highlight or head != 'Terminal' else 'lo'
        weight = 650 if highlight else 400
        if highlight:
            out.append(f'<rect x="4" y="{y-16}" width="{W-8}" height="32" rx="5" fill="{{hi}}" opacity="{{band}}"/>')
        out.append(text(16, y+5, name, 13, weight=weight))
        labels = []
        for j, x in enumerate((192, 478)):
            v = values[j]
            label = fmt(v, columns[j][1])
            labels.append(f'{columns[j][0]}: {label}')
            if v is not None:
                width = 185 * v / (maxima[j] or 1)
                out.append(f'<rect x="{x}" y="{y-6}" width="185" height="12" rx="2" fill="{{grid}}"/>')
                out.append(f'<rect x="{x}" y="{y-6}" width="{width:.4f}" height="12" rx="2" fill="{{{fill}}}"/>')
            out.append(text(x+266, y+5, label, 13, anchor='end', weight=weight))
        description.append(name + ': ' + ', '.join(labels))
    body = '\n'.join(out)
    for key, color in palette.items():
        body = body.replace('{' + key + '}', color)
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {height}" width="{W}" height="{height}" '
            f'font-family="{FONT}" role="img" aria-labelledby="title desc">\n<title id="title">{escape(title)}</title>\n'
            f'<desc id="desc">{escape(subtitle.rstrip(".") + ". " + "; ".join(description))}</desc>\n{body}\n</svg>\n')


class Report:
    def __init__(self, data):
        self.data = data
        self.files = {}
        self.installs = load(data, 'storage')
        self.versions = {r['setup']: r['version'] for r in self.installs}
        if len(self.versions) != len(self.installs) or self.versions.get('tazuna') != f'tazuna {VERSION}':
            raise ValueError('duplicate install or wrong tazuna release')
        self.versions['tazuna-claude'] = self.versions['tazuna'] + ' / ' + self.versions['claude']
        for alias in ('tazuna-messages', 'tazuna-responses'):
            self.versions[alias] = self.versions['tazuna']
        self.lines = [f'<!-- Generated by python3 docs/pc_report.py. Edit the generator, not this file. -->\n'
                      f'# Terminal benchmarks: tazuna {VERSION}\n\n'
                      f'Apple M5 Pro, 48 GiB, macOS 26.6, {DATE}. [Methods and reproduction](../bench/PC.md)\n\n'
                      'These tests measure the terminal and its helpers, not model quality. The local simulator sends '
                      'the same replies to each client. **Own loop** means tazuna runs the agent directly. '
                      '**Via Claude CLI** includes the official `claude` process. Before the first message there is just one opening UI.\n\n'
                      'Medians unless noted. RSS sums the resident memory of the process tree and can count shared pages more than once. '
                      'CPU percentages are relative to one logical core. A dash means no comparable result, never zero. '
                      'Bars start at zero. Paired measurements of the same metric share a scale.\n\n'
                      'Sections: [Changes since 0.4.9](#changes-since-049), [Idle](#idle-resource-use), [Startup](#time-to-first-input), [Typing](#typing-and-resuming), '
                      '[Long sessions](#after-100-turns), [Ten minutes](#ten-minutes-of-steady-work), [Concurrency](#concurrent-sessions), '
                      '[Rendering](#rendering-a-large-diff), [Commands](#stopping-an-external-command), [Energy](#energy-while-waiting-and-streaming), '
                      '[Versions](#installation-and-versions).']

    def rows(self, case):
        rows = load(self.data, case)
        for r in rows:
            versions = r['versions'] if case == 'energy' else {r['setup']: r['version']}
            if r['setup'] != 'control' and r['setup'] not in versions:
                raise ValueError(f'{case}: missing setup version')
            for name, version in versions.items():
                if not version or self.versions.get(name) != version:
                    raise ValueError(f'{case}: {name} version differs from installation inventory')
        return rows

    def panel(self, heading, note, cases, columns, values, *, chart=None, common=False, same_scale=False, bars=(0, 1)):
        # Chart and accessible table use exactly the same rows, order and rounding.
        if not values:
            raise ValueError(f'{heading}: no qualifying measurements')
        ordered = sorted(values.items(), key=lambda pair: (pair[1][0] is None, pair[1][0], pair[0]))
        rows = [(NAMES[k] if common or k != 'tazuna' else 'tazuna own loop', v) for k, v in ordered]
        self.lines.extend(['## ' + heading, note])
        if chart:
            slug, subtitle = chart
            metrics = [columns[j] for j in bars]
            pairs = [(name, [v[j] for j in bars]) for name, v in rows]
            for theme in THEMES:
                self.files[f'img/pc-{slug}-{theme}.svg'] = svg(heading, subtitle, metrics, pairs, theme, same_scale)
            self.lines.append(f'<picture>\n  <source media="(prefers-color-scheme: dark)" srcset="img/pc-{slug}-dark.svg">\n'
                              f'  <img alt="{escape(heading)}. Values in the table below." src="img/pc-{slug}-light.svg">\n</picture>')
        table = ['| Terminal | ' + ' | '.join(label for label, _ in columns) + ' |', '|---|' + '---:|' * len(columns)]
        for name, numbers in rows:
            cells = [fmt(n, d) for n, (_, d) in zip(numbers, columns, strict=True)]
            table.append('| ' + name + ' | ' + ' | '.join(cells) + ' |')
        body = '\n'.join(table)
        if chart:
            body = '<details>\n<summary>All measurements</summary>\n\n' + body + '\n\n</details>'
        self.lines.append(body)
        self.lines.append('Raw data: ' + ', '.join(f'[{key}](../bench/realwork/{filename(key)})' for key in cases))

    def history(self):
        # Everything below this section is the 0.4.9 round; this one is the A/B of each change since, from the raw files.
        done = [(c, c.summary(self.data)) for c in CHANGES]
        latest = max((c.version.split(' → ')[1] for c in CHANGES), key=lambda v: tuple(map(int, v.split('.'))))
        rows = [(c.short, [100 * x['after'] / x['before'], 100 * x['limit'] / x['before']]) for c, x in done]
        title = f'Changes since {VERSION}'
        subtitle = 'tazuna after each change, and its regression limit, as a share of the build before. Lower is better'
        for theme in THEMES:
            self.files[f'img/pc-changes-{theme}.svg'] = svg(title, subtitle, [('After (% of before)', 0), ('Limit (% of before)', 0)], rows, theme,
                                                            same_scale=True, head='Change', tag=f'v{VERSION} to v{latest}')
        self.lines.extend([f'## {title}',
                           f'The sections after this one are the {VERSION} round. Since then each change was measured '
                           'against the build before it, alternating builds, on the same protocol. Not compared with other '
                           'CLIs, and not pooled across power sources. 0.4.10 also fixed Escape leaving a running command '
                           '([stopping an external command](#stopping-an-external-command) shows 0.4.9). **Limit** is the '
                           'regression limit for a later run of the same bench: the shipped median plus the larger of 10% and '
                           'twice the shipped samples\' spread; `bench/pc_regress.py` checks a run against it.',
                           f'<picture>\n  <source media="(prefers-color-scheme: dark)" srcset="img/pc-changes-dark.svg">\n'
                           f'  <img alt="{title}. Values in the table below." src="img/pc-changes-light.svg">\n</picture>'])
        table = ['| Change | Versions | Before | After | Limit | Samples | Power | Raw data |', '|---|---|---:|---:|---:|---:|---|---|']
        notes = []
        for c, x in done:
            unit = c.unit if c.unit.startswith('/') else ' ' + c.unit
            files = dict.fromkeys(stem for stem, _ in (c.before, c.after))
            links = ', '.join(f'[{i + 1}](../bench/realwork/{stem}.jsonl)' for i, stem in enumerate(files))
            name = c.metric + (f' ({len(notes) + 1})' if c.where else '')
            if c.where:
                notes.append(c.where)
            table.append(f'| {name} | {c.version} | {fmt(x["before"], c.digits)}{unit} | **{fmt(x["after"], c.digits)}{unit}** | '
                         f'{fmt(x["limit"], c.digits)}{unit} | {x["samples"][0]} / {x["samples"][1]} | {c.conditions} | {links} |')
        self.lines.append('\n'.join(table))
        self.lines.append('\n'.join(f'{i}. {n[0].upper() + n[1:]}.' for i, n in enumerate(notes, 1)))

    def build(self):
        ac, battery = 'AC Power', 'Battery Power'
        self.history()
        session = groups(self.rows('ac-session'), protocol='ac-session-v1', power=ac)
        stats = {n: (med(g, 'peak_mib'), med(g, 'cpu_ms') / 1000, med(g, 'terminal_bytes'), med(g, 'wakeups'))
                 for n, g in session.items()}
        own, stock = stats['tazuna'], stats['claude']
        self.panel('A scripted coding session',
                   f'The own loop peaked at **{own[0]:.2f} MiB** versus **{stock[0]:.2f} MiB** for Claude Code. '
                   f'The trade-off: **{own[1]:.3f} vs {stock[1]:.3f} CPU seconds** and **{own[2]/stock[2]:.1f}×** '
                   'the terminal output. Three sessions per setup on AC. Each includes idle time, three prompts, a verified '
                   'file read, a streamed diff, scrolling and a follow-up. Startup and shutdown are excluded.',
                   ['ac-session'], [('Peak RSS (MiB)', 2), ('CPU time (s)', 3), ('Terminal bytes', 0), ('Wakeups', 0)], stats,
                   chart=('session', 'Three prompts, a file read and a diff. Median of three offline sessions on AC. Lower is better'))
        idle = groups(self.rows('ac-idle'), protocol='ac-idle-v1', power=ac, runs=10)
        self.panel('Idle resource use',
                   'Ten 30-second windows per CLI on AC after five seconds to settle. Wakeups are interrupt wakeups, '
                   'not a measure of battery drain.', ['ac-idle'],
                   [('RSS (MiB)', 2), ('CPU (% of one core)', 3), ('Physical footprint (MiB)', 2), ('Wakeups/s', 2)],
                   {n: (med(g, 'rss_mib'), med(g, 'cpu_pct'), med(g, 'footprint_mib'),
                        med(g, lambda r: r['idle_interrupt_wakes'] / r['idle_s'])) for n, g in idle.items()},
                   common=True, chart=('idle', 'Opening screen before a message. Ten 30-second windows on AC. Lower is better'))
        startup = groups(self.rows('startup'), protocol='single-marker-v1-startup', power=ac, runs=20)
        self.panel('Time to first input',
                   'Twenty launches per CLI on AC, warm executable caches. Input means the first typed marker appeared '
                   'with terminal echo off. First text may be a splash. Differences smaller than the 10 ms polling bound '
                   'are not reliable.', ['startup'],
                   [('Input (ms)', 2), ('Input P95 (ms)', 1), ('First text (ms)', 2), ('Peak to input (MiB)', 1)],
                   {n: (med(g, 'ready_ms'), p95(r['ready_ms'] for r in g), med(g, 'first_ms'), med(g, 'peak_mib'))
                    for n, g in startup.items()}, common=True)
        repo = self.rows('repo')
        sizes = []
        for key in ('small', 'files', 'history'):
            protocol = f'repo-{key}-v2'
            sizes.append(groups([r for r in repo if r['protocol'] == protocol], protocol=protocol, power=battery))
        self.panel('Repository size and startup',
                   'Three warm launches per cell on battery. Compare one empty file with 100,000 tracked empty files '
                   'or a single file with 10,000 commits. This tests file count, not language indexing.', ['repo'],
                   [('Small repo (ms)', 1), ('100k files (ms)', 1), ('10k commits (ms)', 1)],
                   {n: tuple(med(group[n], 'ready_ms') for group in sizes) for n in sizes[0]}, common=True,
                   chart=('repo', 'Time to display typed input. One tracked file vs 100,000. Three launches on battery'),
                   same_scale=True)
        typing = groups(self.rows('typing'), protocol='typing-v1', power=battery)
        resume = groups(self.rows('resume'), protocol='resume-100-v1', power=battery)
        def latency(group, phase):
            if any(len(r['echo_ms'][phase]) != 100 for r in group):
                raise ValueError('incomplete typing samples')
            return p95(ms for r in group for ms in r['echo_ms'][phase])
        self.panel('Typing and resuming',
                   'Nearest-rank P95 over 300 single keys per phase, on battery. Measured at the terminal output, '
                   'not the display. Resume is the median of three fresh processes after 100 turns. Freehand lacked '
                   'confirmed partial output; OMP and OpenCode did not pass the typing check.', ['typing', 'resume'],
                   [('Idle P95 (ms)', 2), ('Streaming P95 (ms)', 2), ('Waiting P95 (ms)', 2), ('Resume (ms)', 1)],
                   {n: (latency(g, 'idle'), latency(g, 'stream'), latency(g, 'wait'), med(resume[n], 'resume_input_ms'))
                    for n, g in typing.items()}, chart=('typing', 'Keypress to terminal output. 300 keys per phase. Lower is better'),
                   same_scale=True)
        history = groups(self.rows('session'), protocol='pc-session-v1', power=battery)
        growth = {}
        for n, g in history.items():
            if any([s['turn'] for s in r['checkpoints']] != [0, 1, 10, 25, 50, 100] for r in g):
                raise ValueError('incomplete conversation checkpoints')
            growth[n] = (med(g, lambda r: r['checkpoints'][-1]['rss_mib']),
                         med(g, lambda r: r['home_after_exit'] - r['checkpoints'][0]['home_bytes']) / MIB,
                         med(g, lambda r: r['checkpoints'][1]['rss_mib']))
        self.panel('After 100 turns',
                   'Three accelerated text conversations per setup on battery. RSS is sampled after a short pause, '
                   'not peak memory. Storage growth is measured after exit in the isolated home, including logs and caches.',
                   ['session'], [('RSS at turn 100 (MiB)', 1), ('Storage growth (MiB)', 2), ('RSS at turn 1 (MiB)', 1)],
                   growth, chart=('history', 'Settled process memory and growth on disk. Three sessions per setup. Lower is better'))
        steady = groups(self.rows('edge-sustained-ac'), protocol='edge-sustained-ac-v1', power=ac)
        turns = [0, 5, 15, 30, 45, 60]
        if any([p['turn'] for p in r['checkpoints']] != turns for g in steady.values() for r in g):
            raise ValueError('incomplete ten-minute checkpoints')
        def at(turn, key='rss_mib'):
            return lambda r: r['checkpoints'][turns.index(turn)][key]
        def stored(r):
            return (r['checkpoints'][-1]['home_bytes'] - r['checkpoints'][0]['home_bytes']) / MIB
        values = {n: (med(g, at(60)), med(g, 'cpu_ms') / 1000, med(g, at(5)), med(g, lambda r: r['cleared']['rss_mib']),
                      med(g, lambda r: r['wakeups'] / r['seconds']), med(g, stored)) for n, g in steady.items()}
        own, stock = values['tazuna'], values['claude']
        self.panel('Ten minutes of steady work',
                   f'After 60 turns the own loop held **{own[0]:.1f} MiB** against **{stock[0]:.1f} MiB** for Claude Code, '
                   f'but used **{own[1]/stock[1]:.1f}×** its CPU time. '
                   'Three sessions per setup on AC, one at a time. Sixty turns on a fixed ten-second schedule: each '
                   'reply waits one second and streams 101 chunks, and every fifth turn first reads a new file. Memory '
                   'is settled RSS after a short pause, not peak. Afterwards `/new` (`/clear` in Claude Code) and one '
                   'more turn, verified to carry none of the earlier replies. Storage is the growth of the isolated home '
                   'during the work. CPU time and wakeups cover the ten minutes. On `/new` tazuna ends its engine or '
                   '`claude` process; Claude Code clears within its one process.', ['edge-sustained-ac'],
                   [('RSS at turn 60 (MiB)', 1), ('CPU time (s)', 2), ('RSS at turn 5 (MiB)', 1),
                    ('After reset (MiB)', 1), ('Wakeups/s', 1), ('Storage (MiB)', 2)],
                   values, chart=('steady', 'Settled memory after 60 turns and CPU time over ten minutes. Three sessions on AC. Lower is better'))
        concurrent = self.rows('concurrent')
        counts = (1, 3, 5, 10)
        by_count = [groups(concurrent, protocol='concurrent-v1', power=battery, count=k) for k in counts]
        self.panel('Concurrent sessions',
                   'Aggregate RSS during synchronized streams, three groups per size on battery. Sessions launched '
                   'separately. OpenCode and OMP stopped at three under the workstation memory budget. Freehand showed '
                   'the final answer but not confirmed partial text. OMP title generation was disabled.', ['concurrent'],
                   [(f'{k} session{"s" if k != 1 else ""} (MiB)', 1) for k in counts],
                   {n: tuple(med(group[n], lambda r: r['stream']['rss_mib']) if n in group else None
                             for group in by_count) for n in by_count[0]},
                   chart=('scale', 'Aggregate RSS during simultaneous streams. Dashes mark groups over the memory budget'),
                   same_scale=True, bars=(0, 3))
        self.other_panels(ac, battery)
        self.lines.extend(['## Rebuild', 'Run `python3 docs/pc_report.py` from the repository root, or add `--check` '
                           'to check for stale outputs without writing. The generator only reads the saved measurements. '
                           '[Benchmark notes and commands](../bench/PC.md#reproduce).'])
        self.files['PC-BENCHMARKS.md'] = '\n\n'.join(self.lines) + '\n'
        return self.files

    def other_panels(self, ac, battery):
        headless = self.rows('work')
        text_only, with_read = [groups(headless, protocol='local-text-v2', power=ac, read=flag)
                                for flag in (False, True)]
        self.panel('Headless tasks',
                   'Three runs per configuration on AC. An identical 807-byte answer, with or without a file read. '
                   'The own loop uses Chat Completions unless marked Responses or Messages. Neither native API variant '
                   'launches the Claude CLI. Codex and Freehand lacked comparable file readers.', ['work'],
                   [('Text peak (MiB)', 1), ('Text CPU (ms)', 0), ('Read + text peak (MiB)', 1)],
                   {n: (med(g, 'peak_mib'), med(g, 'cpu_ms'), med(with_read[n], 'peak_mib') if n in with_read else None)
                    for n, g in text_only.items()})
        ui = groups(self.rows('ui'), protocol='local-ui-v1', power=ac)
        self.panel('Live streaming',
                   'Two seconds waiting and two seconds streaming. Three runs on AC, including the UI and helpers but '
                   'not the terminal emulator. Freehand lacked confirmed partial output. OMP made an extra request.', ['ui'],
                   [('Stream RSS (MiB)', 1), ('Wait CPU (%)', 2), ('Stream CPU (%)', 2), ('Stream bytes', 0)],
                   {n: (med(g, lambda r: r['stream']['rss_mib']), med(g, lambda r: r['wait']['cpu_pct']),
                        med(g, lambda r: r['stream']['cpu_pct']), med(g, lambda r: r['stream']['terminal_bytes']))
                    for n, g in ui.items()})
        diff = groups(self.rows('large-diff'), protocol='large-diff-v1', power=battery)
        lines = groups(self.rows('large-lines'), protocol='large-lines-v1', power=battery)
        self.panel('Rendering a large diff',
                   'A fenced diff with 500 removals and 500 additions, not an applied edit. Compare with 1,000 lines '
                   'of plain text. Three streams per cell on battery. OMP made unexpected calls; Freehand did not '
                   'show intermediate rows at the midpoint.', ['large-diff', 'large-lines'],
                   [('Diff CPU (% of one core)', 2), ('Diff terminal bytes', 0), ('Text CPU (%)', 2), ('Text bytes', 0)],
                   {n: (med(g, lambda r: r['stream']['cpu_pct']), med(g, 'terminal_bytes'),
                        med(lines[n], lambda r: r['stream']['cpu_pct']), med(lines[n], 'terminal_bytes'))
                    for n, g in diff.items()}, chart=('diff', 'CPU during the stream and terminal traffic through settling. Lower is better'))
        paste = [groups(self.rows(f'large-paste{k}'), protocol=f'large-paste{k}-v1', power=battery) for k in (64, 1024)]
        self.panel('Large pastes',
                   'Three trials per size on battery. Time to echo the marker following the paste. The simulator required '
                   'the original payload. Unverified results are not times: OMP did not qualify, nor did Codex and OpenCode '
                   'at 1 MiB.', ['large-paste64', 'large-paste1024'],
                   [('64 KiB (ms)', 2), ('1 MiB (ms)', 2), ('1 MiB work peak (MiB)', 1)],
                   {n: (med(g, 'paste_echo_ms'), med(paste[1][n], 'paste_echo_ms') if n in paste[1] else None,
                        med(paste[1][n], 'peak_work_mib') if n in paste[1] else None) for n, g in paste[0].items()})
        single = groups(self.rows('large-read'), protocol='large-read-v1', power=battery, coverage=True)
        pages = groups(self.rows('large-pages'), protocol='large-pages-v1', power=battery)
        self.panel('Reading 10,000 lines',
                   'One call measures coverage only, including clipped output and Claude Code’s token limit. '
                   'Only the complete ten-page reads are timed. Times sum the gaps between tool requests and replies, '
                   'including local HTTP but not model delays. Three trials per cell on battery.', ['large-read', 'large-pages'],
                   [('Ten pages (ms)', 1), ('Lines in ten calls', 0), ('Lines in one call', 0)],
                   {n: (med(g, 'tool_ms'), med(g, 'lines'), med(single[n], 'lines')) for n, g in pages.items()})
        cancel = groups(self.rows('ac-cancel'), protocol='ac-cancel-v1', power=ac)
        def successes(g, key):
            return f'{sum(r[key] for r in g)}/{len(g)}'
        self.panel('Stopping a stream',
                   'One Escape during a six-second stream on AC. The server observes the first failed write, not the '
                   'instant the UI stops. A timely follow-up finished before the original deadline. OMP did not display '
                   'the follow-up prompt in time. This does not test other shortcuts.', ['ac-cancel'],
                   [('Early close', 0), ('Timely follow-up', 0), ('Disconnect observed (ms)', 1)],
                   {n: (successes(g, 'early_close'), successes(g, 'followup_before_deadline'),
                        med([r for r in g if r['early_close']], 'disconnect_ms') if any(r['early_close'] for r in g) else None)
                    for n, g in cancel.items()})
        external = groups(self.rows('edge-external-ac'), protocol='edge-external-ac-v1', power=ac)
        def stop_ms(g):
            times = [max(r['parent_ms'], r['child_ms']) for r in g if r['parent_ms'] is not None and r['child_ms'] is not None]
            return median(times) if times else None
        self.panel('Stopping an external command',
                   'One Escape on AC after verifying that a fixed shell script and its 12-second sleep are both running, '
                   'then a follow-up prompt. Separate from stopping a stream. Stopped means the shell and the sleep both '
                   'exited within four seconds; the time is the later exit, sampled every 50 ms. **Both tazuna paths '
                   'recovered but left the command running past CLI exit, where it finished normally.** The runner waited '
                   'for every leftover process to exit before the next trial.', ['edge-external-ac'],
                   [('Command stopped', 0), ('Follow-up worked', 0), ('Ran to completion', 0), ('Stop time (ms)', 0)],
                   {n: (f'{sum(r["parent_ms"] is not None and r["child_ms"] is not None for r in g)}/{len(g)}',
                        successes(g, 'recovered'), successes(g, 'completed_normally'), stop_ms(g))
                    for n, g in external.items()})
        energy = self.rows('energy')
        active = groups(energy, protocol='idle-energy-v1', mode='active')
        self.panel('Energy while waiting and streaming',
                   'macOS process estimates, **not battery drain**. Five seconds waiting and five seconds streaming. '
                   'Median of the per-run sums, three qualifying runs per setup after excluding noisy windows. '
                   'Freehand lacked confirmed partial text. OMP title generation was off. The separate whole-Mac '
                   f'idle pairs (tazuna minus control) measured {paired_deltas(energy)} mW; '
                   '[no battery-life conclusion](../bench/PC.md#quiet-window-energy-pilot-2026-12-14).',
                   ['energy'], [('Combined (mJ)', 2), ('Waiting (mW)', 2), ('Streaming (mW)', 2)],
                   {n: (med(g, lambda r: r['wait']['energy_mj'] + r['stream']['energy_mj']),
                        med(g, lambda r: r['wait']['process_mw']), med(g, lambda r: r['stream']['process_mw']))
                    for n, g in active.items()})
        resting = groups(energy, protocol='idle-energy-v1', mode='process')
        self.panel('Idle power estimates',
                   'Three accepted 30-second windows per CLI, on battery. These estimates cover the opening UI only '
                   'and do not capture all system costs of waking the processor.', ['energy'],
                   [('Process power (mW)', 3), ('CPU (%)', 4), ('Wakeups/s', 2)],
                   {n: (med(g, 'process_mw'), med(g, 'cpu_pct'), med(g, 'interrupt_wakes_s'))
                    for n, g in resting.items()}, common=True)
        installs = {}
        for row in self.installs:
            name = row['setup']
            runtime = row['external_runtime_bytes']
            version = ' '.join(row['version'].split())
            installs[name] = (row['installed_bytes'] / MIB, runtime / MIB if runtime else None,
                              escape(version).replace('|', '&#124;'))
        total = installs['tazuna'][0] + installs['claude'][0]
        self.panel('Installation and versions',
                   f'{len(installs)} installations. Tazuna plus the required Claude CLI: **{total:.2f} MiB**. '
                   'Logical install size, not download size. Shared Node or Python runtime estimates are separate. '
                   'DeepSeek includes the desktop bundle and Hermes the source checkout and managed tools. '
                   'A version check is not evidence of a usable interactive prompt.', ['storage'],
                   [('Installed (MiB)', 2), ('Shared runtime (MiB)', 1), ('Reported version', 0)], installs, common=True)


def publish(files, dest, check=False):
    stale = []
    for name, content in files.items():
        path = dest / name
        data = content.encode('utf-8')
        if path.is_file() and path.read_bytes() == data:
            continue
        if check:
            stale.append(name)
        else:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
    if stale:
        raise ValueError('missing or stale: ' + ', '.join(stale) + '; run python3 docs/pc_report.py')


def main(args=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true', help='fail on stale or missing output without writing')
    opts = parser.parse_args(args)
    try:
        files = Report(DATA).build()
        publish(files, DOCS, opts.check)
    except (OSError, ValueError, KeyError, TypeError, ZeroDivisionError) as error:
        parser.exit(1, f'PC report: {error}\n')
    print(f'{"Checked" if opts.check else "Generated"} docs/PC-BENCHMARKS.md and {len(files) - 1} SVGs')


if __name__ == '__main__':
    main()
