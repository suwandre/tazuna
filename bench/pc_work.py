"""Offline PC pilot: python3 bench/pc_work.py [--ui] STAGE OUTPUT.jsonl [SETUP ...]

Fresh repo, disposable credentials, macOS sandbox restricting outbound IP to the simulator.
Only count complete workloads. The simulator and sampler are outside the CLI tree.
"""
import json
import os
from pathlib import Path
import re
import signal
import subprocess
import sys
import tempfile
import time

import guard
import pc_preflight as pc
from pc_screen import check_clock, check_staging, display, idle_metrics, launch, power_source, pressure, raw, Tree
from pc_sim import FILE, PROOF, simulate
if sys.platform == 'win32':
    import pc_windows


OWN = {'tazuna': 'pc-fixture', 'tazuna-responses': 'gpt-fixture', 'tazuna-messages': 'claude-fixture'}
SETUPS = pc.native((*OWN, 'tazuna-claude', 'claude', 'pi', 'omp', 'freehand', 'codex'))
# No shell emulation for clients without a dedicated file reader.
READERS = (set(SETUPS) | {'opencode'}) - {'freehand', 'codex'}
TIMING = dict(delay=2, interval=.02, chunks=101)
PROTOCOL = 'local-text-v2'
INTERACTIVE = pc.native(('tazuna', 'tazuna-claude', 'claude', 'pi', 'omp', 'freehand', 'codex'))
APIS = {'tazuna-responses': 'responses', 'codex': 'responses', 'tazuna-messages': 'messages',
        'tazuna-claude': 'messages', 'claude': 'messages'}


def command(setup, fixture, exe, home, work, env, interactive=False):
    cli = setup.split('-')[0]
    pc.profile(cli, home, work, env)
    # The idle smoke profile's 1 s deadline is shorter than a simulated inference wait.
    env.pop('API_TIMEOUT_MS', None)
    prompt, url = fixture.prompt, fixture.url + '/v1'
    model = 'pc-fixture'
    env.update(ANTHROPIC_BASE_URL=fixture.url, TAZUNA_NO_NUDGE='1', OPENAI_API_KEY='sk-offline-footprint')
    (work / FILE).write_text(PROOF + '\n', newline='\n')
    if cli == 'tazuna':
        (work / 'task.txt').write_text(prompt)
        args = ([] if interactive else ['--run', 'task.txt']) + ['--no-escalate', '--model', OWN.get(setup, 'claude-haiku-4-5')]
        if setup in OWN:
            args += ['--provider', url, '--data', 'any', '--price', '0,0,0']
    elif cli == 'claude':
        args = ['--model', 'claude-haiku-4-5']
        if not interactive:
            args += ['-p', prompt, '--output-format', 'json', '--no-session-persistence']
    elif cli == 'freehand':
        args = [] if interactive else ['-p', prompt, '--json']
        args += ['--provider', 'openai-chat', '--api-base', url, '--api-key-env', 'OPENAI_API_KEY',
                 '--model', model, '--effort', 'high']
    elif cli in ('pi', 'omp'):
        agent = home / ('.' + cli) / 'agent'
        agent.mkdir(parents=True, exist_ok=True)
        env['PI_CODING_AGENT_DIR'] = str(agent)
        provider = dict(baseUrl=url, apiKey='unused', api='openai-completions', models=[dict(id=model, name=model)])
        (agent / ('models.json' if cli == 'pi' else 'models.yml')).write_text(json.dumps({'providers': {'fixture': provider}}))
        args = [] if interactive else ['-p', prompt]
        args += ['--no-session', '--model', 'fixture/' + model, '--thinking', 'off']
    elif cli == 'opencode' and interactive:
        provider = {'npm': '@ai-sdk/openai-compatible', 'name': 'fixture',
                    'options': {'baseURL': url, 'apiKey': 'unused'},
                    'models': {model: {'name': model, 'tool_call': True}}}
        env['OPENCODE_CONFIG_CONTENT'] = json.dumps({'provider': {'fixture': provider}, 'model': 'fixture/' + model})
        env['XDG_DATA_HOME'] = str(home / '.local/share')
        args = ['--standalone']
    elif cli == 'codex':
        env['CODEX_HOME'] = str(home / '.codex')
        provider = f'{{name="Fixture",base_url="{url}",env_key="OPENAI_API_KEY",wire_api="responses"}}'
        args = ['--no-daemon'] if interactive else ['--no-daemon', 'exec', '--ephemeral']
        args += ['-m', 'gpt-fixture', '-c', 'model_provider="fixture"', '-c', 'model_providers.fixture=' + provider]
        if not interactive:
            args.append(prompt)
    else:
        raise ValueError('unknown setup')
    port = int(fixture.url.removeprefix('http://127.0.0.1:'))
    policy = f'(version 1)(allow default)(deny network-outbound (remote ip "*:*"))(allow network-outbound (remote ip "localhost:{port}"))'
    if sys.platform in ('linux', 'win32'):
        return [*pc.idle.SANDBOX, *pc.argv(exe), *args]
    return ['sandbox-exec', '-p', policy, str(exe), *args]


