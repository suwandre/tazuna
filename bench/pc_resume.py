"""Fresh CLI after a 100-turn session. python3 bench/pc_resume.py STAGE OUTPUT.jsonl [SETUP ...]"""
from pathlib import Path
import sys

import pc_concurrent as concurrent
from pc_large import Monitor
import pc_preflight as pc
import pc_screen as screen
import pc_session as session
import pc_sim as sim
import pc_work as work


class Resume(sim.Fixture):
    def __init__(self, previous):
        super().__init__(interactive=True, chunks=1, delay=.05, interval=0)
        self.prompt = 'PC fixture: confirm the previous file summary.'
        self.previous = previous

    def request(self, api, body):
        call, events = super().request(api, body)
        items = body.get('input' if api == 'responses' else 'messages', [])
        if call['kind'] != 'auxiliary' and not any(i.get('role') == 'assistant' and
                                                  self.previous in sim.text_content(i.get('content')) for i in items):
            raise ValueError('missing history')
        return call, events


def resume_command(cmd, cli):
    if cli == 'codex':
        return [*cmd, 'resume', '--last']
    return [*cmd, '--continue']


def checked_launch(cmd, repo, env, callback):
    result = screen.launch(cmd[3:], repo, env, False, sandbox=cmd[:3], exercise=callback)
    if result.get('error'):
        raise ValueError(result['error'])
    if (result['remaining'] and not screen.WINDOWS) or result['exit_ms'] is None:
        raise ValueError('unclean session shutdown')
    return result


def trial(root, setup, turns=100):
    if setup not in session.SETUPS or not 2 <= turns <= 100:
        raise ValueError('unsupported restore scenario')
    cli = setup.split('-')[0]
    api = work.APIS.get(setup, 'chat')
    budget = concurrent.Headroom()
    with pc.workspace(root, cli) as (exe, home, repo, env):
        with sim.simulate(interactive=True, defer_start=True, turns=turns, **session.TIMING) as fixture:
            cmd = work.command(setup, fixture, exe, home, repo, env, interactive=True)
            if setup == 'pi':
                cmd.remove('--no-session')
            def populate(tty, tree, pid):
                return session.conversation(tty, tree, pid, fixture, home, Path(env['TMPDIR']), api, budget=budget)
            baseline = checked_launch(cmd, repo, env, populate)
            fixture.check_calls()
        # Stop all simulator threads before forking again. Keep the endpoint and
        # the isolated repo/home identical so saved provider configurations work.
        screen.check_staging(root)
        port = int(fixture.url.rsplit(':', 1)[1])
        with sim.simulate(defer_start=True, factory=Resume, port=port, previous=fixture.answer) as follow:
            def verify(tty, tree, pid):
                follow.start()
                m = Monitor(tty, tree, pid, budget)
                text = m.drain(.75)
                if screen.MARK.decode() in text:
                    raise ValueError('restore marker not cleared')
                m.submit(follow.prompt)
                work.visible_answer(m.receive(follow, 1), follow.answer)
                follow.check_calls()
                if follow.calls[0]['api'] != api or not follow.calls[0]['stream']:
                    raise ValueError('unexpected transport after restore')
                return dict(tail_visible=fixture.parts_at(turns)[-1] in text)
            restored = checked_launch(resume_command(cmd, cli), repo, env, verify)
            follow.check_calls()
        return dict(turns=turns, initial_input_ms=baseline['ready_ms'], resume_input_ms=restored['ready_ms'],
                    tail_visible=restored['tail_visible'], resume_peak_mib=restored['peak_mib'])


def main(args):
    if sys.platform not in ('darwin', 'linux', 'win32') or len(args) < 2 or not (Path(args[0]) / 'bin').is_dir():
        sys.exit(__doc__)
    setups = args[2:] or list(session.SETUPS)
    if len(setups) != len(set(setups)) or set(setups) - set(session.SETUPS):
        sys.exit('expected distinct supported setups')
    work.run_matrix(Path(args[0]).resolve(), Path(args[1]), setups, 'resume-100-v1', session.TIMING,
                    (False,), lambda setup, _: trial(Path(args[0]).resolve(), setup))


if __name__ == '__main__':
    main(sys.argv[1:])
