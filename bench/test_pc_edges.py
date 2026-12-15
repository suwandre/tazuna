import io
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import Mock, patch

import pc_edges as edges


class EdgeTests(unittest.TestCase):
    def test_only_the_fixed_command_can_be_requested(self):
        f = edges.External()
        user = [dict(role='user', content=f.prompt_at(1))]
        for name in ('bash', 'mcp__lean__bash', 'Bash'):
            tool = dict(name=name, input_schema={'properties': {'command': {}}})
            self.assertEqual(f.next_tool(1, user, [tool])['input'], {'command': 'sh pc_wait.sh'})
        with self.assertRaises(ValueError):
            f.next_tool(1, user, [dict(name='read')])
        with self.assertRaises(ValueError):
            f.next_tool(1, [dict(role='user', content='other')], [])
        follow = [dict(role='user', content=f.prompt_at(2))]
        with self.assertRaises(ValueError):
            f.next_tool(2, follow, [])
        f.stopped = True
        self.assertIsNone(f.next_tool(2, follow, []))

    def test_requires_distinct_live_processes_in_our_tree(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'started'
            m = Mock(pid=1)
            m.tree.seen = {(1, 10): {}, (2, 20): {}, (3, 30): {}}
            m.tree.usage.side_effect = lambda pid: Mock(start=10*pid)
            self.assertIsNone(edges.command_pair(m, path))
            for text in ('1 2', '2 2', '2 9', '2', 'bad ids'):
                path.write_text(text)
                self.assertIsNone(edges.command_pair(m, path))
            path.write_text('2 3')
            self.assertEqual(edges.command_pair(m, path), [(2, 20), (3, 30)])
            m.tree.usage.side_effect = lambda pid: Mock(start=21)
            self.assertIsNone(edges.command_pair(m, path))

    def test_60_turn_schedule_and_reset(self):
        f = edges.Sustained()
        tools = [dict(name='read', parameters={'properties': {'path': {}}})]
        calls = 0
        for turn in range(1, 61):
            items = [dict(role='user', content=f.prompt_at(turn))]
            if turn > 1:
                with self.assertRaisesRegex(ValueError, 'lost previous'):
                    f.next_tool(calls + 1, items, tools)
                items.insert(0, dict(role='assistant', content=''.join(f.parts_at(calls))))
            calls += 1
            tool = f.next_tool(calls, items, tools)
            if turn % 5 == 0:
                self.assertEqual(tool['input'], {'path': f'pc-{turn:03d}.txt'})
                calls += 1
                result = dict(role='tool', tool_call_id=tool['id'], content=f'PC-file-{turn:03d}')
                for bad in (dict(result, content='wrong'), dict(result, tool_call_id='old')):
                    with self.assertRaisesRegex(ValueError, 'wrong file result'):
                        f.next_tool(calls, [bad], tools)
                self.assertIsNone(f.next_tool(calls, [result], tools))
            else:
                self.assertIsNone(tool)
            self.assertEqual(f.parts_at(calls)[-1], f'end-{turn:03d}')
        self.assertEqual(calls, 72)
        final = dict(role='user', content=f.prompt_at(61))
        with self.assertRaisesRegex(ValueError, 'after clear'):
            f.next_tool(73, [dict(role='assistant', content='end-001'), final], tools)
        self.assertIsNone(f.next_tool(73, [final], tools))
        with self.assertRaises(ValueError):
            f.next_tool(74, [final], tools)
        for n in (0, 4, 12, 100):
            with self.assertRaises(ValueError):
                edges.Sustained(n)

    def test_ac_guard_at_start_and_mid_session(self):
        with patch.object(edges.screen, 'power_source', return_value='Battery Power'), \
                patch.object(edges, 'checkpoint', return_value={}), patch.object(edges.screen, 'launch') as launch:
            for case in edges.CASES:
                with self.assertRaisesRegex(RuntimeError, 'AC required'):
                    edges.trial(None, 'tazuna', case)
            m = Mock(samples=[(0, {})])
            with self.assertRaisesRegex(RuntimeError, 'AC disconnected'):
                edges.sustained(m, edges.Sustained(), None, 'tazuna')
            launch.assert_not_called()
            m.submit.assert_not_called()

    def test_driver_keeps_short_trials_separate(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(sys, 'platform', 'darwin'), \
                patch.object(sys, 'stderr', io.StringIO()), patch.object(edges.work, 'run_matrix') as run, \
                patch.object(edges.screen, 'power_source', return_value='Battery Power') as power:
            args = [tmp, 'out', 'external']
            with self.assertRaises(SystemExit):
                edges.main(args)
            (Path(tmp) / 'bin').mkdir()
            with self.assertRaises(SystemExit):
                edges.main(args)
            edges.main(['--smoke', '--rounds', '1', *args])
            self.assertEqual(run.call_args.args[3], 'edge-external-smoke-v1')
            self.assertEqual(run.call_args.kwargs['rounds'], 1)
            power.return_value = 'AC Power'
            for case in edges.CASES:
                edges.main([tmp, 'out', case])
                self.assertEqual(run.call_args.args[3], f'edge-{case}-ac-v1')
                self.assertEqual(run.call_args.kwargs['rounds'], 3)
            for extra in (['--rounds', '4'], ['--rounds', '0']):
                with self.assertRaises(SystemExit):
                    edges.main(args + extra)


if __name__ == '__main__':
    unittest.main()
