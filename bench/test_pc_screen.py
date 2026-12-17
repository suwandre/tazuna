import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

import pc_mac
import pc_screen as screen
import pc_storage


class StorageTests(unittest.TestCase):
    def test_logical_files_once_per_install(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp) / 'bin'
            folder.mkdir()
            exe = folder / 'tazuna'
            exe.write_bytes(b'abc')
            os.link(exe, folder / 'hardlink')
            (folder / 'loop').symlink_to(folder)
            self.assertEqual(pc_storage.size(folder), 3)
            row = pc_storage.inventory(Path(tmp), 'tazuna')
            self.assertEqual(row['installed_bytes'], 3)
            self.assertEqual(row['external_runtime_bytes'], 0)
            self.assertIsNone(row['archive_bytes'])
            with self.assertRaises(FileNotFoundError):
                pc_storage.inventory(Path(tmp), 'pi')

    def test_node_launcher_is_not_the_package(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            exe = root / 'tools/kimi/node_modules/kimi.js'
            exe.parent.mkdir(parents=True)
            exe.write_bytes(b'ab')
            (exe.parent / 'dependency').write_bytes(b'c')
            (root / 'bin').mkdir()
            (root / 'bin/kimi').symlink_to(exe)
            with patch.object(pc_storage.shutil, 'which', return_value=None):
                with self.assertRaises(FileNotFoundError):
                    pc_storage.inventory(root, 'kimi')
            with patch.object(pc_storage.shutil, 'which', return_value=sys.executable):
                result = pc_storage.inventory(root, 'kimi')
            self.assertEqual(result['entry_bytes'], 2)
            self.assertEqual(result['installed_bytes'], 3)
            self.assertGreater(result['external_runtime_bytes'], 0)


class ScreenTests(unittest.TestCase):
    def test_rendering_removes_overwritten_marker_and_ignores_terminal_queries(self):
        self.assertEqual(screen.display(b'zqv8\r\x1b[2K\x1b[?6n\x1b[>4;?mLogin'), 'Login')
        self.assertEqual(screen.display(b'\x1b[2J> zq\x1b[31mv8'), '> zqv8')

    def test_idle_deltas_and_percent_of_one_core(self):
        sample = dict(cpu_ms=250, rss_mib=8, footprint_mib=4, processes=1, threads=3, fds=5,
                      interrupt_wakes=3, package_wakes=2, switches=1, read=12, written=0)
        samples = [sample, dict(sample, rss_mib=20), dict(sample, cpu_ms=325, written=512)]
        row = screen.idle_metrics(samples, 15, 30)
        self.assertEqual(row['rss_mib'], 8)
        self.assertEqual(row['cpu_pct'], .5)
        self.assertEqual(row['idle_written'], 512)
        self.assertEqual(row['idle_read'], 0)
        with self.assertRaises(ValueError):
            screen.idle_metrics(samples[::-1], 15, 30)

    def test_power_source(self):
        for label in ('AC Power', 'Battery Power', 'UPS Power', 'unknown'):
            with patch.object(subprocess, 'check_output', return_value=f"Now drawing from '{label}'\n"):
                self.assertEqual(screen.power_source(), label)

    def test_reparented_child_is_counted_once_but_recycled_pid_is_not(self):
        tree = pc_mac.Tree.__new__(pc_mac.Tree)
        tree.ms, tree.seen = 1, {}
        children = [2]
        starts = {1: 100, 2: 101}

        class Counters:
            def proc_listchildpids(self, pid, kids, size):
                if pid == 1 and children:
                    kids[0] = children[0]
                    return 1
                return 0

            def proc_pidinfo(self, pid, flavor, arg, data, size):
                return size if flavor == 4 else 8

        tree.lib = Counters()
        tree.usage = lambda pid: pc_mac.Usage(start=starts[pid], rss=2**20, user=10)
        self.assertEqual(tree.sample(1)['processes'], 2)
        self.assertEqual(tree.sample(1)['processes'], 2)
        children.clear()
        self.assertEqual(tree.sample(1)['rss_mib'], 2)
        starts[2] += 1
        self.assertEqual(tree.sample(1)['processes'], 1)
        self.assertEqual(tree.remaining(), 1)

    def test_staged_daemon_blocks_run_but_neighbours_do_not(self):
        with patch.object(subprocess, 'check_output', return_value='/stage-other/bin/node\n/usr/bin/python3\n') as ps:
            screen.check_staging(Path('/stage'))
            ps.return_value += ' /stage/tools/hermes/python3\n'
            with self.assertRaisesRegex(RuntimeError, 'staged process'):
                screen.check_staging(Path('/stage'))

    def test_run_resume_and_wrong_version(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(screen, 'check_clock'), \
                patch.object(screen, 'power_source', return_value='AC Power'), \
                patch.object(screen, 'pressure', return_value=1), patch.object(screen.pc, 'workspace') as workspace, \
                patch.object(screen.pc, 'version', return_value='tazuna 0.4.9') as version, \
                patch.object(screen, 'trial', return_value={'ready_ms': 1}) as trial:
            root = Path(tmp)
            workspace.return_value.__enter__.return_value = (None,) * 4
            output = root / 'results'
            for names in ([], ['dsh'], ['missing'], ['pi', 'pi']):
                with self.assertRaises(ValueError):
                    screen.run(root, output, names)
            screen.run(root, output, ['tazuna'])
            screen.run(root, output, ['tazuna'])
            self.assertEqual(trial.call_count, 5)
            self.assertEqual([json.loads(line)['run'] for line in output.read_text().splitlines()], list(range(1, 6)))
            with patch.object(screen, 'PROTOCOL', 'other-protocol'), self.assertRaisesRegex(ValueError, 'protocol'):
                screen.run(root, output, ['tazuna'])
            with self.assertRaisesRegex(ValueError, 'protocol'):
                screen.run(root, output, ['tazuna'], startup_only=True)
            with patch.object(sys, 'platform', 'darwin'):
                with self.assertRaises(SystemExit):
                    screen.main(['--startup', tmp])
                (root / 'bin').mkdir()
                screen.main(['--startup', tmp, str(root / 'launches'), 'tazuna'])
                self.assertEqual(trial.call_count, 26, 'one unrecorded warm-up launch, then twenty')
                self.assertEqual(trial.call_args_list[5].args[2], 0)
                self.assertEqual(json.loads((root / 'launches').read_text().splitlines()[0])['protocol'], 'single-marker-v2-startup')
                screen.main(['--startup', tmp, str(root / 'launches'), 'tazuna'])
                self.assertEqual(trial.call_count, 26, 'a resumed round does not warm up again')
                self.assertTrue(trial.call_args.kwargs['startup_only'])
            version.return_value = 'tazuna 0.5.0'
            with self.assertRaises(ValueError):
                screen.run(root, output, ['tazuna'])


@unittest.skipUnless(sys.platform == 'darwin', 'Mac libproc and PTY')
class MacTests(unittest.TestCase):
    def test_counts_only_descendants_and_detects_exit(self):
        pc_mac.check_clock()
        with subprocess.Popen(['sleep', '5']) as a, subprocess.Popen(['sleep', '5']) as b:
            try:
                tree = pc_mac.Tree()
                self.assertEqual(tree.sample(a.pid)['processes'], 1)
                self.assertEqual(tree.remaining(), 1)
                a.terminate()
                a.wait()
                self.assertEqual(tree.remaining(), 0)
            finally:
                a.terminate()
                b.terminate()

    def test_dropped_marker_is_not_retried(self):
        with tempfile.TemporaryDirectory() as tmp:
            script = "import os,tty; tty.setraw(0); print('Ready'); os.read(0,4); os.write(1,os.read(0,4)); os.read(0,4)"
            row = screen.launch([sys.executable, '-u', '-c', script], Path(tmp),
                                {'HOME': tmp, 'PATH': os.defpath}, False, 1)
            self.assertIsNotNone(row['sent_ms'])
            self.assertIn('error', row)
            self.assertNotIn('ready_ms', row)

    def test_tty_echo_and_onboarding_are_not_composers(self):
        for script in ("print('Sign in'); time.sleep(2)",
                       "tty.setraw(0); print('choose a provider and model'); os.write(1, os.read(0,4)); time.sleep(2)",
                       "tty.setraw(0); print('Ready'); os.write(1,os.read(0,4)); os.read(0,4); os.read(0,1)"):
            with tempfile.TemporaryDirectory() as tmp:
                cmd = [sys.executable, '-u', '-c', 'import os,tty,time;' + script]
                result = screen.launch(cmd, Path(tmp), {'HOME': tmp, 'PATH': os.defpath}, False, 1)
                if 'Ready' in script:
                    self.assertGreater(result['ready_ms'], 0)
                    self.assertIsNotNone(result['exit_ms'])
                else:
                    self.assertIn('error', result)


if __name__ == '__main__':
    unittest.main()
