import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

import pc_preflight as pc


class PreflightTests(unittest.TestCase):
    def test_host_cpu_counts_busy_cores_and_wraparound(self):
        self.assertEqual(pc.busy_cores([0] * 4, [3, 4, 90, 3], 10), 1)
        self.assertEqual(pc.busy_cores([2**32 - 1, 0, 0, 0], [1, 0, 6, 0], 4), 1)
        with self.assertRaises(ValueError):
            pc.busy_cores([1] * 4, [1] * 4, 4)

    def test_host_load_is_metadata_only(self):
        loads = [0, 0, 2.5, 0, 0]
        with patch.object(pc, 'host_clock'), patch.object(pc.time, 'sleep'), \
                patch.object(pc, 'busy_cores', side_effect=loads):
            self.assertEqual(pc.ambient(), {'logical_cpus': os.cpu_count(), 'busy_cores': loads})

    def test_missing_or_wrong_binary_never_launches(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(pc.idle, 'launch') as launch:
            root = Path(tmp)
            self.assertIn('error', pc.probe(root, 'tazuna'))
            (root / 'bin').mkdir()
            (root / 'bin/tazuna').symlink_to(sys.executable)
            with patch.object(pc, 'version', return_value='tazuna 0.4.8'):
                self.assertIn('error', pc.probe(root, 'tazuna'))
            launch.assert_not_called()

    def test_isolated_smoke_does_not_publish_timing(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / 'bin').mkdir()
            (root / 'bin/hermes').symlink_to(sys.executable)
            self.assertIn('error', pc.probe(root, 'hermes'))
            for part in ('installs', 'tools'):
                (root / 'tools/hermes/.hermes' / part).mkdir(parents=True)

            def launch(cmd, work, env, **kwargs):
                self.assertNotIn('PRIVATE_TEST_KEY', env)
                home = Path(env['HOME'])
                self.assertTrue((home / '.hermes/installs').is_dir())
                self.assertNotEqual(home, Path.home())
                return {'complete': True, 'screen_hint': 'Sign in', 'idle_cpu_pct': 42}

            with patch.dict(os.environ, PRIVATE_TEST_KEY='not-for-probes'), \
                    patch.object(pc, 'version', return_value='v1'), patch.object(pc.idle, 'launch', launch):
                self.assertEqual(pc.probe(root, 'hermes'),
                                 {'version': 'v1', 'complete': True, 'screen_hint': 'Sign in'})

    def test_headless_only_needs_working_help(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(pc, 'version', return_value='0.3.0-rc.2'), \
                patch.object(pc.subprocess, 'run') as run, patch.object(pc.idle, 'launch') as launch:
            root = Path(tmp)
            (root / 'bin').mkdir()
            (root / 'bin/dsh').symlink_to(sys.executable)
            self.assertTrue(pc.probe(root, 'dsh')['headless_only'])
            self.assertEqual(run.call_args.args[0][-2:], ['headless', '--help'])
            run.side_effect = [None, subprocess.CalledProcessError(1, 'dsh')]
            with self.assertRaises(subprocess.CalledProcessError):
                pc.probe(root, 'dsh')
            launch.assert_not_called()

    def test_version_failure_and_timeout(self):
        with patch.object(pc.subprocess, 'Popen') as start, patch.object(pc.os, 'killpg') as kill:
            proc = start.return_value
            proc.communicate.return_value = (b'not available', None)
            proc.returncode = 1
            with self.assertRaises(ValueError):
                pc.version(Path('cli'), '.', {})
            proc.communicate.side_effect = subprocess.TimeoutExpired('cli', 20)
            with self.assertRaises(TimeoutError):
                pc.version(Path('cli'), '.', {})
            kill.assert_called_once_with(proc.pid, pc.signal.SIGKILL)
            proc.wait.assert_called_once()

    def test_command_and_partial_failure(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(sys, 'platform', 'darwin'), \
                patch.object(sys, 'argv', ['pc_preflight.py', tmp]):
            with self.assertRaisesRegex(SystemExit, 'staging directory'):
                pc.main()
            (Path(tmp) / 'bin').mkdir()
            output = io.StringIO()
            with patch.object(pc, 'CLIS', ('one', 'two')), patch.object(pc, 'ambient', return_value={}), \
                    patch.object(pc, 'probe', side_effect=[TimeoutError('timeout'), {'complete': True}]), \
                    patch.object(sys, 'stdout', output), self.assertRaises(SystemExit) as failure:
                pc.main()
            self.assertEqual(failure.exception.code, 1)
            rows = [json.loads(row) for row in output.getvalue().splitlines()]
            self.assertTrue(rows[0]['preflight_only'])
            self.assertEqual(rows[1]['error'], 'timeout')
            self.assertTrue(rows[2]['complete'])


if __name__ == '__main__':
    unittest.main()