def answer(setup, output):
    if setup in ('pi', 'omp', 'codex'):
        return output.strip()
    result = json.loads(output.strip().splitlines()[-1] if output.strip() else '{}')
    if not isinstance(result, dict) or result.get('is_error'):
        raise ValueError('CLI reported an error')
    return result.get('summary' if setup == 'freehand' else 'result')


def phase(samples, start, stop):
    selected = [(t, row) for t, row in samples if start <= t <= stop]
    if len(selected) < 2 or selected[-1][0] - selected[0][0] < .8 * (stop - start):
        raise ValueError('insufficient phase samples')
    elapsed = selected[-1][0] - selected[0][0]
    metrics = idle_metrics([row for _, row in selected], elapsed, 0)
    result = dict(seconds=round(elapsed, 3), cpu_pct=metrics['cpu_pct'], rss_mib=metrics['rss_mib'],
                  wakes_per_s=round(metrics['idle_interrupt_wakes'] / elapsed, 2))
    if 'energy_nj' in selected[0][1]:
        result.update(energy_metrics(selected[0][1], selected[-1][1], elapsed))
    return result


def energy_metrics(before, after, seconds):
    energy = after['energy_nj'] - before['energy_nj']
    if energy < 0 or seconds <= 0:
        raise ValueError('invalid process energy interval')
    return dict(energy_mj=round(energy / 1e6, 4), process_mw=round(energy / seconds / 1e6, 5))


def collect(cmd, work, env, timeout=30):
    samples, tree = [], Tree()
    with tempfile.TemporaryFile() as out:
        start = time.monotonic()
        io = dict(cwd=work, env=env, stdin=subprocess.DEVNULL, stdout=out, stderr=subprocess.DEVNULL)
        if sys.platform == 'win32':
            p, job = pc_windows.popen(cmd[3:], **io)
        else:
            p, job = subprocess.Popen(cmd, start_new_session=True, **io), None
        try:
            while p.poll() is None:
                now = time.monotonic()
                if now - start > timeout:
                    raise TimeoutError('workload timed out')
                try:
                    samples.append((now, tree.sample(p.pid)))
                except ProcessLookupError:
                    # libproc can lose the task before waitpid has a status. Never signal
                    # a normally exiting process or count that race as a failed workload.
                    try:
                        p.wait(timeout=.25)
                    except subprocess.TimeoutExpired:
                        raise ProcessLookupError('live root not measurable') from None
                    break
                time.sleep(.025)
        finally:
            if job:
                job.end()
                p.wait(timeout=3)
            if p.poll() is None:
                try:
                    os.killpg(p.pid, signal.SIGKILL)
                except (ProcessLookupError, PermissionError):
                    if p.poll() is None:
                        p.kill()
                p.wait(timeout=3)
        elapsed = time.monotonic() - start
        if p.returncode or not samples:
            raise ValueError(f'CLI exited {p.returncode}, {len(samples)} samples')
        out.seek(0)
        return out.read().decode(), samples, round(elapsed, 3)


def visible_answer(screen, expected):
    # The fixtures contain no borders. Freehand frames each row, Codex can wrap inside a word.
    text = re.sub(r'[\s│]', '', screen)
    if expected.replace(' ', '') not in text:
        raise ValueError('final answer mismatch')


