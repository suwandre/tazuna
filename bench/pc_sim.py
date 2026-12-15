"""Loopback-only model fixture for PC benchmarks. One workload per server, no upstream or real keys."""
from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import math
import threading
import time


FILE = 'fixture.txt'
PROOF = 'orchard-4937-cobalt'
CALL = 'call_pc_read'
PROMPT = 'PC fixture: send the prepared response.'
READ_PROMPT = 'PC fixture: read fixture.txt once and send the prepared response.'
PATHS = {'/v1/chat/completions': 'chat', '/v1/responses': 'responses', '/v1/messages': 'messages'}


def read_call(tools, limit=None):
    # Select only an advertised file reader, never a model-supplied command.
    for entry in tools:
        tool = entry.get('function', entry)
        name = tool.get('name', '')
        if name.lower().split('__')[-1] not in ('read', 'read_file'):
            continue
        props = tool.get('parameters', tool.get('input_schema', {})).get('properties', {})
        for key in ('path', 'file_path', 'filePath'):
            if key in props:
                args = {key: FILE}
                if limit is not None:
                    if 'limit' not in props:
                        continue
                    args['limit'] = limit
                return {'name': name, 'input': args}
    raise ValueError('no supported read tool')


def text_content(content):
    if isinstance(content, str):
        return content
    if isinstance(content, list):
        return ''.join(b['text'] for b in content if isinstance(b, dict) and isinstance(b.get('text'), str))
    return ''


def file_content(messages, call_id=CALL):
    for item in messages:
        if item.get('role') == 'tool' and item.get('tool_call_id') == call_id:
            return text_content(item.get('content'))
        if item.get('type') == 'function_call_output' and item.get('call_id') == call_id:
            return text_content(item.get('output'))
        if item.get('role') == 'user' and isinstance(item.get('content'), list):
            for block in item['content']:
                if block.get('type') == 'tool_result' and block.get('tool_use_id') == call_id:
                    return '' if block.get('is_error') else text_content(block.get('content'))
    return ''


def returned_file(messages):
    return PROOF in file_content(messages)


def chat(model, parts, tool, stream):
    base = dict(id='chatcmpl-pc', model=model, created=1)
    finish = 'tool_calls' if tool else 'stop'
    usage = dict(prompt_tokens=20, completion_tokens=len(parts), total_tokens=20 + len(parts))
    msg = dict(role='assistant', content=None if tool else ''.join(parts))
    if tool:
        fn = dict(name=tool['name'], arguments=json.dumps(tool['input']))
        msg['tool_calls'] = [dict(id=tool.get('id', CALL), type='function', function=fn)]
    if not stream:
        yield dict(base, object='chat.completion', usage=usage,
                   choices=[dict(index=0, message=msg, finish_reason=finish)])
        return
    base['object'] = 'chat.completion.chunk'
    yield dict(base, choices=[dict(index=0, delta={'role': 'assistant'}, finish_reason=None)])
    deltas = [{'tool_calls': [dict(msg['tool_calls'][0], index=0)]}] if tool else [{'content': p} for p in parts]
    for delta in deltas:
        yield dict(base, choices=[dict(index=0, delta=delta, finish_reason=None)])
    yield dict(base, choices=[dict(index=0, delta={}, finish_reason=finish)], usage=usage)


def messages(model, parts, tool, stream):
    base = dict(id='msg_pc', type='message', role='assistant', model=model, stop_sequence=None)
    stop = 'tool_use' if tool else 'end_turn'
    block = dict(tool, type='tool_use', id=tool.get('id', CALL)) if tool else dict(type='text', text=''.join(parts))
    usage = dict(input_tokens=20, output_tokens=len(parts))
    if not stream:
        yield dict(base, content=[block], stop_reason=stop, usage=usage)
        return
    yield dict(type='message_start', message=dict(base, content=[], stop_reason=None, usage=dict(usage, output_tokens=0)))
    yield dict(type='content_block_start', index=0, content_block=dict(block, input={}) if tool else dict(block, text=''))
    if tool:
        yield dict(type='content_block_delta', index=0,
                   delta=dict(type='input_json_delta', partial_json=json.dumps(tool['input'])))
    else:
        for part in parts:
            yield dict(type='content_block_delta', index=0, delta=dict(type='text_delta', text=part))
    yield dict(type='content_block_stop', index=0)
    yield dict(type='message_delta', delta=dict(stop_reason=stop, stop_sequence=None), usage=usage)
    yield dict(type='message_stop')


