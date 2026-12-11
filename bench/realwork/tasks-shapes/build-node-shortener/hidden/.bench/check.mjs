// Hidden acceptance checks for SPEC.md. Run from the repo root: node .bench/check.mjs
// Each check runs in its own process (node .bench/check.mjs --case NAME DIR OUT) with a timeout and prints exactly one
// {"Test", "Action"} line here, so a missing server.mjs, a crash or a hang fails that check only. Time is fixed through
// createServer's `now` option; a restart is a fresh process on the same data folder.
import { spawn, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import http from 'node:http';
import net from 'node:net';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const SELF = fileURLToPath(import.meta.url);
const ROOT = process.cwd();
const T0 = Date.parse('2026-03-01T12:00:00.000Z');
const DAY = 86400000;
const BASE = 'https://short.example';
const CASE_TIMEOUT = 20000; // worst case, every check hanging: 24 x 20 s, inside run.py's 900 s
const children = new Set();
let clock = T0;

const iso = (ms) => new Date(ms).toISOString();
const isoS = (ms) => iso(ms).replace('.000Z', 'Z');
const show = (v) => { const s = JSON.stringify(v); return s === undefined ? String(v) : s.length > 120 ? s.slice(0, 120) + '...' : s; };
function ok(cond, msg) { if (!cond) throw new Error(msg); }
function eq(got, want, msg) { if (got !== want) throw new Error(`${msg}: got ${show(got)}, want ${show(want)}`); }
const ctype = (r) => r.headers['content-type'] ?? '';
function isHtml(r, msg) { ok(/^text\/html\b/i.test(ctype(r)), `${msg}: content-type ${show(ctype(r))}, want text/html`); }
function isJson(r, msg) { ok(/^application\/json\b/i.test(ctype(r)), `${msg}: content-type ${show(ctype(r))}, want application/json`); }
function jsonError(r, status, msg) {
  eq(r.status, status, `${msg}: status`);
  isJson(r, msg);
  ok(r.json && typeof r.json.error === 'string' && r.json.error.trim() !== '', `${msg}: body ${show(r.text)} has no "error" message`);
}
function allows(r, methods, msg) {
  eq(r.status, 405, `${msg}: status`);
  const allow = String(r.headers.allow ?? '').split(',').map((m) => m.trim().toUpperCase());
  for (const m of methods) ok(allow.includes(m), `${msg}: Allow ${show(r.headers.allow)} lacks ${m}`);
}

function request(port, method, p, { body, headers = {}, host = '127.0.0.1' } = {}) {
  return new Promise((resolve, reject) => {
    const data = body === undefined ? null : Buffer.from(body);
    const h = { ...headers };
    if (data) h['Content-Length'] = data.length;
    const req = http.request({ host, port, method, path: p, headers: h, agent: false }, (res) => {
      const chunks = [];
      res.on('data', (c) => chunks.push(c));
      res.on('end', () => {
        const text = Buffer.concat(chunks).toString('utf8');
        let json;
        try { json = JSON.parse(text); } catch {}
        resolve({ status: res.statusCode, headers: res.headers, text, json });
      });
      res.on('error', reject);
    });
    req.setTimeout(8000, () => req.destroy(new Error(`${method} ${p}: no answer in 8 s`)));
    req.on('error', reject);
    req.end(data);
  });
}

async function start(dataDir) {
  const mod = await import(pathToFileURL(path.join(ROOT, 'server.mjs')).href);
  ok(typeof mod.createServer === 'function', 'server.mjs does not export createServer');
  const srv = await mod.createServer({ dataDir, now: () => new Date(clock), baseUrl: BASE });
  ok(srv && typeof srv.listen === 'function' && typeof srv.address === 'function', 'createServer did not return an http.Server');
  await new Promise((resolve, reject) => { srv.once('error', reject); srv.listen(0, '127.0.0.1', () => resolve()); });
  const port = srv.address().port;
  const call = (method, p, o) => request(port, method, p, o);
  // Creation requests are spaced 6.5 s apart on the fixed clock (at most 10 in any minute), so only the rate-limit
  // check meets the limit; `at` pins the time instead.
  const tick = (at) => { clock = at ?? clock + 6500; };
  const json = (method, p, body, headers = {}) =>
    call(method, p, { body: JSON.stringify(body), headers: { 'Content-Type': 'application/json', ...headers } });
  const create = (body, at) => { tick(at); return json('POST', '/api/links', body); };
  const form = (fields, at) => {
    tick(at);
    return call('POST', '/shorten', { body: new URLSearchParams(fields).toString(), headers: { 'Content-Type': 'application/x-www-form-urlencoded' } });
  };
  const close = () => new Promise((resolve) => {
    setTimeout(resolve, 3000);
    try { srv.closeAllConnections?.(); srv.close(() => resolve()); } catch { resolve(); }
  });
  return { port, call, json, create, form, close };
}

async function made(r, msg) {
  eq(r.status, 201, `${msg}: status (body ${show(r.text)})`);
  isJson(r, msg);
  return r.json;
}

// A restart: PHASES[name] runs in a fresh process on the same data folder, at the current clock.
function restart(name, dataDir, arg) {
  return new Promise((resolve, reject) => {
    const out = path.join(path.dirname(dataDir), `restart-${name}.json`);
    const child = spawn(process.execPath, [SELF, '--phase', name, dataDir, String(clock), out, JSON.stringify(arg ?? null)],
      { cwd: ROOT, stdio: 'ignore', timeout: 10000, killSignal: 'SIGKILL' });
    children.add(child);
    child.on('error', reject);
    child.on('exit', () => {
      children.delete(child);
      let r;
      try { r = JSON.parse(fs.readFileSync(out, 'utf8')); } catch { return reject(new Error(`after restart: no result (crashed or hung)`)); }
      r.ok ? resolve(r.value) : reject(new Error(`after restart: ${r.why}`));
    });
  });
}

const PHASES = {
  async lookup(s, { code }) {
    const r = await s.call('GET', `/api/links/${code}`);
    eq(r.status, 200, `GET /api/links/${code} after restart`);
    return r.json;
  },
  async persisted(s, { keep, generated, token }) {
    const a = await s.call('GET', '/api/links/keep1');
    eq(a.status, 200, 'lookup keep1 after restart');
    for (const k of ['url', 'created_at', 'expires_at']) eq(a.json[k], keep[k], `keep1 ${k} after restart`);
    eq(a.json.clicks, 2, 'keep1 clicks after restart');
    eq((await s.call('GET', '/keep1')).status, 302, 'GET /keep1 after restart');
    eq((await s.call('GET', '/api/links/keep1')).json?.clicks, 3, 'clicks go on counting after restart');
    const g = await s.call('GET', `/api/links/${generated.code}`);
    eq(g.status, 200, 'the generated link after restart');
    eq(g.json.url, generated.url, 'the generated link url after restart');
    eq((await s.call('GET', '/api/links/gone2')).status, 404, 'deleted link lookup after restart');
    eq((await s.call('GET', '/gone2')).status, 404, 'deleted link redirect after restart');
    eq((await s.create({ url: 'https://example.com/again', alias: 'gone2' })).status, 409, 'a deleted alias after restart');
    eq((await s.create({ url: 'https://example.com/again', alias: 'keep1' })).status, 409, 'an alias in use after restart');
    const d = await s.call('DELETE', '/api/links/keep1', { headers: { Authorization: `Bearer ${token}` } });
    eq(d.status, 204, 'delete with the token from before the restart');
    return true;
  },
};

function freePort() {
  return new Promise((resolve, reject) => {
    const s = net.createServer();
    s.once('error', reject);
    s.listen(0, '127.0.0.1', () => { const { port } = s.address(); s.close(() => resolve(port)); });
  });
}

const CHECKS = {
  async home_page_form(dir) {
    const s = await start(path.join(dir, 'data'));
    const r = await s.call('GET', '/');
    eq(r.status, 200, 'GET /');
    isHtml(r, 'GET /');
    const f = /<form\b[^>]*>/i.exec(r.text);
    ok(f, 'the home page has no <form>');
    ok(/\bmethod\s*=\s*["']?post\b/i.test(f[0]), `form method is not post: ${f[0]}`);
    ok(/\baction\s*=\s*["']?\/shorten(?=["'\s>])/i.test(f[0]), `form action is not /shorten: ${f[0]}`);
    ok(/\bname\s*=\s*["']?url(?=["'\s>\/])/i.test(r.text), 'no field named url');
    ok(/\bname\s*=\s*["']?alias(?=["'\s>\/])/i.test(r.text), 'no field named alias');
  },

  async api_create_generated(dir) {
    const s = await start(path.join(dir, 'data'));
    const l = await made(await s.create({ url: 'https://example.com/some/long/path?x=1' }), 'create');
    ok(typeof l.code === 'string' && /^[A-Za-z0-9]{7}$/.test(l.code), `generated code ${show(l.code)}`);
    eq(l.url, 'https://example.com/some/long/path?x=1', 'url');
    eq(l.short_url, `${BASE}/${l.code}`, 'short_url');
    eq(l.created_at, iso(clock), 'created_at');
    eq(l.expires_at, null, 'expires_at');
    eq(l.clicks, 0, 'clicks');
    ok(typeof l.delete_token === 'string' && l.delete_token.length >= 20, `delete_token ${show(l.delete_token)}`);
    const m = await made(await s.create({ url: 'https://example.org/' }), 'second create');
    ok(m.code !== l.code, 'two links got the same code');
    ok(m.delete_token !== l.delete_token, 'two links got the same delete token');
  },

  async alias_case_sensitive(dir) {
    const s = await start(path.join(dir, 'data'));
    const a = await made(await s.create({ url: 'https://example.com/upper', alias: 'Docs-2026_x' }), 'alias Docs-2026_x');
    eq(a.code, 'Docs-2026_x', 'code');
    eq(a.short_url, `${BASE}/Docs-2026_x`, 'short_url');
    await made(await s.create({ url: 'https://example.com/lower', alias: 'docs-2026_x' }), 'an alias differing only in case');
    const ga = await s.call('GET', '/Docs-2026_x');
    eq(ga.status, 302, 'GET /Docs-2026_x');
    eq(ga.headers.location, 'https://example.com/upper', 'Location of /Docs-2026_x');
    eq((await s.call('GET', '/docs-2026_x')).headers.location, 'https://example.com/lower', 'Location of /docs-2026_x');
    eq((await s.call('GET', '/api/links/docs-2026_x')).json?.url, 'https://example.com/lower', 'lookup docs-2026_x');
  },

  async url_validation(dir) {
    const s = await start(path.join(dir, 'data'));
    const bad = [{}, { url: 123 }, { url: null }, { url: '' }, { url: '   ' }, { url: 'ftp://example.com/file' },
      { url: 'javascript:alert(1)' }, { url: 'mailto:someone@example.com' }, { url: 'example.com/path' }, { url: 'https://' },
      { url: 'http://exa mple.com/' }, { url: 'https://example.com/' + 'a'.repeat(2029) }];
    for (const b of bad) jsonError(await s.create(b), 400, `POST /api/links ${show(b)}`);
    const long = 'https://example.com/' + 'a'.repeat(2028);
    eq((await made(await s.create({ url: long }), 'a 2048-character url')).url, long, 'the 2048-character url');
    eq((await made(await s.create({ url: '  https://example.com/trim \n' }), 'url with spaces around')).url,
      'https://example.com/trim', 'trimmed url');
  },

  async alias_validation(dir) {
    const s = await start(path.join(dir, 'data'));
    for (const alias of ['ab', 'x'.repeat(33), 'has space', 'dot.ted', 'slash/x', 'café', 'x\u{1F600}y', 123, true]) {
      jsonError(await s.create({ url: 'https://example.com/', alias }), 400, `alias ${show(alias)}`);
    }
    eq((await made(await s.create({ url: 'https://example.com/', alias: 'abc' }), 'alias abc')).code, 'abc', 'code');
    const long = 'A_b-' + 'z'.repeat(28);
    eq((await made(await s.create({ url: 'https://example.com/', alias: long }), '32-character alias')).code, long, 'code');
    for (const alias of ['', null]) {
      const l = await made(await s.create({ url: 'https://example.com/', alias }), `alias ${show(alias)}`);
      ok(/^[A-Za-z0-9]{7}$/.test(l.code), `alias ${show(alias)} should generate a code, got ${show(l.code)}`);
    }
  },

  async reserved_aliases(dir) {
    const s = await start(path.join(dir, 'data'));
    for (const alias of ['api', 'Stats', 'SHORTEN', 'new', 'Admin', 'static', 'login']) {
      jsonError(await s.create({ url: 'https://example.com/', alias }), 400, `reserved alias ${alias}`);
    }
    eq((await made(await s.create({ url: 'https://example.com/', alias: 'apis' }), 'alias apis')).code, 'apis', 'code');
  },

  async alias_taken_409(dir) {
    const s = await start(path.join(dir, 'data'));
    await made(await s.create({ url: 'https://example.com/first', alias: 'promo' }), 'alias promo');
    jsonError(await s.create({ url: 'https://example.com/second', alias: 'promo' }), 409, 'promo again');
    eq((await s.call('GET', '/api/links/promo')).json?.url, 'https://example.com/first', 'promo after the 409');
    const g = await made(await s.create({ url: 'https://example.com/gen' }), 'generated');
    jsonError(await s.create({ url: 'https://example.com/other', alias: g.code }), 409, 'an alias equal to a generated code');
  },

  async redirect_and_clicks(dir) {
    const s = await start(path.join(dir, 'data'));
    const l = await made(await s.create({ url: 'https://example.com/landing?ref=abc&x=%20y' }), 'create');
    for (let i = 1; i <= 3; i++) {
      const r = await s.call('GET', `/${l.code}`);
      eq(r.status, 302, `GET /${l.code} #${i}`);
      eq(r.headers.location, 'https://example.com/landing?ref=abc&x=%20y', 'Location');
      ok(/\bno-store\b/i.test(r.headers['cache-control'] ?? ''), `Cache-Control ${show(r.headers['cache-control'])}`);
    }
    eq((await s.call('GET', `/api/links/${l.code}`)).json?.clicks, 3, 'clicks after three redirects');
  },

  async not_found_404(dir) {
    const s = await start(path.join(dir, 'data'));
    await made(await s.create({ url: 'https://example.com/', alias: 'exists' }), 'create');
    for (const p of ['/nope123', '/nope123/stats', '/Exists']) {
      const r = await s.call('GET', p);
      eq(r.status, 404, `GET ${p}`);
      isHtml(r, `GET ${p}`);
    }
    jsonError(await s.call('GET', '/api/links/nope123'), 404, 'GET /api/links/nope123');
  },

  async stats_page(dir) {
    const s = await start(path.join(dir, 'data'));
    const l = await made(await s.create({ url: 'https://example.com/report', alias: 'statme' }), 'create');
    for (let i = 0; i < 2; i++) eq((await s.call('GET', '/statme')).status, 302, 'GET /statme');
    const r = await s.call('GET', '/statme/stats');
    eq(r.status, 200, 'GET /statme/stats');
    isHtml(r, 'stats page');
    ok(r.text.includes('https://example.com/report'), 'the stats page does not show the destination');
    const m = /\bid\s*=\s*["']?clicks["']?[^>]*>\s*(\d+)\s*</i.exec(r.text);
    ok(m, 'no element with id="clicks" holding a number');
    eq(Number(m[1]), 2, 'clicks on the stats page');
    ok(!r.text.includes(l.delete_token), 'the stats page shows the delete token');
  },

  async html_escaping(dir) {
    const s = await start(path.join(dir, 'data'));
    const x1 = 'https://example.com/search?q="><script>alert(1)</script>';
    const x2 = 'https://example.com/?x=" onmouseover="alert(2)';
    const a = await made(await s.create({ url: x1 }), 'create a url with <script>');
    const b = await made(await s.create({ url: x2 }), 'create a url with quotes');
    const pa = await s.call('GET', `/${a.code}/stats`);
    eq(pa.status, 200, 'stats page');
    ok(!pa.text.includes('<script>alert(1)</script>'), 'the stats page writes <script> unescaped');
    ok(pa.text.includes('&lt;script&gt;alert(1)&lt;/script&gt;'), 'the stats page does not show the escaped url');
    const pb = await s.call('GET', `/${b.code}/stats`);
    eq(pb.status, 200, 'stats page');
    ok(!pb.text.includes('" onmouseover="alert(2)'), 'a quote in the url breaks out of an attribute');
  },

  async api_lookup_no_token(dir) {
    const s = await start(path.join(dir, 'data'));
    const l = await made(await s.create({ url: 'https://example.com/look', alias: 'lookme' }), 'create');
    const r = await s.call('GET', '/api/links/lookme');
    eq(r.status, 200, 'GET /api/links/lookme');
    isJson(r, 'lookup');
    const want = { code: 'lookme', url: 'https://example.com/look', short_url: `${BASE}/lookme`, created_at: l.created_at, expires_at: null, clicks: 0 };
    for (const [k, v] of Object.entries(want)) eq(r.json?.[k], v, `lookup ${k}`);
    ok(!('delete_token' in r.json) && !r.text.includes(l.delete_token), 'the lookup shows the delete token');
  },

  async delete_with_token(dir) {
    const s = await start(path.join(dir, 'data'));
    const l = await made(await s.create({ url: 'https://example.com/del', alias: 'gone1' }), 'create');
    const del = (auth, code = 'gone1') => s.call('DELETE', `/api/links/${code}`, { headers: auth ? { Authorization: auth } : {} });
    jsonError(await del(null), 401, 'DELETE without Authorization');
    jsonError(await del('Basic dXNlcjpwYXNz'), 401, 'DELETE with Basic auth');
    jsonError(await del('Bearer wrong-token-0000000000000000'), 403, 'DELETE with a wrong token');
    eq((await s.call('GET', '/gone1')).status, 302, 'the link survives refused deletes');
    const r = await del(`Bearer ${l.delete_token}`);
    eq(r.status, 204, 'DELETE with the token');
    eq(r.text, '', '204 body');
    eq((await s.call('GET', '/gone1')).status, 404, 'redirect after delete');
    eq((await s.call('GET', '/gone1/stats')).status, 404, 'stats after delete');
    jsonError(await s.call('GET', '/api/links/gone1'), 404, 'lookup after delete');
    jsonError(await del(`Bearer ${l.delete_token}`), 404, 'second DELETE');
    jsonError(await del(`Bearer ${l.delete_token}`, 'nothere1'), 404, 'DELETE of an unknown code');
    jsonError(await s.create({ url: 'https://example.com/new', alias: 'gone1' }), 409, 'reusing a deleted alias');
  },

  async expiry(dir) {
    const s = await start(path.join(dir, 'data'));
    const l = await made(await s.create({ url: 'https://example.com/sale', alias: 'sale', expires_at: '2026-03-01T14:00:00+01:00' }, T0), 'create');
    eq(l.expires_at, '2026-03-01T13:00:00.000Z', 'expires_at in UTC');
    clock = T0 + 3599000;
    eq((await s.call('GET', '/sale')).status, 302, 'one second before expiry');
    for (const t of [T0 + 3600000, T0 + 5400000]) {
      clock = t;
      const r = await s.call('GET', '/sale');
      eq(r.status, 410, `GET /sale at ${iso(t)}`);
      isHtml(r, 'expired');
    }
    const k = await s.call('GET', '/api/links/sale');
    eq(k.status, 200, 'lookup of an expired link');
    eq(k.json.clicks, 1, 'clicks (a 410 is not a click)');
    eq(k.json.expires_at, '2026-03-01T13:00:00.000Z', 'expires_at on lookup');
    eq((await s.call('GET', '/sale/stats')).status, 200, 'stats page of an expired link');
  },

  async expiry_validation(dir) {
    const s = await start(path.join(dir, 'data'));
    let at = T0;
    const cases = [(t) => isoS(t - 3600000), (t) => isoS(t), (t) => isoS(t + 365 * DAY + 60000), () => '2026-03-08',
      () => '2026-03-08T00:00:00', () => '2026-06-31T00:00:00Z', () => 'next week', (t) => t + DAY, () => true];
    for (const c of cases) {
      at += 61000;
      const v = c(at);
      jsonError(await s.create({ url: 'https://example.com/', expires_at: v }, at), 400, `expires_at ${show(v)}`);
    }
    at += 61000;
    const edge = await made(await s.create({ url: 'https://example.com/', expires_at: isoS(at + 365 * DAY) }, at), 'expiry exactly 365 days ahead');
    eq(edge.expires_at, iso(at + 365 * DAY), 'expires_at');
    at += 61000;
    eq((await made(await s.create({ url: 'https://example.com/', expires_at: null }, at), 'expires_at null')).expires_at, null, 'expires_at');
  },

  async form_create(dir) {
    const s = await start(path.join(dir, 'data'));
    const r = await s.form({ url: 'https://example.com/a?b=1&c=2', alias: 'formlink' });
    eq(r.status, 201, `POST /shorten (body ${show(r.text)})`);
    isHtml(r, 'form result');
    ok(r.text.includes(`${BASE}/formlink`), 'the result page does not show the short url');
    ok(r.text.includes('https://example.com/a?b=1&amp;c=2'), 'the result page does not show the destination, escaped');
    const g = await s.call('GET', '/formlink');
    eq(g.status, 302, 'GET /formlink');
    eq(g.headers.location, 'https://example.com/a?b=1&c=2', 'Location');
    const r2 = await s.form({ url: 'https://example.com/gen', alias: '' });
    eq(r2.status, 201, 'POST /shorten with an empty alias');
    const m = new RegExp(BASE.replace(/[.\/]/g, '\\$&') + '/([A-Za-z0-9]{7})(?![A-Za-z0-9_-])').exec(r2.text);
    ok(m, 'the result page shows no generated short url');
    eq((await s.call('GET', `/${m[1]}`)).headers.location, 'https://example.com/gen', 'Location of the generated code');
  },

  async form_errors(dir) {
    const s = await start(path.join(dir, 'data'));
    const r = await s.form({ url: 'ftp://example.com/file', alias: 'my-alias' });
    eq(r.status, 400, 'form with an ftp url');
    isHtml(r, 'form error');
    ok(/<form\b/i.test(r.text) && /\bname\s*=\s*["']?url(?=["'\s>\/])/i.test(r.text), 'the error page has no form');
    ok(r.text.includes('ftp://example.com/file') && r.text.includes('my-alias'), 'the submitted values are not filled in');
    const x = await s.form({ url: 'https://example.com/ok', alias: '<b>x</b>' });
    eq(x.status, 400, 'form with an invalid alias');
    ok(!x.text.includes('<b>x</b>'), 'the submitted alias is written unescaped');
    ok(x.text.includes('&lt;b&gt;x&lt;/b&gt;'), 'the submitted alias is not filled in, escaped');
    await made(await s.create({ url: 'https://example.com/t', alias: 'taken1' }), 'create taken1');
    const t = await s.form({ url: 'https://example.com/ok', alias: 'taken1' });
    eq(t.status, 409, 'form with a taken alias');
    isHtml(t, 'form 409');
    ok(/<form\b/i.test(t.text), 'the 409 page has no form');
    clock += 6500;
    const j = await s.call('POST', '/shorten', { body: JSON.stringify({ url: 'https://example.com/' }), headers: { 'Content-Type': 'application/json' } });
    eq(j.status, 415, 'form posted as JSON');
  },

  async api_request_errors(dir) {
    const s = await start(path.join(dir, 'data'));
    const post = (body, type) => {
      clock += 6500;
      return s.call('POST', '/api/links', { body, headers: type ? { 'Content-Type': type } : {} });
    };
    for (const b of ['{oops', '[]', '"https://example.com/"', 'null', '']) jsonError(await post(b, 'application/json'), 400, `body ${show(b)}`);
    const good = JSON.stringify({ url: 'https://example.com/ct' });
    jsonError(await post(good, 'text/plain'), 415, 'Content-Type text/plain');
    jsonError(await post(good, 'application/x-www-form-urlencoded'), 415, 'Content-Type form');
    jsonError(await post(good, null), 415, 'no Content-Type');
    await made(await post(good, 'application/json; charset=utf-8'), 'Content-Type with a charset');
  },

  async body_limit_413(dir) {
    const s = await start(path.join(dir, 'data'));
    const post = (body) => { clock += 6500; return s.call('POST', '/api/links', { body, headers: { 'Content-Type': 'application/json' } }); };
    jsonError(await post(JSON.stringify({ url: 'https://example.com/big', note: 'x'.repeat(9000) })), 413, 'a 9 KB JSON body');
    await made(await post(JSON.stringify({ url: 'https://example.com/fits', note: 'x'.repeat(8000) })), 'an 8 KB body (unknown fields are ignored)');
    clock += 6500;
    const f = await s.call('POST', '/shorten', { body: 'url=https%3A%2F%2Fexample.com%2F&alias=&pad=' + 'x'.repeat(9000),
      headers: { 'Content-Type': 'application/x-www-form-urlencoded' } });
    eq(f.status, 413, 'a 9 KB form body');
  },

  async methods_405_and_404(dir) {
    const s = await start(path.join(dir, 'data'));
    await made(await s.create({ url: 'https://example.com/', alias: 'meth1' }), 'create');
    allows(await s.call('PUT', '/api/links', { body: '{}', headers: { 'Content-Type': 'application/json' } }), ['POST'], 'PUT /api/links');
    allows(await s.call('PATCH', '/api/links/meth1', { body: '{}', headers: { 'Content-Type': 'application/json' } }), ['GET', 'DELETE'], 'PATCH /api/links/meth1');
    allows(await s.call('POST', '/meth1'), ['GET'], 'POST /meth1');
    allows(await s.call('DELETE', '/'), ['GET'], 'DELETE /');
    const r = await s.call('GET', '/a/b/c');
    eq(r.status, 404, 'GET /a/b/c');
    isHtml(r, 'GET /a/b/c');
    jsonError(await s.call('GET', '/api/nothing'), 404, 'GET /api/nothing');
  },

  async rate_limit(dir) {
    const s = await start(path.join(dir, 'data'));
    const post = (body) => s.json('POST', '/api/links', body);
    clock = T0;
    for (let i = 0; i < 5; i++) jsonError(await post({ url: `ftp://example.com/${i}` }), 400, 'an invalid request');
    for (let i = 1; i <= 10; i++) await made(await post({ url: `https://example.com/${i}` }), `creation ${i} of 10 (refused requests do not count)`);
    jsonError(await post({ url: 'https://example.com/11' }), 429, 'the 11th creation in a minute');
    clock = T0 + 30000;
    const r = await post({ url: 'https://example.com/12' });
    jsonError(r, 429, '30 s later');
    const ra = String(r.headers['retry-after'] ?? '');
    ok(/^\d+$/.test(ra) && Number(ra) >= 29 && Number(ra) <= 31, `Retry-After ${show(r.headers['retry-after'])}, want 30`);
    jsonError(await post({ url: 'not a url' }), 429, 'an invalid request over the limit');
    eq((await s.form({ url: 'https://example.com/form' }, clock)).status, 429, 'the form over the limit');
    clock = T0 + 61000;
    await made(await post({ url: 'https://example.com/13' }), 'a minute later');
  },

  async concurrent_clicks_saved(dir) {
    const dataDir = path.join(dir, 'data');
    const s = await start(dataDir);
    await made(await s.create({ url: 'https://example.com/hot', alias: 'hot' }), 'create');
    const rs = await Promise.all(Array.from({ length: 40 }, () => s.call('GET', '/hot')));
    eq(rs.filter((r) => r.status === 302).length, 40, '302s for 40 concurrent clicks');
    eq((await s.call('GET', '/api/links/hot')).json?.clicks, 40, 'clicks after 40 concurrent clicks');
    await s.close();
    eq((await restart('lookup', dataDir, { code: 'hot' }))?.clicks, 40, 'clicks after a restart');
  },

  async restart_persistence(dir) {
    const dataDir = path.join(dir, 'nested', 'deeper', 'data');
    const s = await start(dataDir);
    const keep = await made(await s.create({ url: 'https://example.com/keep', alias: 'keep1', expires_at: isoS(T0 + 2 * DAY) }), 'create keep1');
    const gone = await made(await s.create({ url: 'https://example.com/gone', alias: 'gone2' }), 'create gone2');
    const generated = await made(await s.create({ url: 'https://example.com/generated' }), 'create generated');
    for (let i = 0; i < 2; i++) eq((await s.call('GET', '/keep1')).status, 302, 'GET /keep1');
    eq((await s.call('DELETE', '/api/links/gone2', { headers: { Authorization: `Bearer ${gone.delete_token}` } })).status, 204, 'delete gone2');
    await s.close();
    await restart('persisted', dataDir, { keep, generated, token: keep.delete_token });
  },

  async cli_starts(dir) {
    const port = await freePort();
    const dataDir = path.join(dir, 'cli', 'data');
    const child = spawn(process.execPath, ['server.mjs', '--port', String(port), '--data', dataDir], { cwd: ROOT, stdio: 'ignore' });
    children.add(child);
    let host = null;
    for (let i = 0; i < 64 && !host; i++) {
      for (const h of ['127.0.0.1', '::1']) {
        try {
          if ((await request(port, 'GET', '/', { host: h })).status === 200) { host = h; break; }
        } catch {}
      }
      if (!host) await new Promise((r) => setTimeout(r, 125));
    }
    ok(host, `node server.mjs --port ${port} --data DIR: GET / never answered 200`);
    const r = await request(port, 'POST', '/api/links', { host, body: JSON.stringify({ url: 'https://example.com/cli' }),
      headers: { 'Content-Type': 'application/json', Host: `shorty.test:${port}` } });
    const l = await made(r, 'create through the command-line server');
    eq(l.short_url, `http://shorty.test:${port}/${l.code}`, 'short_url without a base url (from the Host header)');
    eq((await request(port, 'GET', `/${l.code}`, { host })).status, 302, 'redirect');
    ok(fs.existsSync(dataDir), 'the --data folder was not created');
  },
};

function killChildren() {
  for (const c of children) { try { c.kill('SIGKILL'); } catch {} }
}

const mode = process.argv[2];
if (mode === '--case' || mode === '--phase') {
  const finish = (res, out) => {
    try { fs.writeFileSync(out, JSON.stringify(res)); } catch {}
    killChildren();
    process.exit(0);
  };
  // An uncaught error in the server's code would bring a real server down: it fails the check, with its reason.
  const out = process.argv[mode === '--case' ? 5 : 6];
  process.on('uncaughtException', (e) => finish({ ok: false, why: `uncaught exception: ${e?.stack ?? e}` }, out));
  process.on('unhandledRejection', (e) => finish({ ok: false, why: `unhandled rejection: ${e?.stack ?? e}` }, out));
  if (mode === '--case') {
    const [name, dir] = process.argv.slice(3);
    setTimeout(() => finish({ ok: false, why: 'timed out' }, out), CASE_TIMEOUT - 4000);
    try {
      await CHECKS[name](dir);
      finish({ ok: true }, out);
    } catch (e) {
      finish({ ok: false, why: String(e?.stack ?? e) }, out);
    }
  } else {
    const [name, dataDir, clockText, , arg] = process.argv.slice(3);
    clock = Number(clockText);
    try {
      const s = await start(dataDir);
      finish({ ok: true, value: await PHASES[name](s, JSON.parse(arg)) }, out);
    } catch (e) {
      finish({ ok: false, why: String(e?.message ?? e) }, out);
    }
  }
} else {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'shorty-check-'));
  for (const name of Object.keys(CHECKS)) {
    const dir = path.join(tmp, name);
    const out = path.join(dir, 'result.json');
    let res = { ok: false, why: '' };
    try {
      fs.mkdirSync(dir, { recursive: true });
      const r = spawnSync(process.execPath, [SELF, '--case', name, dir, out], { cwd: ROOT, stdio: 'ignore', timeout: CASE_TIMEOUT, killSignal: 'SIGKILL' });
      if (fs.existsSync(out)) res = JSON.parse(fs.readFileSync(out, 'utf8'));
      else res.why = r.error ? String(r.error) : `no result (exit ${r.status}, signal ${r.signal})`;
    } catch (e) {
      res.why = String(e);
    }
    console.log(JSON.stringify({ Test: name, Action: res.ok ? 'pass' : 'fail' }));
    if (!res.ok) console.error(`FAIL ${name}: ${res.why}`.slice(0, 800));
  }
  try { fs.rmSync(tmp, { recursive: true, force: true }); } catch {}
}
