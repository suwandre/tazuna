import contextlib
import io
import json
from pathlib import Path
import re
import tempfile
import unittest
from unittest.mock import patch
import xml.etree.ElementTree as ET

if __package__:
    from . import pc_report as report
else:
    import pc_report as report


class AggregationTests(unittest.TestCase):
    def setUp(self):
        self.rows = [dict(setup='pi', version='1', run=i, protocol='test', power='AC Power', value=i)
                     for i in range(1, 4)]

    def test_medians_percentiles_and_rounding(self):
        self.assertEqual(report.med(self.rows, 'value'), 2)
        self.assertEqual(report.med(self.rows[:2], lambda r: r['value'] * 10), 15)
        self.assertEqual(report.p95(reversed(range(1, 301))), 285)
        self.assertEqual(report.fmt(1.355, 2), '1.36')
        self.assertEqual(report.fmt(None, 2), '—')
        self.assertEqual(report.fmt(0, 2), '0.00')
        for bad in ([], [None], [-1], [True], [float('inf')], [float('nan')]):
            with self.assertRaises(ValueError):
                report.p95(bad)

    def test_failures_and_noisy_rechecks(self):
        rows = self.rows + [dict(self.rows[0], setup='omp', error='invalid', value=999)]
        rows[0]['quiet_exclusion'] = 'background load'
        rows.append(dict(self.rows[0], batch='recheck', quiet_exclusion=None, value=100))
        valid = report.groups(rows, protocol='test')
        self.assertEqual(set(valid), {'pi'})
        self.assertEqual(report.med(valid['pi'], 'value'), 3)
        clipped = [dict(r, error='incomplete or reordered tool output', complete=False) for r in self.rows]
        for row in clipped:
            row.pop('quiet_exclusion', None)
        self.assertEqual(report.groups(clipped, protocol='test'), {})
        self.assertEqual(len(report.groups(clipped, protocol='test', coverage=True)['pi']), 3)

    def test_battery_comparison_matches_pairs_by_run(self):
        rows = [dict(protocol='idle-energy-v1', mode='battery', setup=setup, run=run, system_w=watts + run)
                for setup, watts in [('control', 5), ('tazuna', 5.125)] for run in range(1, 4)]
        self.assertEqual(report.paired_deltas(rows[::-1]), '+125.0, +125.0, +125.0')
        rows[-1]['run'] = 4
        with self.assertRaisesRegex(ValueError, 'unmatched'):
            report.paired_deltas(rows)

    def test_invalid_or_mixed_trial_sets_fail(self):
        for change in (dict(protocol='old'), dict(version='different'), dict(run=1), dict(power='Battery Power'),
                       dict(remaining=1), dict(pressure=2), dict(complete=False), dict(timing={'delay': 4}),
                       dict(error='partial series')):
            with self.subTest(change=change), self.assertRaises(ValueError):
                report.groups(self.rows[:2] + [dict(self.rows[2], **change)], protocol='test', power='AC Power')

    def test_command_survivors_are_results_only_if_cleanup_confirmed(self):
        protocol = 'edge-external-smoke-v1'
        rows = [dict(r, protocol=protocol, remaining=2, calls=2, cleanup_verified=True) for r in self.rows]
        self.assertEqual(len(report.groups(rows, protocol=protocol)['pi']), 3)
        rows[0]['cleanup_verified'] = False
        with self.assertRaisesRegex(ValueError, 'unverified command'):
            report.groups(rows, protocol=protocol)
        # The AC runner writes a row only after cleanup, so its rows carry no flag.
        protocol = 'edge-external-ac-v1'
        rows = [dict(r, protocol=protocol, remaining=2, calls=2) for r in self.rows]
        self.assertEqual(len(report.groups(rows, protocol=protocol)['pi']), 3)
        rows[0]['calls'] = 3
        with self.assertRaisesRegex(ValueError, 'unverified command'):
            report.groups(rows, protocol=protocol)
        with self.assertRaisesRegex(ValueError, 'surviving process'):
            report.groups([dict(r, protocol='edge-sustained-ac-v1', remaining=1) for r in self.rows],
                          protocol='edge-sustained-ac-v1')

    def test_bad_source(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            path = root / report.filename('storage')
            with self.assertRaises(FileNotFoundError):
                report.load(root, 'storage')
            for body in ('', '{', '[]', '{"setup":"unknown"}'):
                path.write_text(body)
                with self.assertRaisesRegex(ValueError, path.name):
                    report.load(root, 'storage')
            path.write_text(json.dumps(dict(setup='tazuna', version='tazuna 0.4.8')))
            with self.assertRaisesRegex(ValueError, 'release'):
                report.Report(root)


class OutputTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.files = report.Report(report.DATA).build()
        cls.markdown = cls.files['PC-BENCHMARKS.md']

    def test_baseline_and_exclusions(self):
        for expected in ('| tazuna own loop | 33.08 | 1.130 |', '| tazuna via Claude CLI | 200.14 | 1.509 |',
                         '| tazuna | 14.43 | 0.171 |', '| tazuna own loop | 0.93 | 1.18 |',
                         '| OpenCode | 639.0 | 1,893.2 | — | — |', '| OpenCode | 0/3 | 0/3 | — |',
                         '| Claude Code | 200.6 | 10,000 | 0 |', '| tazuna via Claude CLI | 200.97 |',
                         '| Codex | 12.747 |', '**312.22 MiB**',
                         '| Claude Code | 3/3 | 3/3 | 0/3 | 105 |', '| tazuna own loop | 0/3 | 3/3 | 3/3 | — |',
                         '| tazuna own loop | 28.7 | 33.10 | 25.4 | 21.3 | 56.9 | 1.05 |', '**2.9×** its CPU time'):
            self.assertIn(expected, self.markdown)
        self.assertNotIn('0.4.8', self.markdown)
        self.assertNotIn('preview', self.markdown)

    def test_like_metrics_share_a_zero_baseline_and_missing_is_not_zero(self):
        rows = [('left', (4, 2)), ('right', (0, None))]
        svg = report.svg('Test', 'Range', [('x', 0), ('y', 0)], rows, 'dark', same_scale=True)
        root = ET.fromstring(svg)
        bars = [float(node.attrib['width']) for node in root.findall('{*}rect')
                if node.attrib['fill'] == report.THEMES['dark']['lo']]
        self.assertEqual(bars, [185, 92.5, 0])
        self.assertIn('y: —', root.find('{*}desc').text)

    def test_svg_pairs_and_source_links(self):
        pictures = re.findall(r'(?:src|srcset)="([^"]+\.svg)"', self.markdown)
        self.assertEqual(set(pictures), set(self.files) - {'PC-BENCHMARKS.md'})
        for path in pictures:
            root = ET.fromstring(self.files[path])
            self.assertTrue(root.find('{*}title').text)
            self.assertIn('tazuna', root.find('{*}desc').text)
            self.assertNotIn('{hi}', self.files[path])
            if path.endswith('-dark.svg'):
                light = self.files[path.replace('-dark.svg', '-light.svg')]
                self.assertNotEqual(self.files[path], light)
                self.assertEqual(list(root.itertext()), list(ET.fromstring(light).itertext()))
        for path in re.findall(r'\]\((\.\./[^)#]+)', self.markdown):
            self.assertTrue((report.DOCS / path).is_file(), path)

    def test_regeneration_reflects_data_and_not_manual_tables(self):
        original = report.load
        def changed(data, case):
            rows = original(data, case)
            if case == 'ac-session':
                for row in rows:
                    if row['setup'] == 'tazuna':
                        row['peak_mib'] = 42.75
            return rows
        with patch.object(report, 'load', changed):
            files = report.Report(report.DATA).build()
        for path in ('PC-BENCHMARKS.md', 'img/pc-session-light.svg', 'img/pc-session-dark.svg'):
            self.assertIn('42.75', files[path])
        self.assertEqual(self.files['img/pc-idle-light.svg'], files['img/pc-idle-light.svg'])

    def test_check_is_read_only_and_generation_is_repeatable(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(report, 'DOCS', Path(tmp)), \
                contextlib.redirect_stderr(io.StringIO()), contextlib.redirect_stdout(io.StringIO()):
            with self.assertRaises(SystemExit) as err:
                report.main(['--check'])
            self.assertEqual(err.exception.code, 1)
            self.assertFalse(list(Path(tmp).iterdir()))
            report.main([])
            report.main(['--check'])
            path = Path(tmp) / 'img/pc-session-dark.svg'
            path.write_bytes(b'old')
            with self.assertRaises(SystemExit):
                report.main(['--check'])
            self.assertEqual(path.read_bytes(), b'old')
            report.main([])
            self.assertEqual(path.read_text(encoding='utf-8'), self.files['img/pc-session-dark.svg'])
            with self.assertRaises(SystemExit):
                report.main(['--invalid'])


if __name__ == '__main__':
    unittest.main()