def responses(model, parts, tool, stream):
    base = dict(id='resp_pc', object='response', model=model, created_at=1)
    if tool:
        item = dict(type='function_call', id='fc_pc', call_id=tool.get('id', CALL), name=tool['name'],
                    arguments=json.dumps(tool['input']), status='completed')
    else:
        text = dict(type='output_text', text=''.join(parts), annotations=[])
        item = dict(type='message', id='msg_pc', role='assistant', status='completed', content=[text])
    done = dict(base, status='completed', output=[item],
                usage=dict(input_tokens=20, output_tokens=len(parts), total_tokens=20 + len(parts)))
    if not stream:
        yield done
        return
    yield dict(type='response.created', response=dict(base, status='in_progress', output=[]))
    pending = dict(item, arguments='') if tool else dict(item, content=[])
    yield dict(type='response.output_item.added', output_index=0, item=dict(pending, status='in_progress'))
    at = dict(item_id=item['id'], output_index=0)
    if tool:
        yield dict(at, type='response.function_call_arguments.delta', delta=item['arguments'])
        yield dict(at, type='response.function_call_arguments.done', arguments=item['arguments'])
    else:
        at['content_index'] = 0
        yield dict(at, type='response.content_part.added', part=dict(text, text=''))
        for part in parts:
            yield dict(at, type='response.output_text.delta', delta=part)
        yield dict(at, type='response.output_text.done', text=text['text'])
        yield dict(at, type='response.content_part.done', part=text)
    yield dict(type='response.output_item.done', output_index=0, item=item)
    yield dict(type='response.completed', response=done)


