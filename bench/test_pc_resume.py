from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

import pc_resume as resume


class ResumeTests(unittest.TestCase):
    def test_history_must_come_from_assistant(self):
        for api in ('chat', 'responses', 'messages'):
            key = 'input' if api == 'responses' else 'messages'
            for role, text, valid in [('user', 'old reply', False), ('assistant', 'reply', False),
                                      ('assistant', 'old reply', True)]:
                f = resume.Resume('old reply')
                body = {key: [dict(role=role, content=[dict(text=text)]), dict(role='user', content=f.prompt)],
                        'model': 'fixture', 'stream': True}
                if valid:
                    call, _ = f.request(api, body)
                    self.assertEqual(call['kind'], 'answer')
                else:
                    with self.assertRaisesRegex(ValueError, 'missing history'):
                        f.request(api, body)

    def test_reuse_isolated_endpoint(self):
        with resume.sim.simulate(defer_start=True) as first:
            port = int(first.url.rsplit(':', 1)[1])
        with resume.sim.simulate(port=port, factory=resume.Resume, previous=first.answer) as second:
            self.assertEqual(first.url, second.url)
            self.assertFalse(second.calls)

    def test_no_success_on_setup_screen_or_incomplete_shutdown(self):
        with patch.object(resume.screen, 'launch') as launch:
            for result in ({'error': 'missing marker'}, {'remaining': 1, 'exit_ms': 12},
                           {'remaining': 0, 'exit_ms': None}):
                launch.return_value = result
                with self.assertRaises(ValueError):
                    resume.checked_launch([], None, None, None)

    def test_cli(self):
        for cli in ('tazuna', 'pi', 'freehand', 'claude'):
            self.assertEqual(resume.resume_command([cli], cli), [cli, '--continue'])
        self.assertEqual(resume.resume_command(['codex'], 'codex'), ['codex', 'resume', '--last'])
        with tempfile.TemporaryDirectory() as tmp, patch.object(sys, 'platform', 'darwin'), \
                patch.object(resume.work, 'run_matrix') as run:
            with self.assertRaises(SystemExit):
                resume.main([tmp, 'results'])
            (Path(tmp) / 'bin').mkdir()
            for args in (['pi', 'pi'], ['bad']):
                with self.assertRaises(SystemExit):
                    resume.main([tmp, 'results', *args])
            resume.main([tmp, 'results', 'tazuna'])
            self.assertEqual(run.call_args.args[2:4], (['tazuna'], 'resume-100-v1'))
        for setup, n in (('unknown', 10), ('pi', 101), ('pi', 1)):
            with self.assertRaises(ValueError):
                resume.trial(None, setup, n)


if __name__ == '__main__':
    unittest.main()
