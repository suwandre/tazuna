from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import Mock, patch

import pc_typing as typing


class TypingTests(unittest.TestCase):
    def test_prefixes_distinguish_all_probes(self):
        draft = typing.SEED + typing.KEYS
        self.assertEqual(len(typing.KEYS), 100)
        for i in range(len(typing.SEED), len(draft)):
            self.assertNotIn(draft[i-7:i+1], draft[:i])

    def test_waits_for_the_correct_rendered_key(self):
        monitor = Mock()
        monitor.tty.fd = 5
        monitor.render.side_effect = ['old', 'key│ startw']
        with patch.object(typing.screen, 'raw', return_value=True), patch.object(typing.os, 'write') as write:
            start, end = typing.press(monitor, 'keystartw')
            self.assertGreaterEqual(end, start)
            write.assert_called_once_with(5, b'w')
            self.assertEqual(monitor.render.call_count, 2)
        with patch.object(typing.screen, 'raw', return_value=False), self.assertRaises(ValueError):
            typing.press(monitor, 'w')
        with patch.object(typing.screen, 'raw', return_value=True), patch.object(typing.os, 'write'), \
                patch.object(typing.time, 'monotonic', side_effect=[0, 2]), self.assertRaises(TimeoutError):
            typing.press(monitor, 'w')

    def test_no_results_for_overlapping_phases(self):
        monitor, fixture = Mock(), Mock()
        monitor.drain.return_value = typing.SEED
        fixture.calls = [dict(first=1, end=2)]
        with patch.object(typing, 'KEYS', 'a'), patch.object(typing, 'press', return_value=(0, .01)):
            for phase in ('wait', 'stream'):
                with self.assertRaisesRegex(ValueError, 'exceeded'):
                    typing.typing(monitor, fixture, phase)
        monitor.drain.return_value = ''
        with self.assertRaisesRegex(ValueError, 'not visible'):
            typing.typing(monitor, fixture, 'idle')

    def test_command_checks(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(sys, 'platform', 'darwin'), \
                patch.object(typing.work, 'run_matrix') as run:
            with self.assertRaises(SystemExit):
                typing.main([tmp, 'out'])
            (Path(tmp) / 'bin').mkdir()
            for names in (['unknown'], ['pi', 'pi']):
                with self.assertRaises(SystemExit):
                    typing.main([tmp, 'out', *names])
            typing.main([tmp, 'out', 'tazuna'])
            self.assertEqual(run.call_args.args[2:4], (['tazuna'], 'typing-v1'))


if __name__ == '__main__':
    unittest.main()