def echo_ms(data, frames, marker, sent, stop):
    # A TUI can write a cursor movement or colour escape between two input characters.
    # Replay captured prefixes outside the timed window, not just a raw byte search.
    candidates = [(t, n) for t, n in frames if sent <= t <= stop]
    if not candidates or marker.decode() not in display(data[:candidates[-1][1]]):
        raise ValueError('input not visible before phase ended')
    lo, hi = 0, len(candidates) - 1
    while lo < hi:
        mid = (lo + hi) // 2
        if marker.decode() in display(data[:candidates[mid][1]]):
            hi = mid
        else:
            lo = mid + 1
    return round((candidates[lo][0] - sent) * 1000, 2)


def exercise(tty, tree, pid, fixture):
    fixture.start()
    # Only send the fixed prompt to a confirmed, cleared composer, never a setup dialog.
    until = time.monotonic() + .3
    while time.monotonic() < until:
        tty.read(until - time.monotonic())
    if not tty.raw() or 'zqv8' in display(bytes(tty.data)):
        raise ValueError('not an empty composer')
    tty.write(fixture.prompt.encode())
    until = time.monotonic() + .5
    while time.monotonic() < until:
        tty.read(until - time.monotonic())
    if fixture.prompt not in display(bytes(tty.data)) or not tty.raw():
        raise ValueError('prompt not displayed')
    tty.write(b'\r')
    samples, frames, probes = [], [(time.monotonic(), len(tty.data))], {}
    until = time.monotonic() + 15
    while time.monotonic() < until:
        now = time.monotonic()
        if not samples or now - samples[-1][0] >= .025:
            samples.append((now, tree.sample(pid)))
        call = fixture.calls[0] if fixture.calls else {}
        if 'end' in call and now - call['end'] >= 1:
            break
        for key, marker in [('start', b'vq7x'), ('first', b'rb3p')]:
            if key in call and key not in probes and now - call[key] >= .5:
                if not tty.raw():
                    raise ValueError('terminal echo enabled during reply')
                probes[key] = (now, marker)
                tty.write(marker)
        if tty.read(.01):
            frames.append((time.monotonic(), len(tty.data)))
    else:
        raise TimeoutError('no completed reply on screen')
    # Render and validate after sampling. The full response, not just the last word, must be present.
    data = bytes(tty.data)
    screen = display(data)
    visible_answer(screen, fixture.answer)
    fixture.check_calls()
    result = dict(api=call['api'], calls=len(fixture.calls), bytes=len(fixture.answer.encode()),
                  auxiliary=list(fixture.auxiliary))
    for label, key, stop in [('wait', 'start', 'first'), ('stream', 'first', 'end')]:
        if key not in probes or stop not in call:
            raise ValueError('missing phase ' + label)
        sent, marker = probes[key]
        start, end = call[key], call[stop]
        result[label] = phase(samples, start, end)
        result[label]['terminal_bytes'] = sum(length - prev for (_, prev), (t, length) in zip(frames, frames[1:])
                                              if start <= t <= end)
        result[label]['echo_ms'] = echo_ms(data, frames, marker, sent, end)
    mid = (call['first'] + call['end']) / 2
    partial = display(data[:max(n for t, n in frames if t <= mid)])
    result['partial_text'] = 'pc-0000' in partial and 'pc-done' not in partial
    tty.write(b'\x7f' * 8)
    return result


def trial(root, setup, read, interactive=False):
    if setup not in SETUPS or (read and setup not in READERS) or (interactive and (setup not in INTERACTIVE or read)):
        raise ValueError('unsupported workload')
    if guard.PAUSE.exists() or guard.ABORT.exists():
        raise RuntimeError('usage guard paused or aborted')
    cli = setup.split('-')[0]
    with pc.workspace(root, cli) as (exe, home, work, env), simulate(
            read=read, defer_start=interactive, interactive=interactive, **TIMING) as fixture:
        cmd = command(setup, fixture, exe, home, work, env, interactive=interactive)
        if interactive:
            row = launch(cmd[3:], work, env, False, sandbox=cmd[:3],
                         exercise=lambda tty, tree, pid: exercise(tty, tree, pid, fixture))
            if row.get('error'):
                raise ValueError(row['error'])
            if row['api'] != APIS.get(setup, 'chat') or not fixture.calls[0]['stream']:
                raise ValueError('unexpected interactive API or non-streaming client')
            return {k: row[k] for k in ('api', 'calls', 'bytes', 'auxiliary', 'wait', 'stream', 'partial_text',
                                        'host_busy_cores', 'exit_ms', 'remaining')}
        ticks = pc.host_clock()
        before = ticks()
        output, samples, elapsed = collect(cmd, work, env)
        busy = pc.busy_cores(before, ticks(), os.cpu_count())
        fixture.validate(answer(setup, output))
        if not all(c['api'] == APIS.get(setup, 'chat') for c in fixture.calls):
            raise ValueError('unexpected API')
        if not all(c['stream'] for c in fixture.calls):
            raise ValueError('client did not request streaming')
        c = fixture.calls[-1]
        if (abs(c['first'] - c['start'] - fixture.delay) > .1 or
                abs(c['end'] - c['first'] - fixture.interval * (len(fixture.parts) - 1)) > .1):
            raise ValueError('simulator missed phase duration by over 100 ms')
        return dict(api=c['api'], calls=len(fixture.calls), bytes=len(fixture.answer.encode()), host_busy_cores=busy,
                    wait=phase(samples, c['start'], c['first']), stream=phase(samples, c['first'], c['end']),
                    peak_mib=max(s['rss_mib'] for _, s in samples), cpu_ms=round(samples[-1][1]['cpu_ms'], 2),
                    elapsed_s=elapsed)


