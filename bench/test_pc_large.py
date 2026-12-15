import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import Mock, patch

import pc_large as large
from test_pc_sim import post


TOOLS = [dict(function=dict(name='read', parameters={'properties': {'path': {}, 'offset': {}, 'limit': {}}}))]


class LargeTests(unittest.TestCase):
    def test_entire_long_reply_required_in_assistant_history(self):
        for case in ('lines', 'diff'):
            f = large.Large(case)
            text = ''.join(f.parts_at(1))
            self.assertEqual(text.count('row'), 1000)
            self.assertEqual(text, large.reply(case))
            self.assertEqual(f.parts_at(2), ['pc-done'])
            self.assertFalse(f.previous_reply(2, [dict(role='user', content=text)]))
            self.assertFalse(f.previous_reply(2, [dict(role='assistant', content=text.replace('row0512', ''))]))
            self.assertTrue(f.previous_reply(2, [dict(role='assistant', content=[{'text': text}])]))
        self.assertEqual(text.count('\n-const'), 500)
        self.assertEqual(text.count('\n+const'), 500)
        with self.assertRaises(ValueError):
            large.reply('other')

    def test_paste_payload_cannot_be_replaced_by_placeholder(self):
        for case, size in large.PASTE.items():
            f = large.Large(case)
            payload = f.prompt.removesuffix(large.TAIL)
            self.assertEqual(len(payload.encode()), size)
            self.assertTrue(payload.isprintable())
            self.assertTrue(f.matches_prompt(1, payload + ' ' + large.TAIL))
            self.assertFalse(f.matches_prompt(1, payload[1:] + large.TAIL))
            self.assertFalse(f.matches_prompt(1, large.TAIL + payload))
            self.assertFalse(f.matches_prompt(1, '[pasted text]' + large.TAIL))

    def test_paging_uses_correct_calls_and_checks_every_id(self):
        with large.sim.simulate(factory=large.Large, case='pages') as f:
            body = dict(model='test', messages=[dict(role='user', content=f.prompt)], tools=TOOLS)
            for i in range(10):
                status, data = post(f, '/v1/chat/completions', body)
                self.assertEqual(status, 200)
                call = json.loads(data)['choices'][0]['message']['tool_calls'][0]
                args = json.loads(call['function']['arguments'])
                self.assertEqual(args, dict(path='fixture.txt', offset=1000*i + 1, limit=1000))
                self.assertEqual(call['id'], f'page_{i}')
                page = ''.join(f'check{n:05d}!\n' for n in range(1000*i, 1000*(i+1)))
                body['messages'].append(dict(role='tool', tool_call_id=call['id'], content=page))
            self.assertEqual(post(f, '/v1/chat/completions', body)[0], 200)
            f.check_calls()
            self.assertTrue(f.complete)
            self.assertEqual(f.returned, 10000)

    def test_clipped_reordered_or_wrong_call_not_credited(self):
        for content, cid, expected in [('check00000! check00000!', large.sim.CALL, 1),
                                       ('check00001! check00000!', large.sim.CALL, 2),
                                       ('check00000!', 'wrong', 0)]:
            f = large.Large('read')
            f.calls.append({})
            f.verify_read([dict(role='tool', tool_call_id=cid, content=content)])
            self.assertFalse(f.complete)
            self.assertEqual(f.returned, expected)
        with self.assertRaises(ValueError):
            f.read_tool([dict(name='read', input_schema={'properties': {'path': {}}})])

    def test_count_tokens_is_not_a_model_answer(self):
        with large.sim.simulate() as f:
            path = '/v1/messages/count_tokens?beta=true'
            self.assertEqual(post(f, path, {})[0], 400)
            status, data = post(f, path, dict(messages=[dict(role='user', content='test')]))
            self.assertEqual(status, 200)
            self.assertGreater(json.loads(data)['input_tokens'], 0)
            self.assertEqual(f.calls, [])

    def test_partial_pty_writes_and_backpressure(self):
        monitor = large.Monitor(Mock(fd=7), Mock(), 1, Mock())
        monitor.sample = Mock()
        with patch.object(large.screen, 'raw', return_value=True), \
                patch.object(large.select, 'select', return_value=([], [7], [])), \
                patch.object(large.os, 'set_blocking') as blocking, \
                patch.object(large.os, 'write', side_effect=[2, BlockingIOError(), 3]) as send:
            monitor.send(b'hello')
            self.assertEqual([bytes(c.args[1]) for c in send.call_args_list], [b'hello', b'llo', b'llo'])
            blocking.assert_called_with(7, True)
            with patch.object(large, 'CLOCK', side_effect=[0, 11]), self.assertRaises(TimeoutError):
                monitor.send(b'blocked')
        with patch.object(large.screen, 'raw', return_value=False), self.assertRaises(ValueError):
            monitor.send(b'no')

    def test_cli_and_scenario_selection(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(sys, 'platform', 'darwin'), \
                patch.object(large.work, 'run_matrix') as run:
            (Path(tmp) / 'bin').mkdir()
            for args in ([], [tmp, 'out', 'bad'], [tmp, 'out', 'pages', 'codex'], [tmp, 'out', 'lines', 'pi', 'pi']):
                with self.assertRaises(SystemExit):
                    large.main(args)
            for case in large.CASES:
                large.main([tmp, 'out', case, 'tazuna'])
                self.assertEqual(run.call_args.args[3], 'large-' + case + '-v1')
                self.assertEqual(run.call_args.args[5], (case in large.READS,))
            with self.assertRaises(ValueError):
                large.trial(Path(tmp), 'pi', 'invalid')


if __name__ == '__main__':
    unittest.main()
