import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

import pc_repo as repo


class RepoTests(unittest.TestCase):
    def test_isolated_fixtures_have_real_files_and_history(self):
        for files, count in [(1, 1), (501, 1), (1, 10)]:
            with tempfile.TemporaryDirectory() as tmp:
                root = Path(tmp) / 'repo'
                root.mkdir()
                env = dict(HOME=tmp, PATH=os.environ['PATH'], GIT_CONFIG_NOSYSTEM='1')
                repo.prepare(root, files, count, env)
                self.assertEqual(len(list(root.rglob('file*.txt'))), files)
                self.assertEqual((root / 'src/d000/file000000.txt').read_text(), str(count-1) if count > 1 else '')
                self.assertEqual(subprocess.check_output(['git', 'rev-list', '--count', 'HEAD'], cwd=root,
                                                        env=env, text=True).strip(), str(count))
                self.assertFalse((Path(tmp) / '.git').exists())

    def test_per_launch_cache_isolation_and_other_changes_stop_batch(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(repo, 'trial') as trial:
            root = Path(tmp) / 'repo'
            root.mkdir()
            env = dict(HOME=tmp, PATH=os.environ['PATH'], GIT_CONFIG_NOSYSTEM='1')
            repo.prepare(root, 1, 1, env)
            cache = root / '.dirge'
            def create_cache(*_):
                cache.mkdir()
                (cache / 'index').touch()
            trial.side_effect = create_cache
            repo.isolated_trial(None, 'dirge', root, env)
            self.assertFalse(cache.exists())
            with self.assertRaisesRegex(RuntimeError, 'fixture changed'):
                repo.isolated_trial(None, 'pi', root, env)
            with self.assertRaisesRegex(RuntimeError, 'pre-existing'):
                repo.isolated_trial(None, 'dirge', root, env)
            self.assertTrue(cache.exists())

    def test_cli_limits(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(sys, 'platform', 'darwin'), \
                patch.object(repo, 'Headroom'), patch.object(repo.shutil, 'disk_usage') as disk, \
                patch.object(repo, 'prepare') as prepare:
            (Path(tmp) / 'bin').mkdir()
            for args in ([], ['wrong'], ['small', 'bad'], ['files', 'pi', 'pi']):
                with self.assertRaises(SystemExit):
                    repo.main([tmp, 'output', *args])
            disk.return_value.free = 128
            for case in repo.CASES:
                with self.assertRaisesRegex(SystemExit, 'GiB'):
                    repo.main([tmp, 'output', case])
            prepare.assert_not_called()


if __name__ == '__main__':
    unittest.main()