def run(root, path, setups, *, interactive=False):
    allowed = INTERACTIVE if interactive else SETUPS
    protocol = 'local-ui-v1' if interactive else PROTOCOL
    if not setups or len(set(setups)) != len(setups) or set(setups) - set(allowed):
        raise ValueError('choose distinct setups from: ' + ', '.join(allowed))
    def measure(setup, read):
        return trial(root, setup, read, interactive)

    run_matrix(root, path, setups, protocol, TIMING, (False,) if interactive else (False, True), measure)


def setup_versions(root, setups):
    versions = {}
    for setup in setups:
        cli = setup.split('-')[0]
        with pc.workspace(root, cli) as (exe, _, work, env):
            versions[setup] = pc.version(exe, work, env)
            if cli == 'tazuna' and versions[setup] != pc.TAZUNA:
                raise ValueError(f'expected {pc.TAZUNA}')
            if setup == 'tazuna-claude':
                versions[setup] += ' / ' + pc.version(pc.staged(root, 'claude'), work, env)
    return versions


def run_matrix(root, path, setups, protocol, timing, workloads, measure, *, rounds=3, max_new=None):
    """Repeat each complete workload, rotating the starting CLI, with resumable rows."""
    check_clock()
    check_staging(root)
    versions = setup_versions(root, setups)
    done = set()
    if path.exists():
        for row in map(json.loads, path.read_text().splitlines()):
            if (row['protocol'] != protocol or row['timing'] != timing or
                    row['version'] != versions.get(row['setup'])):
                raise ValueError('changed setup, protocol or timing; use a new output')
            done.add((row['setup'], row['read'], row['run']))
    with path.open('a') as out:
        for number in range(1, rounds + 1):
            shift = (number - 1) * len(setups) // 3 if rounds <= 3 else (number - 1) % len(setups)
            for read in workloads:
                for setup in setups[shift:] + setups[:shift]:
                    if (read and setup not in READERS) or (setup, read, number) in done:
                        continue
                    row = dict(setup=setup, version=versions[setup], read=read, run=number,
                               protocol=protocol, timing=timing, power=power_source(), pressure=pressure())
                    check_staging(root)
                    try:
                        row.update(measure(setup, read))
                        if row['power'] != power_source() or row['pressure'] != 1 or pressure() != 1:
                            row['error'] = 'power changed or memory pressure'
                    except (OSError, ValueError, EOFError, subprocess.SubprocessError) as e:
                        row['error'] = str(e)
                    check_staging(root)
                    print(json.dumps(pc.stamp(row)), file=out, flush=True)
                    print(setup, 'read' if read else 'text', number, row.get('error', 'ok'), flush=True)
                    if max_new is not None:
                        max_new -= 1
                        if not max_new:
                            return


def main(args):
    interactive = args[:1] == ['--ui']
    if interactive:
        args = args[1:]
    if sys.platform not in ('darwin', 'linux', 'win32') or len(args) < 2 or not (Path(args[0]) / 'bin').is_dir():
        sys.exit(__doc__)
    defaults = INTERACTIVE if interactive else SETUPS
    run(Path(args[0]).resolve(), Path(args[1]), args[2:] or list(defaults), interactive=interactive)


if __name__ == '__main__':
    main(sys.argv[1:])
