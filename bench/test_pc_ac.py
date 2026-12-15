import io
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import Mock, patch

import pc_ac as ac
import pc_sim as sim


def body(f, turn):
    return dict(model='test', stream=True, messages=[dict(role='user', content=f.prompt_at(turn))])


class ACTests(unittest.TestCase):
    def test_interrupt_allows_only_the_first_stream_to_disconnect(self):
        f = ac.Cancel()
        first, _ = f.request('chat', body(f, 1))
        first['first'] = first['start']
        with self.assertRaises(ValueError):
            f.request('chat', body(f, 2))
        f.interrupt = ac.time.monotonic()
        f.disconnected(first)
        self.assertGreaterEqual(first['disconnect'], f.interrupt)
        second, _ = f.request('chat', body(f, 2))
        with self.assertRaises(ValueError):
            f.check_calls()
        second['end'] = ac.time.monotonic()
        f.check_calls()
        f.disconnected(second)
        with self.assertRaises(ValueError):
            f.check_calls()

    def test_early_disconnect_without_interrupt_not_accepted(self):
        f = ac.Cancel()
        first, _ = f.request('chat', body(f, 1))
        f.disconnected(first)
        self.assertTrue(f.errors)
        self.assertNotIn('disconnect', first)

    def test_session_requires_matching_file_and_diff(self):
        f = ac.Session()
        f.request('chat', body(f, 1))
        second = body(f, 2)
        second['tools'] = [{'function': {'name': 'read', 'parameters': {'properties': {'path': {}}}}}]
        with self.assertRaises(ValueError):
            f.request('chat', second)
        second['messages'].insert(0, dict(role='assistant', content=''.join(f.parts_at(1))))
        call, _ = f.request('chat', second)
        self.assertEqual(call['kind'], 'read')
        with self.assertRaises(ValueError):
            f.request('chat', second)
        second['messages'].append(dict(role='tool', tool_call_id=sim.CALL, content=sim.PROOF))
        f.request('chat', second)
        final = body(f, 3)
        with self.assertRaises(ValueError):
            f.request('chat', final)
        final['messages'].insert(0, dict(role='assistant', content=''.join(f.parts_at(3))))
        f.request('chat', final)
        for call in f.calls:
            call['end'] = 1
        f.check_calls()
        with self.assertRaises(ValueError):
            f.request('chat', final)

    def test_session_counts_terminal_traffic_across_page_cycle(self):
        f, m = ac.Session(), Mock()
        sample = dict(cpu_ms=0, interrupt_wakes=0, package_wakes=0, switches=0, read=0, written=0,
                      rss_mib=12, footprint_mib=5, processes=1, threads=1, fds=12)
        m.samples = [(0, sample), (40, dict(sample, cpu_ms=800))]
        m.budget.peak = 20
        m.tty.count = 123
        m.drain.side_effect = ['', '', 'value010', 'value099', '', '', '']
        m.receive.side_effect = [''.join(f.parts_at(1)), 'value090 value099', ''.join(f.parts_at(4))]
        f.calls = [dict(end=i) for i in range(4)]
        m.send.side_effect = lambda _: setattr(m.tty, 'count', m.tty.count + 200)
        result = ac.session(m, f)
        self.assertEqual(result['terminal_bytes'], 400)
        self.assertEqual(result['cpu_ms'], 800)

    def test_unplug_prevents_launch(self):
        with patch.object(ac.screen, 'power_source', return_value='Battery Power'), patch.object(ac.screen, 'launch') as launch:
            for case in ac.TIMING:
                with self.assertRaisesRegex(RuntimeError, 'AC disconnected'):
                    ac.trial(None, 'tazuna', case)
            launch.assert_not_called()

    def test_idle_counter_interval(self):
        tty = Mock(count=0, fd=1, data=bytearray())
        sample = dict(cpu_ms=0, interrupt_wakes=0, package_wakes=0, switches=0, read=0, written=0,
                      rss_mib=12, footprint_mib=5, processes=1, threads=1, fds=12)
        tree, budget = Mock(), Mock()
        tree.sample.side_effect = [sample, dict(sample, cpu_ms=30, interrupt_wakes=1800)]
        with patch.object(ac.Monitor, 'drain', return_value=''), \
                patch.object(ac.time, 'monotonic', side_effect=[0, 0, 0, 30, 30, 30]):
            result = ac.idle(tty, tree, 1, budget)
        self.assertEqual(result['cpu_pct'], .1)
        self.assertEqual(result['idle_interrupt_wakes'], 1800)
        budget.check.assert_called_once_with(12)

    def test_arguments_and_rounds(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(sys, 'platform', 'darwin'), \
                patch.object(sys, 'stderr', io.StringIO()), patch.object(ac.work, 'run_matrix') as run:
            args = [tmp, 'results']
            with self.assertRaises(SystemExit):
                ac.main(args + ['session'])
            (Path(tmp) / 'bin').mkdir()
            for extra in (['bad'], ['cancel', 'pi', 'pi'], ['session', 'codex'], ['idle', 'unknown'],
                          ['idle', '--rounds', '0'], ['session', '--rounds', '11']):
                with self.assertRaises(SystemExit):
                    ac.main(args + extra)
            for case in ac.TIMING:
                ac.main(args + [case, 'tazuna'])
                self.assertEqual(run.call_args.kwargs['rounds'], 10 if case == 'idle' else 3)
                ac.main(['--rounds', '1', *args, case, 'pi'])
                self.assertEqual(run.call_args.kwargs['rounds'], 1)


if __name__ == '__main__':
    unittest.main()
