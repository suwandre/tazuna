import io
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import Mock, patch

import pc_concurrent as bench


class ConcurrentTests(unittest.TestCase):
    def test_common_window_excludes_nonoverlap(self):
        calls = [dict(first=.01, end=2.01), dict(first=.04, end=2.04)]
        self.assertEqual(bench.shared_window(calls), (.04, 2.01))
        calls[1]['first'] = .3
        with self.assertRaisesRegex(ValueError, 'overlap'):
            bench.shared_window(calls)

    def test_phase_sums_trees_at_each_instant_before_taking_median(self):
        a, b = Mock(), Mock()
        a.sample.return_value = {'rss_mib': 12, 'footprint_mib': 5, 'cpu_ms': 40}
        b.sample.return_value = {'rss_mib': 20, 'footprint_mib': 8, 'cpu_ms': 12}
        sample = bench.aggregate([(None, a, 101, None), (None, b, 102, None)])
        self.assertEqual(sample['rss_mib'], 32)
        self.assertEqual(sample['footprint_mib'], 13)
        self.assertEqual(sample['cpu_ms'], 52)
        a.sample.assert_called_once_with(101)
        b.sample.assert_called_once_with(102)

    def test_no_scaling_after_failed_or_expensive_smaller_trial(self):
        rows = {}
        self.assertTrue(bench.eligible(rows, 'pi', 1, 1))
        self.assertFalse(bench.eligible(rows, 'pi', 3, 1))
        prev = rows['pi', 3, 1] = dict(count=3, sampled_peak_mib=480)
        self.assertTrue(bench.eligible(rows, 'pi', 5, 1))
        self.assertFalse(bench.eligible(rows, 'pi', 5, 2))
        self.assertFalse(bench.eligible(rows, 'pi', 10, 1))
        for key in ('error', 'stream_error'):
            prev[key] = 'failed'
            self.assertFalse(bench.eligible(rows, 'pi', 5, 1))
            del prev[key]
        prev['sampled_peak_mib'] = 2100
        self.assertFalse(bench.eligible(rows, 'pi', 5, 1))

    def test_resource_guards(self):
        with patch.object(bench.pc, 'host_clock') as clock, patch.object(bench.screen, 'pressure', return_value=1) as pressure, \
                patch.object(bench.guard, 'PAUSE') as pause, patch.object(bench.guard, 'ABORT') as abort:
            pause.exists.return_value = abort.exists.return_value = False
            clock.return_value.side_effect = [[0]*4, [90, 0, 10, 0]]
            guard = bench.Headroom()
            with self.assertRaisesRegex(RuntimeError, 'RSS cap'):
                guard.check(bench.LIMIT_MIB)
            guard.last -= 2
            with self.assertRaisesRegex(RuntimeError, 'host CPU'):
                guard.check(1)
            pressure.return_value = 2
            with self.assertRaisesRegex(RuntimeError, 'pressure'):
                guard.check(1, force=True)
            pressure.return_value = 1
            pause.exists.return_value = True
            with self.assertRaisesRegex(RuntimeError, 'paused'):
                guard.check(1, force=True)

    def test_opencode_uses_the_isolated_provider_and_private_server(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            env = {}
            fixture = Mock(url='http://127.0.0.1:39000')
            cmd = bench.work.command('opencode', fixture, root / 'opencode', root, root, env, interactive=True)
            self.assertEqual(cmd[4:], ['--standalone'])
            cfg = json.loads(env['OPENCODE_CONFIG_CONTENT'])
            self.assertEqual(cfg['model'], 'fixture/pc-fixture')
            self.assertEqual(cfg['provider']['fixture']['options']['baseURL'], fixture.url + '/v1')
            self.assertEqual(env['XDG_DATA_HOME'], str(root / '.local/share'))

    def test_invalid_groups_are_not_launched(self):
        for name, count in [('unknown', 3), ('pi', 0), ('pi', 11)]:
            with self.assertRaises(ValueError):
                bench.trial(None, name, count)

    def test_abort_barrier_on_failed_start(self):
        with patch.object(bench.work, 'command', return_value=['sandbox-exec', '-p', 'rule', 'cli']), \
                patch.object(bench.pc, 'workspace') as workspace, patch.object(bench.screen, 'terminal') as term, \
                patch.object(bench.screen, 'Tree'), patch.object(bench.screen, 'startup', return_value={}), \
                patch.object(bench, 'Headroom'), patch.object(bench, 'simulate') as sim, \
                patch.object(bench, 'pump', side_effect=RuntimeError('busy')):
            term.return_value.__enter__.return_value = (None, 1)
            workspace.return_value.__enter__.return_value = (None, None, None, {})
            with self.assertRaisesRegex(RuntimeError, 'busy'):
                bench.trial(Path('/stage'), 'tazuna', 1)
            self.assertTrue(sim.call_args.kwargs['barrier'].broken)
            term.return_value.__exit__.assert_called_once()

    def test_resume_and_cli(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(sys, 'platform', 'darwin'), \
                patch.object(bench.screen, 'check_clock'), patch.object(bench.screen, 'check_staging'), \
                patch.object(bench.screen, 'power_source', return_value='AC Power'), \
                patch.object(bench.work, 'setup_versions', return_value={'pi': '1.10.0'}) as versions, \
                patch.object(bench, 'trial', return_value={'sampled_peak_mib': 120}) as trial, \
                patch.object(sys, 'stdout', io.StringIO()), patch.object(sys, 'stderr', io.StringIO()):
            out = Path(tmp) / 'rows'
            args = [tmp, str(out), 'pi']
            with self.assertRaises(SystemExit):
                bench.main(args)
            (Path(tmp) / 'bin').mkdir()
            with self.assertRaises(SystemExit):
                bench.main(['--rounds', '0', *args])
            for extra in (['pi'], ['unknown']):
                with self.assertRaises(ValueError):
                    bench.main(args + extra)
            bench.main(['--rounds', '1', *args])
            self.assertEqual(trial.call_count, 4)
            bench.main(args)
            self.assertEqual(trial.call_count, 12)
            self.assertEqual([json.loads(line)['count'] for line in out.read_text().splitlines()], [1, 3, 5, 10]*3)
            versions.return_value = {'pi': '2'}
            with self.assertRaisesRegex(ValueError, 'protocol'):
                bench.main(args)


if __name__ == '__main__':
    unittest.main()
