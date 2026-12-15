import os, sys, tempfile, unittest
from pathlib import Path
from unittest.mock import patch

import idle_footprint as bench


class FootprintTests(unittest.TestCase):
    def test_control_sequences_are_not_frames(self):
        for data in [b'\x1b[6n', b'\x1b[?1049', b'\x1b]0;title\x07', b'\x1b_hello\x1b\\']:
            self.assertEqual(bench.visible(data), '')
            self.assertEqual(bench.visible(b'\x1b[2Jready' + data), 'ready')

    def test_sample_counts_descendants_not_neighbours(self):
        rows = '10 1 1024 0:00.1\n11 10 4096 1:02.5\n12 11 1024 00:01.00\n13 1 2048 0:02.0\n'
        with patch.object(bench.subprocess, 'check_output', return_value=rows):
            self.assertEqual(bench.sample(10), (6, {10: .1, 11: 62.5, 12: 1}))
            self.assertEqual(bench.sample(20), (0, {}))

    def test_invalid_arguments(self):
        for args, error in [([], 'Offline interactive'), (['/nonexistent'], 'not an executable'),
                            ([sys.executable, '0'], 'positive'), ([sys.executable, 'x'], 'integer')]:
            with patch.object(sys, 'argv', ['idle_footprint.py', *args]), patch.object(sys, 'platform', 'darwin'):
                with self.assertRaisesRegex(SystemExit, error):
                    bench.main()

    @unittest.skipUnless(sys.platform == 'darwin', 'macOS PTY and sandbox')
    def test_early_exit_has_no_idle_result(self):
        with tempfile.TemporaryDirectory() as tmp:
            result = bench.launch(['/bin/echo', 'setup failed'], Path(tmp), {'PATH': os.defpath, 'HOME': tmp})
        self.assertFalse(result['complete'])
        self.assertEqual(result['screen_hint'], 'setup failed')
        self.assertIsNone(result['idle_rss_mib'])
        self.assertIsNone(result['idle_cpu_pct'])


if __name__ == '__main__':
    unittest.main()
