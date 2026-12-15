import io
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

import pc_work as work
from pc_sim import Fixture


class WorkTests(unittest.TestCase):
    def test_complete_output_not_trace(self):
        for cli in ('pi', 'omp', 'codex'):
            self.assertEqual(work.answer(cli, 'ok\n'), 'ok')
        self.assertEqual(work.answer('claude', '{"result":"ok"}'), 'ok')
        self.assertEqual(work.answer('freehand', '{"summary":"earlier"}\n{"summary":"ok"}'), 'ok')
        with self.assertRaises(ValueError):
            work.answer('tazuna', '{"is_error":true,"result":"ok"}')
        self.assertIsNone(work.answer('tazuna', '{"prompt":"ok"}'))

    def test_ui_counts_only_the_visible_marker_during_the_phase(self):
        data = b'answer\n> ab\x1b[31mcd'
        frames = [(1, 7), (1.1, 11), (1.2, len(data))]
        self.assertEqual(work.echo_ms(data, frames, b'abcd', 1.05, 2), 150)
        with self.assertRaises(ValueError):
            work.echo_ms(data, frames, b'abcd', 1.05, 1.11)
        work.visible_answer('> pc-0000 │ pc- done', 'pc-0000 pc-done')
        with self.assertRaises(ValueError):
            work.visible_answer('> pc-done', 'pc-0000 pc-done')

    def test_ui_cli_and_bad_arguments(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(sys, 'platform', 'darwin'):
            root = Path(tmp)
            for args in ([], ['--ui'], ['--ui', tmp, 'results']):
                with self.assertRaises(SystemExit):
                    work.main(args)
            (root / 'bin').mkdir()
            with patch.object(work, 'run') as run:
                work.main(['--ui', tmp, 'output', 'pi'])
                run.assert_called_once_with(root.resolve(), Path('output'), ['pi'], interactive=True)
            with self.assertRaises(ValueError):
                work.main(['--ui', tmp, 'output', 'tazuna-messages'])
            with self.assertRaises(ValueError):
                work.trial(root, 'pi', True, True)

    def test_invalid_setups_and_pause(self):
        for setups in ([], ['pi', 'pi'], ['not-an-agent']):
            with self.assertRaises(ValueError):
                work.run(None, None, setups)
        for setup in ('freehand', 'codex', 'unknown'):
            with self.assertRaises(ValueError):
                work.trial(None, setup, True)
        with patch.object(work.guard, 'PAUSE') as pause:
            pause.exists.return_value = True
            with self.assertRaises(RuntimeError):
                work.trial(None, 'claude', False)

    def test_loopback_only_command_and_disposable_input(self):
        for setup in work.SETUPS:
            with self.subTest(setup=setup), tempfile.TemporaryDirectory() as tmp:
                root = Path(tmp)
                home = root / 'home'
                home.mkdir()
                fixture = Fixture()
                fixture.url = 'http://127.0.0.1:38912'
                env = {}
                cmd = work.command(setup, fixture, Path('/bin/cli'), home, root, env)
                self.assertEqual(cmd[:2], ['sandbox-exec', '-p'])
                self.assertIn('(deny network-outbound', cmd[2])
                self.assertIn('localhost:38912', cmd[2])
                self.assertTrue(env['ANTHROPIC_BASE_URL'].startswith('http://127.0.0.1:'))
                self.assertNotIn('API_TIMEOUT_MS', env)
                self.assertNotIn('CLAUDE_CODE_OAUTH_TOKEN', env)
                self.assertEqual((root / work.FILE).read_text().strip(), work.PROOF)

    def test_interactive_prompt_not_submitted_as_a_flag(self):
        for setup in work.INTERACTIVE:
            with self.subTest(setup=setup), tempfile.TemporaryDirectory() as tmp:
                root = Path(tmp)
                fixture = Fixture()
                fixture.url = 'http://127.0.0.1:49332'
                cmd = work.command(setup, fixture, Path('/bin/cli'), root, root, {}, interactive=True)
                self.assertFalse(set(cmd[4:]) & {'--run', '-p', 'exec', fixture.prompt})
                self.assertIn('localhost:49332', cmd[2])

    def test_aggregate_only_inside_window(self):
        sample = dict(rss_mib=5, footprint_mib=2, processes=1, threads=3, fds=8,
                      interrupt_wakes=0, package_wakes=0, switches=0, read=0, written=0)
        samples = [(0, dict(sample, cpu_ms=0, rss_mib=99)), (1, dict(sample, cpu_ms=100)),
                   (2, dict(sample, cpu_ms=105, interrupt_wakes=4))]
        row = work.phase(samples, 1, 2)
        self.assertEqual(row['cpu_pct'], .5)
        self.assertEqual(row['wakes_per_s'], 4)
        self.assertEqual(row['rss_mib'], 5)
        for start, stop in ((1.5, 2), (1, 3)):
            with self.assertRaises(ValueError):
                work.phase(samples, start, stop)

    def test_resume_only_same_scenario(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(work, 'check_staging'), \
                patch.object(work, 'check_clock'), patch.object(work, 'power_source', return_value='AC Power'), \
                patch.object(work, 'pressure', return_value=1), patch.object(work.pc, 'workspace') as ws, \
                patch.object(work.pc, 'version', return_value='1'), patch.object(work, 'trial', return_value={}) as trial, \
                patch.object(sys, 'stdout', io.StringIO()):
            root = Path(tmp)
            ws.return_value.__enter__.return_value = (None,) * 4
            output = root / 'test.jsonl'
            work.run(root, output, ['freehand'])
            work.run(root, output, ['freehand'])
            self.assertEqual(trial.call_count, 3)
            self.assertEqual(len(output.read_text().splitlines()), 3)
            with patch.dict(work.TIMING, chunks=1), self.assertRaises(ValueError):
                work.run(root, output, ['freehand'])

    def test_normal_exit_during_sampling_does_not_kill(self):
        with patch.object(work, 'Tree') as tree, patch.object(work.subprocess, 'Popen') as start, \
                patch.object(work.os, 'killpg') as kill:
            tree.return_value.sample.side_effect = [{'rss_mib': 12}, ProcessLookupError()]
            proc = start.return_value
            proc.poll.side_effect = [None, None, 0]
            proc.returncode = 0
            _, samples, _ = work.collect(['cli'], '.', {})
            self.assertEqual(len(samples), 1)
            kill.assert_not_called()
            proc.wait.assert_called_once_with(timeout=.25)

    @unittest.skipUnless(sys.platform == 'darwin', 'Mac process counters')
    def test_timeout_and_failed_exit(self):
        with tempfile.TemporaryDirectory() as tmp:
            with self.assertRaises(TimeoutError):
                work.collect(['/bin/sleep', '10'], tmp, {'PATH': os.defpath}, timeout=.05)
            with self.assertRaises(ValueError):
                work.collect(['/usr/bin/false'], tmp, {'PATH': os.defpath})


if __name__ == '__main__':
    unittest.main()
