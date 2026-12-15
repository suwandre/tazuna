import http.client
import json
import threading
import unittest

import pc_sim as sim


def post(fixture, path, body):
    client = http.client.HTTPConnection(fixture.url.removeprefix('http://'), timeout=3)
    try:
        client.request('POST', path, body if isinstance(body, bytes) else json.dumps(body))
        response = client.getresponse()
        return response.status, response.read().decode()
    finally:
        client.close()


def request(fixture, api, stream):
    key = 'input' if api == 'responses' else 'messages'
    return {key: [{'role': 'user', 'content': fixture.prompt}], 'model': 'test', 'stream': stream}


def events(raw):
    return [json.loads(line[6:]) for line in raw.splitlines() if line.startswith('data: ') and line != 'data: [DONE]']


class SimulatorTests(unittest.TestCase):
    def test_text_streams_and_json(self):
        for path, api in sim.PATHS.items():
            for stream in (True, False):
                with self.subTest(api=api, stream=stream), sim.simulate(chunks=3, delay=0, interval=.005) as f:
                    status, data = post(f, path + '?beta=true', request(f, api, stream))
                    self.assertEqual(status, 200)
                    if stream:
                        rows = events(data)
                        if api == 'chat':
                            text = ''.join(e['choices'][0]['delta'].get('content', '') for e in rows)
                            self.assertTrue(data.endswith('data: [DONE]\n\n'))
                        elif api == 'messages':
                            text = ''.join(e['delta']['text'] for e in rows if e['type'] == 'content_block_delta')
                            self.assertEqual(rows[-1]['type'], 'message_stop')
                        else:
                            text = ''.join(e['delta'] for e in rows if e['type'] == 'response.output_text.delta')
                            self.assertEqual(rows[-1]['type'], 'response.completed')
                            self.assertEqual([e['sequence_number'] for e in rows], list(range(len(rows))))
                        self.assertGreaterEqual(f.calls[0]['end'] - f.calls[0]['first'], .009)
                    else:
                        row = json.loads(data)
                        if api == 'chat':
                            text = row['choices'][0]['message']['content']
                        elif api == 'messages':
                            text = row['content'][0]['text']
                        else:
                            text = row['output'][0]['content'][0]['text']
                    self.assertEqual(text, 'pc-0000 pc-0001 pc-done')
                    f.validate(text)
                    with self.assertRaisesRegex(ValueError, 'mismatch'):
                        f.validate(text[:-1])

    def test_fixture_read_requires_matching_output(self):
        for path, api in sim.PATHS.items():
            for stream in (True, False):
                with self.subTest(api=api, stream=stream), sim.simulate(read=True, chunks=1, delay=0) as f:
                    body = request(f, api, stream)
                    schema = {'type': 'object', 'properties': {'path': {'type': 'string'}}}
                    tool = dict(name='read', parameters=schema)
                    if api == 'messages':
                        tool = dict(name='Read', input_schema={'properties': {'file_path': {}}})
                    body['tools'] = [{'type': 'function', 'function': tool} if api == 'chat' else tool]
                    status, data = post(f, path, body)
                    self.assertEqual(status, 200)
                    self.assertIn(sim.FILE, data)
                    self.assertIn(sim.CALL, data)
                    self.assertNotIn(sim.PROOF, data)
                    with self.assertRaisesRegex(ValueError, 'incomplete'):
                        f.validate(f.answer)
                    if api == 'chat':
                        body['messages'].append(dict(role='tool', tool_call_id=sim.CALL, content=sim.PROOF))
                    elif api == 'messages':
                        result = dict(type='tool_result', tool_use_id=sim.CALL, content=sim.PROOF)
                        body['messages'].append(dict(role='user', content=[result]))
                    else:
                        body['input'].append(dict(type='function_call_output', call_id=sim.CALL, output=sim.PROOF))
                    status, data = post(f, path, body)
                    self.assertEqual(status, 200)
                    self.assertIn(f.answer, data)
                    f.validate(f.answer)
                    self.assertEqual(post(f, path, body)[0], 400)
                    with self.assertRaisesRegex(ValueError, 'incomplete'):
                        f.validate(f.answer)

    def test_no_shell_calls_or_false_proofs(self):
        with self.assertRaises(ValueError):
            sim.read_call([{'name': 'bash', 'parameters': {'properties': {'command': {}}}}])
        for item in ({'role': 'user', 'content': sim.PROOF},
                     {'role': 'tool', 'tool_call_id': sim.CALL, 'content': 'not the file'},
                     {'type': 'function_call_output', 'call_id': 'wrong', 'output': sim.PROOF},
                     {'role': 'user', 'content': [dict(type='tool_result', tool_use_id=sim.CALL,
                                                      content=sim.PROOF, is_error=True)]}):
            self.assertFalse(sim.returned_file([item]))

    def test_ui_side_calls_are_not_a_workload(self):
        with sim.simulate(interactive=True, defer_start=True, chunks=1, delay=0) as f:
            f.start()
            body = request(f, 'messages', True)
            route = dict(body, messages=[dict(role='user', content='CODE or GENERAL: ' + f.prompt)])
            self.assertIn('CODE', post(f, '/v1/messages', route)[1])
            self.assertIn('PC fixture', post(f, '/v1/messages', dict(body, system='Generate a title'))[1])
            self.assertEqual(f.auxiliary, ['route', 'title'])
            self.assertFalse(f.calls)
            with self.assertRaises(ValueError):
                f.validate(f.answer)
            self.assertIn(f.answer, post(f, '/v1/messages', body)[1])
            f.validate(f.answer)
        with sim.simulate(defer_start=True) as unused:
            self.assertFalse(unused.calls)
        self.assertTrue(unused.closed.is_set())

    def test_session_replies_require_the_previous_assistant_turn(self):
        for path, api in sim.PATHS.items():
            with self.subTest(api=api), sim.simulate(turns=3, delay=0, interval=0) as f:
                body = request(f, api, True)
                items = body.get('messages', body.get('input'))
                items.clear()
                for n in range(1, 4):
                    items.append(dict(role='user', content=f.prompt_at(n)))
                    status, data = post(f, path, body)
                    self.assertEqual(status, 200)
                    self.assertIn(f'end-{n:03d}', data)
                    items.append(dict(role='assistant', content=''.join(f.parts_at(n))))
                f.validate(items[-1]['content'])

    def test_session_rejects_reset_replay_and_missing_history(self):
        f = sim.Fixture(turns=2)
        first = dict(role='user', content=f.prompt_at(1))
        second = dict(role='user', content=f.prompt_at(2))
        f.request('chat', dict(model='x', messages=[first]))
        for items in ([first], [second], [dict(role='user', content='end-001'), second],
                      [dict(role='assistant', content='end-002'), second]):
            with self.assertRaises(ValueError):
                f.request('chat', dict(model='x', messages=items))
        self.assertEqual(len(f.calls), 1)
        for options in ({'turns': 0}, {'turns': 101}, {'turns': 2, 'read': True}):
            with self.assertRaises(ValueError):
                sim.Fixture(**options)

    def test_invalid_workloads(self):
        for options in ({'chunks': 0}, {'chunks': 10001}, {'delay': -1}, {'interval': float('nan')}):
            with self.assertRaises(ValueError):
                sim.Fixture(**options)
        with sim.simulate(delay=0) as f:
            self.assertTrue(f.url.startswith('http://127.0.0.1:'))
            self.assertEqual(post(f, '/other', {})[0], 404)
            for path, api in sim.PATHS.items():
                for body in (b'bad json', {}, {'model': 'x'}, dict(request(f, api, True), stream=123),
                             dict(request(f, api, True), model=None)):
                    self.assertEqual(post(f, path, body)[0], 400)
            self.assertFalse(f.calls)
        self.assertTrue(f.closed.is_set())

    def test_discovery_is_not_a_model_call(self):
        with sim.simulate() as f:
            client = http.client.HTTPConnection(f.url.removeprefix('http://'), timeout=3)
            try:
                client.request('GET', '/v1/models')
                self.assertEqual(client.getresponse().status, 501)
            finally:
                client.close()
            self.assertEqual(f.calls, [])
            self.assertEqual(f.errors, [])

    def test_concurrent_clients_wait_for_peers_or_abort(self):
        barrier = threading.Barrier(2)
        with sim.simulate(barrier=barrier, delay=0, interval=0) as f:
            result = []
            thread = threading.Thread(target=lambda: result.append(post(f, '/v1/messages', request(f, 'messages', True))))
            thread.start()
            barrier.wait(timeout=2)
            thread.join(timeout=3)
            self.assertEqual(result[0][0], 200)
            f.validate(f.answer)
        barrier.abort()
        with sim.simulate(barrier=barrier) as f:
            self.assertEqual(post(f, '/v1/messages', request(f, 'messages', True))[0], 503)
            self.assertIn('concurrent request missing', f.errors)

    def test_delay_is_before_first_content(self):
        with sim.simulate(delay=.03, interval=0) as f:
            post(f, '/v1/messages', request(f, 'messages', True))
            self.assertGreaterEqual(f.calls[0]['first'] - f.calls[0]['start'], .029)


if __name__ == '__main__':
    unittest.main()