class Fixture:
    def __init__(self, *, read=False, chunks=8, delay=.1, interval=.02, interactive=False, turns=1, barrier=None):
        self.barrier = barrier
        if type(turns) is not int or not 1 <= turns <= 100 or (read and turns > 1):
            raise ValueError('expected 1..100 turns; read supports one turn')
        self.turns = turns
        if not isinstance(chunks, int) or not 1 <= chunks <= 10000:
            raise ValueError('expected 1..10000 chunks')
        if not all(math.isfinite(t) and 0 <= t <= 120 for t in (delay, interval)):
            raise ValueError('invalid timing')
        self.delay, self.interval = delay, interval
        self.parts = [f'pc-{i:04d} ' for i in range(chunks - 1)] + ['pc-done']
        self.answer = ''.join(self.parts_at(turns))
        self.prompt = READ_PROMPT if read else PROMPT
        self.read = read
        self.reads = int(read)
        self.interactive = interactive
        self.auxiliary = []
        self.calls = []
        self.errors = []
        self.lock = threading.Lock()
        self.closed = threading.Event()

    def prompt_at(self, turn):
        return self.prompt if self.turns == 1 else f'PC fixture {turn:03d}: show the prepared file summary.'

    def parts_at(self, turn):
        if self.turns == 1:
            return self.parts
        return self.parts[:-1] + [f'end-{turn:03d}']

    def matches_prompt(self, turn, text):
        return self.prompt_at(turn) in text

    def read_tool(self, tools):
        return read_call(tools)

    def verify_read(self, items):
        return returned_file(items)

    def previous_reply(self, turn, items):
        previous = self.parts_at(turn - 1)[-1]
        return any(i.get('role') == 'assistant' and previous in text_content(i.get('content')) for i in items)

    def request(self, api, body):
        if not isinstance(body, dict) or not isinstance(body.get('model'), str) or not body['model']:
            raise ValueError('missing model')
        stream = body.get('stream', False)
        items = body.get('input' if api == 'responses' else 'messages')
        if not isinstance(stream, bool) or not isinstance(items, list) or not items or not all(isinstance(i, dict) for i in items):
            raise ValueError('invalid request')
        encode = {'messages': messages, 'responses': responses, 'chat': chat}[api]
        with self.lock:
            if self.interactive:
                # Title and routing calls can race the main request. Never let one start the
                # measurement clock or stand in for the agent's response.
                system = str(body.get('system', body.get('instructions', items[0].get('content', ''))))
                route = not body.get('tools') and 'CODE or GENERAL' in str(items)
                title = 'title' in system.lower() and (not body.get('tools') or len(body['tools']) == 1)
                if (route or title) and len(self.auxiliary) < 8 * self.turns:
                    call = dict(kind='auxiliary', stream=stream)
                    self.auxiliary.append('route' if route else 'title')
                    return call, encode(body['model'], ['CODE' if route else 'PC fixture'], None, stream)
            turn = len(self.calls) + 1
            tool = self.next_tool(turn, items, body.get('tools', []))
            call = dict(api=api, stream=stream, kind='read' if tool else 'answer', start=time.monotonic())
            self.calls.append(call)
        return call, encode(body['model'], self.parts_at(turn), tool, stream)

    def next_tool(self, turn, items, tools):
        if turn <= self.turns:
            users = [i for i in items if i.get('role') == 'user']
            if self.turns > 1:
                users = users[-1:]
            if not any(self.matches_prompt(turn, text_content(i.get('content'))) for i in users):
                raise ValueError('unexpected workload')
            if turn > 1 and not self.previous_reply(turn, items):
                raise ValueError('missing previous reply')
            return self.read_tool(tools) if self.read else None
        if len(self.calls) <= self.reads and self.verify_read(items):
            return self.read_tool(tools) if len(self.calls) < self.reads else None
        raise ValueError('unexpected call or incorrect file result')

    def disconnected(self, call):
        self.errors.append('client disconnected')

    def check_calls(self):
        if self.errors or len(self.calls) != self.turns + self.reads or any('end' not in c for c in self.calls):
            raise ValueError('incomplete workload: ' + ', '.join(self.errors))

    def validate(self, answer):
        self.check_calls()
        if answer != self.answer:
            raise ValueError('final answer mismatch')


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass  # no request bodies, keys or client logs

    def do_GET(self):
        # Catalog and discovery probes are not model calls. In a staggered launch a
        # client may have closed the probe before all PTYs are ready to serve it.
        try:
            self.send_error(501, 'no discovery API')
        except ConnectionError:
            pass

    def do_POST(self):
        fixture = self.server.fixture
        path = self.path.split('?', 1)[0]
        api = PATHS.get(path)
        if not api and path != '/v1/messages/count_tokens':
            fixture.errors.append('unknown endpoint')
            self.send_error(404)
            return
        try:
            length = int(self.headers.get('Content-Length', '0'))
            if not 0 < length <= 4 * 1024 * 1024:
                raise ValueError('invalid body length')
            body = json.loads(self.rfile.read(length))
            if path == '/v1/messages/count_tokens':
                # Approximate for the CLI's local sizing preflight, never for billing.
                if not isinstance(body, dict) or not isinstance(body.get('messages'), list):
                    raise ValueError('invalid token count input')
                fixture.auxiliary.append('count_tokens')
                self.send_response(200)
                self.send_header('Content-Type', 'application/json')
                self.end_headers()
                self.wfile.write(json.dumps({'input_tokens': (length + 3) // 4}).encode())
                return
            call, events = fixture.request(api, body)
        except (AttributeError, TypeError, ValueError, RecursionError):
            fixture.errors.append('rejected request')
            self.send_error(400, 'invalid fixture request')
            return
        if call['kind'] != 'auxiliary':
            if fixture.barrier is not None:
                try:
                    fixture.barrier.wait(timeout=10)
                except threading.BrokenBarrierError:
                    fixture.errors.append('concurrent request missing')
                    self.send_error(503)
                    return
            if fixture.closed.wait(fixture.delay):
                return
        try:
            self.send_response(200)
            self.send_header('Content-Type', 'text/event-stream' if call['stream'] else 'application/json')
            self.end_headers()
            chunk = 0
            for i, event in enumerate(events):
                kind = event.get('type')
                text = (kind == 'response.output_text.delta' or
                        (kind == 'content_block_delta' and event['delta']['type'] == 'text_delta') or
                        (api == 'chat' and 'content' in event['choices'][0].get('delta', {})))
                if text:
                    # Schedule against one clock. Sleep rounding on macOS otherwise
                    # adds hundreds of milliseconds over a 100-interval stream.
                    start = call.setdefault('first', time.monotonic())
                    if fixture.closed.wait(max(0, start + chunk * fixture.interval - time.monotonic())):
                        return
                    chunk += 1
                if call['stream'] and api == 'responses':
                    event['sequence_number'] = i
                payload = json.dumps(event)
                if call['stream']:
                    payload = (f'event: {kind}\n' if kind else '') + f'data: {payload}\n\n'
                self.wfile.write(payload.encode())
            if call['stream'] and api == 'chat':
                self.wfile.write(b'data: [DONE]\n\n')
            call['end'] = time.monotonic()
        except ConnectionError:
            fixture.disconnected(call)


@contextmanager
def simulate(*, defer_start=False, factory=Fixture, port=0, **options):
    fixture = factory(**options)
    with ThreadingHTTPServer(('127.0.0.1', port), Handler) as server:
        server.fixture = fixture
        fixture.url = f'http://127.0.0.1:{server.server_port}'
        thread = threading.Thread(target=server.serve_forever, args=(.025,))
        # Interactive callers fork a PTY first, before starting any threads.
        fixture.start = thread.start
        if not defer_start:
            fixture.start()
        try:
            yield fixture
        finally:
            fixture.closed.set()
            if thread.is_alive():
                server.shutdown()
                thread.join()
