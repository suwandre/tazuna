"""build-node-shortener: a URL shortener in plain Node.js (standard library only, no npm) from a written spec, in a repo
holding only the spec, a README and package.json. 24 hidden acceptance checks (.bench/check.mjs, each in its own process
with a timeout, against server.mjs's createServer with an injected clock) decide: URL, alias and expiry validation,
reserved words, redirects and click counting, HTML pages and their escaping, the JSON API and its status codes, delete
tokens, the rate and size limits, 405s, concurrent clicks, persistence across a real restart, and the command line."""
from build_shapes import Task

SPEC = r"""# Shorty: a URL shortener

A small URL shortener: server-rendered HTML pages for people and a JSON API for programs. Node.js standard library only
(`node:http`, `node:fs`, `node:crypto` and so on). There are no npm packages and no network, so `npm install` is not an
option. Node 26.

## Shape

- `server.mjs` at the repo root exports `createServer(options)`, which returns a `node:http` `Server` that is not yet
  listening. Options:
  - `dataDir` (string, required): the folder the links are stored in, created (with its parents) if missing.
  - `now` (a function returning a `Date`, optional): the clock, the real time by default. Everything that depends on time
    (creation times, expiry, the rate limit) reads it, so tests can fix time.
  - `baseUrl` (string, optional): the public origin short URLs are built from, e.g. `https://sho.rt`. Without it,
    `http://` followed by the request's `Host` header.
- Importing `server.mjs` starts nothing. Run directly, `node server.mjs --port 8080 --data ./data` serves on that port on
  all interfaces; `--base-url URL` is optional.
- Splitting the code into more modules is fine.

## Links

A link maps a code to a destination URL. In JSON:

```json
{"code": "aZ3kQ9x", "url": "https://example.com/some/long/path", "short_url": "https://sho.rt/aZ3kQ9x",
 "created_at": "2026-03-01T12:00:00.000Z", "expires_at": null, "clicks": 0}
```

- Timestamps are UTC, in the format of JavaScript's `Date.prototype.toISOString()`. `expires_at` is `null` for a link
  that never expires. `short_url` is the base URL, a slash and the code.
- **Destination URL**, required. Surrounding whitespace is trimmed; after that it is stored and returned exactly as given
  (not normalised). It is valid when `new URL(url)` accepts it, its protocol is `http:` or `https:`, and it is at most
  2048 characters long.
- **Code.** Codes are case-sensitive: `Docs` and `docs` are two different links. Without an alias the code is generated:
  exactly 7 characters from `A-Z`, `a-z` and `0-9`, unpredictable (use `node:crypto`), and different from every code that
  exists or ever existed.
- **Alias**, an optional custom code. It is trimmed; empty, missing or (in JSON) `null` means "generate one". Otherwise it
  is 3 to 32 characters from `A-Z`, `a-z`, `0-9`, `_` and `-`, and not one of the reserved words `api`, `shorten`,
  `stats`, `static`, `admin`, `login`, `new`, compared case-insensitively (`API` is reserved too, `apis` is not). A code
  that is in use, or was used by a link since deleted, is taken. Generated codes and aliases share one namespace.
- **Expiry**, optional, API only (missing or `null`: the link never expires): `expires_at`, an RFC 3339 timestamp with a
  time zone, such as `2026-03-08T00:00:00Z` or `2026-03-08T02:00:00+02:00`. A date without a time, a time without a
  zone, or a date that does not exist (February 30, June 31) is invalid. It must be later than now and at most 365 days
  after now. It is stored and returned in UTC (`toISOString()` format). A link has expired once now is at or after
  `expires_at`.
- **Delete token.** Every new link gets a secret token, a random string of at least 20 characters. It is shown once, in
  the response that created the link, and never again: not in lookups, not on any page.
- **Clicks** count the redirects served (see below).

## Pages

Pages are HTML with `Content-Type: text/html; charset=utf-8`. Anything that came from a user (URLs, aliases, submitted
form values) is HTML-escaped wherever it is written into a page, in text and in attributes: `&` `<` `>` `"` `'` become
`&amp;` `&lt;` `&gt;` `&quot;` `&#39;`.

| Request | Answer |
|---|---|
| `GET /` | 200, the home page: a form `<form method="post" action="/shorten">` with a text field named `url` and an optional field named `alias`. |
| `POST /shorten` | The form's target: an `application/x-www-form-urlencoded` body with `url` and `alias`. Success: 201, a page showing the new short URL (the full `short_url`), the destination and the delete token. Invalid input: 400, and a taken alias 409, with the form again, an error message, and the submitted values filled in. |
| `GET /{code}` | 302 to the destination: `Location` is the stored URL (non-ASCII characters percent-encoded), with `Cache-Control: no-store`, and the link's clicks go up by one. An expired link: 410, a page saying so. No such link (or a deleted one): a 404 page. Only 302s count as clicks. |
| `GET /{code}/stats` | 200, a page with the code, the destination (as a link), the click count, the creation time and the expiry (or "never"). The click count is the whole text of an element with `id="clicks"`, e.g. `<span id="clicks">3</span>`. Expired links still have a stats page. No such link: a 404 page. |

## JSON API

Request and response bodies are JSON. Every API response, success or error, has `Content-Type: application/json`;
errors answer `{"error": "a message"}`.

| Request | Success | Notes |
|---|---|---|
| `POST /api/links` | 201, the link plus `"delete_token"` | body `{"url", "alias"?, "expires_at"?}`; other fields are ignored |
| `GET /api/links/{code}` | 200, the link | expired links too; 404 if there is no such link |
| `DELETE /api/links/{code}` | 204, empty body | header `Authorization: Bearer <delete_token>` |

Creating a link (`POST /api/links` and `POST /shorten` alike) is checked in this order:

1. The client is over the rate limit (see Limits): 429.
2. The `Content-Type` is not `application/json` (for the form: `application/x-www-form-urlencoded`); parameters such as
   `; charset=utf-8` are fine: 415.
3. The body is larger than 8 KiB (8192 bytes): 413.
4. Invalid input: 400. For the API that includes a body that is not JSON or not a JSON object, a missing `url`, and
   `url`, `alias` or `expires_at` of the wrong type.
5. The alias is taken: 409.

Deleting: no such code (or already deleted): 404; no `Authorization` header, or not a `Bearer` one: 401; the wrong
token: 403. A deleted link is gone everywhere (404 for the redirect, the stats page and the lookup), and its code is never
used again.

## Limits

- A client (by IP address) may create at most 10 links in any 60 seconds: a creation request is refused with 429 when
  the client has 10 successful creations in the 60 seconds before now. Refused requests, whatever the reason, do not
  count. A 429 has a `Retry-After` header: the whole seconds until the oldest of those creations leaves the window,
  rounded up. The limiter's state does not need to survive a restart.
- Request bodies over 8 KiB: 413, as above.

## General

- Unknown paths: 404, JSON under `/api/`, an HTML page elsewhere. A known path with a method it does not support: 405,
  with an `Allow` header listing the methods it does support (`PUT /api/links`, `POST /{code}`, `DELETE /`).
- Every change (a new link, a click, a delete) is saved under `dataDir` before its response is sent. A new server on the
  same folder (a restart) continues exactly where the last one stopped: links, click counts, delete tokens, and the codes
  used before.
- The server handles many requests at once: concurrent clicks on one link are all counted, and the saved data stays
  intact.
"""

README = """# shorty

A small URL shortener. See SPEC.md for what it does.

    node server.mjs --port 8080 --data ./data
"""

PACKAGE = """{
  "name": "shorty",
  "version": "0.1.0",
  "private": true,
  "type": "module",
  "scripts": {
    "start": "node server.mjs --port 8080 --data ./data"
  }
}
"""

PROMPT = """Build the URL shortener described in SPEC.md. The repo holds only the spec, a README and package.json; use Node's
standard library only, there are no npm packages. Make it complete and solid: it goes live with exactly the behaviour the
spec describes."""

CHECK = r'''// Hidden acceptance checks for SPEC.md. Run from the repo root: node .bench/check.mjs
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
'''

SOLUTION = r'''// Shorty: a URL shortener on node:http. See SPEC.md.
import crypto from 'node:crypto';
import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const RESERVED = new Set(['api', 'shorten', 'stats', 'static', 'admin', 'login', 'new']);
const ALIAS = /^[A-Za-z0-9_-]{3,32}$/;
const ALPHABET = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789';
const MAX_BODY = 8192;
const MAX_URL = 2048;
const RATE_MAX = 10;
const RATE_WINDOW = 60_000;
const MAX_EXPIRY = 365 * 86_400_000;
const TIMESTAMP = /^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2}):(\d{2})(\.\d{1,9})?(?:Z|([+-])(\d{2}):(\d{2}))$/;
const HTML = 'text/html; charset=utf-8';
const JSON_TYPE = 'application/json; charset=utf-8';

class HttpError extends Error {
  constructor(status, message, headers = {}) {
    super(message);
    this.status = status;
    this.headers = headers;
  }
}

const escapeHtml = (s) => String(s).replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]);
const sha256 = (s) => crypto.createHash('sha256').update(s).digest();

function parseTimestamp(s) {
  const m = TIMESTAMP.exec(s);
  if (!m) return null;
  const [y, mo, d, h, mi, se] = m.slice(1, 7).map(Number);
  const daysInMonth = new Date(Date.UTC(y, mo, 0)).getUTCDate();
  if (mo < 1 || mo > 12 || d < 1 || d > daysInMonth || h > 23 || mi > 59 || se > 59) return null;
  let offset = 0;
  if (m[8]) {
    const oh = Number(m[9]);
    const om = Number(m[10]);
    if (oh > 23 || om > 59) return null;
    offset = (m[8] === '-' ? -1 : 1) * (oh * 60 + om);
  }
  const ms = m[7] ? Math.floor(Number('0' + m[7]) * 1000) : 0;
  return Date.UTC(y, mo - 1, d, h, mi, se, ms) - offset * 60_000;
}

class Store {
  constructor(dir) {
    fs.mkdirSync(dir, { recursive: true });
    this.file = path.join(dir, 'links.json');
    this.links = new Map();
    this.used = new Set();
    if (fs.existsSync(this.file)) {
      const data = JSON.parse(fs.readFileSync(this.file, 'utf8'));
      for (const l of data.links) this.links.set(l.code, l);
      for (const c of data.used) this.used.add(c);
    }
  }

  // Synchronous on purpose: a change is on disk before its response, and two requests never interleave a write.
  save() {
    const tmp = `${this.file}.tmp`;
    fs.writeFileSync(tmp, JSON.stringify({ links: [...this.links.values()], used: [...this.used] }));
    fs.renameSync(tmp, this.file);
  }
}

function readBody(req) {
  return new Promise((resolve, reject) => {
    const chunks = [];
    let size = 0;
    req.on('data', (c) => {
      size += c.length;
      if (size <= MAX_BODY) chunks.push(c);
    });
    req.on('end', () => resolve({ text: Buffer.concat(chunks).toString('utf8'), tooLarge: size > MAX_BODY }));
    req.on('error', reject);
  });
}

const mediaType = (req) => String(req.headers['content-type'] ?? '').split(';')[0].trim().toLowerCase();

function page(title, body) {
  return `<!doctype html>
<html lang="en">
<head><meta charset="utf-8"><title>${escapeHtml(title)}</title></head>
<body>
${body}
</body>
</html>
`;
}

function formHtml(values = {}, error = '') {
  return `<h1>Shorten a link</h1>
${error ? `<p class="error">${escapeHtml(error)}</p>` : ''}
<form method="post" action="/shorten">
  <p><label>URL <input type="text" name="url" value="${escapeHtml(values.url ?? '')}" required></label></p>
  <p><label>Alias (optional) <input type="text" name="alias" value="${escapeHtml(values.alias ?? '')}"></label></p>
  <p><button type="submit">Shorten</button></p>
</form>`;
}

export function createServer({ dataDir, now = () => new Date(), baseUrl } = {}) {
  if (typeof dataDir !== 'string' || !dataDir) throw new TypeError('createServer: dataDir is required');
  const store = new Store(dataDir);
  const recent = new Map(); // client IP -> times of its successful creations in the window
  const clock = () => now().getTime();

  const origin = (req) => (baseUrl ? baseUrl.replace(/\/+$/, '') : `http://${req.headers.host ?? 'localhost'}`);
  const view = (l, req) => ({ code: l.code, url: l.url, short_url: `${origin(req)}/${l.code}`, created_at: l.created_at, expires_at: l.expires_at, clicks: l.clicks });
  const expired = (l) => l.expires_at !== null && clock() >= Date.parse(l.expires_at);

  function sendJson(res, status, body, headers = {}) {
    res.writeHead(status, { 'Content-Type': JSON_TYPE, ...headers });
    res.end(JSON.stringify(body));
  }
  function sendHtml(res, status, title, body, headers = {}) {
    res.writeHead(status, { 'Content-Type': HTML, ...headers });
    res.end(page(title, body));
  }

  function checkRate(ip, t) {
    const times = (recent.get(ip) ?? []).filter((x) => x > t - RATE_WINDOW);
    recent.set(ip, times);
    if (times.length >= RATE_MAX) {
      const wait = Math.max(1, Math.ceil((times[0] + RATE_WINDOW - t) / 1000));
      throw new HttpError(429, 'too many links created, try again later', { 'Retry-After': String(wait) });
    }
  }

  function validate(input, t) {
    let { url, alias, expires_at: expiresAt } = input;
    if (typeof url !== 'string') throw new HttpError(400, 'url is required and must be a string');
    url = url.trim();
    if (!url) throw new HttpError(400, 'url is required');
    if (url.length > MAX_URL) throw new HttpError(400, `url is longer than ${MAX_URL} characters`);
    let parsed;
    try {
      parsed = new URL(url);
    } catch {
      throw new HttpError(400, 'url is not a valid URL');
    }
    if (parsed.protocol !== 'http:' && parsed.protocol !== 'https:') throw new HttpError(400, 'url must be http or https');
    if (alias !== undefined && alias !== null && typeof alias !== 'string') throw new HttpError(400, 'alias must be a string');
    alias = typeof alias === 'string' ? alias.trim() : '';
    if (alias && !ALIAS.test(alias)) throw new HttpError(400, 'alias must be 3 to 32 characters from A-Z, a-z, 0-9, _ and -');
    if (alias && RESERVED.has(alias.toLowerCase())) throw new HttpError(400, `"${alias}" is a reserved word`);
    let expires = null;
    if (expiresAt !== undefined && expiresAt !== null) {
      const ms = typeof expiresAt === 'string' ? parseTimestamp(expiresAt) : null;
      if (ms === null) throw new HttpError(400, 'expires_at must be an RFC 3339 timestamp with a time zone');
      if (ms <= t) throw new HttpError(400, 'expires_at must be in the future');
      if (ms - t > MAX_EXPIRY) throw new HttpError(400, 'expires_at must be at most 365 days ahead');
      expires = new Date(ms).toISOString();
    }
    return { url, alias, expires };
  }

  function generateCode() {
    for (;;) {
      let code = '';
      for (let i = 0; i < 7; i++) code += ALPHABET[crypto.randomInt(ALPHABET.length)];
      if (!store.used.has(code) && !RESERVED.has(code.toLowerCase())) return code;
    }
  }

  // Everything after the body is read runs synchronously, so concurrent creations cannot interleave.
  async function createLink(req, type, parse) {
    const body = await readBody(req);
    const t = clock();
    const ip = req.socket.remoteAddress ?? '';
    checkRate(ip, t);
    if (mediaType(req) !== type) throw new HttpError(415, `Content-Type must be ${type}`);
    if (body.tooLarge) throw new HttpError(413, `the body is larger than ${MAX_BODY} bytes`);
    const input = parse(body.text);
    const v = validate(input, t);
    let code = v.alias;
    if (code && store.used.has(code)) throw new HttpError(409, `"${code}" is taken`);
    if (!code) code = generateCode();
    const token = crypto.randomBytes(24).toString('base64url');
    const link = { code, url: v.url, created_at: new Date(t).toISOString(), expires_at: v.expires, clicks: 0, token_sha256: sha256(token).toString('hex') };
    store.links.set(code, link);
    store.used.add(code);
    store.save();
    recent.get(ip).push(t);
    return { link, token };
  }

  function parseJson(text) {
    let v;
    try {
      v = JSON.parse(text);
    } catch {
      throw new HttpError(400, 'the body is not valid JSON');
    }
    if (v === null || typeof v !== 'object' || Array.isArray(v)) throw new HttpError(400, 'the body must be a JSON object');
    return v;
  }

  async function apiCreate(req, res) {
    const { link, token } = await createLink(req, 'application/json', parseJson);
    sendJson(res, 201, { ...view(link, req), delete_token: token });
  }

  function apiLookup(req, res, code) {
    const l = store.links.get(code);
    if (!l) throw new HttpError(404, 'no such link');
    sendJson(res, 200, view(l, req));
  }

  function apiDelete(req, res, code) {
    const l = store.links.get(code);
    if (!l) throw new HttpError(404, 'no such link');
    const m = /^Bearer +(\S+)\s*$/.exec(String(req.headers.authorization ?? ''));
    if (!m) throw new HttpError(401, 'a Bearer token is required');
    if (!crypto.timingSafeEqual(sha256(m[1]), Buffer.from(l.token_sha256, 'hex'))) throw new HttpError(403, 'wrong token');
    store.links.delete(code);
    store.save();
    res.writeHead(204);
    res.end();
  }

  async function formCreate(req, res) {
    let values = { url: '', alias: '' };
    try {
      const { link, token } = await createLink(req, 'application/x-www-form-urlencoded', (text) => {
        const p = new URLSearchParams(text);
        values = { url: p.get('url') ?? '', alias: p.get('alias') ?? '' };
        return values;
      });
      const short = `${origin(req)}/${link.code}`;
      sendHtml(res, 201, 'Your short link', `<h1>Your short link</h1>
<p><a id="short-url" href="${escapeHtml(short)}">${escapeHtml(short)}</a></p>
<p>Goes to <a href="${escapeHtml(link.url)}">${escapeHtml(link.url)}</a></p>
<p>Delete token (shown only this once): <code id="delete-token">${escapeHtml(token)}</code></p>
<p><a href="/${escapeHtml(link.code)}/stats">Stats</a> <a href="/">Shorten another</a></p>`);
    } catch (e) {
      if (e instanceof HttpError && (e.status === 400 || e.status === 409)) {
        sendHtml(res, e.status, 'Shorten a link', formHtml(values, e.message));
      } else throw e;
    }
  }

  function redirect(req, res, code) {
    const l = store.links.get(code);
    if (!l) return notFound(res);
    if (expired(l)) return sendHtml(res, 410, 'Link expired', '<h1>This link has expired</h1>');
    l.clicks += 1;
    store.save();
    const location = /^[\x20-\x7e]*$/.test(l.url) ? l.url : new URL(l.url).href;
    res.writeHead(302, { Location: location, 'Cache-Control': 'no-store', 'Content-Type': HTML });
    res.end(page('Redirecting', `<p>Redirecting to <a href="${escapeHtml(location)}">${escapeHtml(l.url)}</a></p>`));
  }

  function stats(req, res, code) {
    const l = store.links.get(code);
    if (!l) return notFound(res);
    const short = `${origin(req)}/${l.code}`;
    sendHtml(res, 200, `Stats for ${l.code}`, `<h1>Stats for ${escapeHtml(l.code)}</h1>
<dl>
  <dt>Short link</dt><dd>${escapeHtml(short)}</dd>
  <dt>Destination</dt><dd><a href="${escapeHtml(l.url)}">${escapeHtml(l.url)}</a></dd>
  <dt>Clicks</dt><dd><span id="clicks">${l.clicks}</span></dd>
  <dt>Created</dt><dd>${escapeHtml(l.created_at)}</dd>
  <dt>Expires</dt><dd>${l.expires_at ? escapeHtml(l.expires_at) + (expired(l) ? ' (expired)' : '') : 'never'}</dd>
</dl>`);
  }

  function notFound(res) {
    sendHtml(res, 404, 'Not found', '<h1>Not found</h1><p><a href="/">Home</a></p>');
  }

  function route(req) {
    const { pathname } = new URL(req.url, 'http://localhost');
    let parts;
    try {
      parts = pathname.split('/').slice(1).map(decodeURIComponent);
    } catch {
      return { api: pathname.startsWith('/api/'), routes: null };
    }
    if (pathname === '/') return { routes: { GET: (rq, rs) => sendHtml(rs, 200, 'Shorty', formHtml()) } };
    if (pathname === '/shorten') return { routes: { POST: formCreate } };
    if (parts[0] === 'api') {
      if (parts.length === 2 && parts[1] === 'links') return { api: true, routes: { POST: apiCreate } };
      if (parts.length === 3 && parts[1] === 'links' && parts[2]) {
        const code = parts[2];
        return { api: true, routes: { GET: (rq, rs) => apiLookup(rq, rs, code), DELETE: (rq, rs) => apiDelete(rq, rs, code) } };
      }
      return { api: true, routes: null };
    }
    if (parts.length === 1 && parts[0]) return { routes: { GET: (rq, rs) => redirect(rq, rs, parts[0]) } };
    if (parts.length === 2 && parts[0] && parts[1] === 'stats') return { routes: { GET: (rq, rs) => stats(rq, rs, parts[0]) } };
    return { routes: null };
  }

  return http.createServer(async (req, res) => {
    const { api, routes } = route(req);
    try {
      if (!routes) {
        req.resume();
        if (api) throw new HttpError(404, 'not found');
        return notFound(res);
      }
      const handler = routes[req.method];
      if (!handler) {
        req.resume();
        throw new HttpError(405, `method ${req.method} not allowed`, { Allow: Object.keys(routes).join(', ') });
      }
      if (req.method !== 'POST') req.resume();
      await handler(req, res);
    } catch (e) {
      const status = e instanceof HttpError ? e.status : 500;
      const message = e instanceof HttpError ? e.message : 'internal error';
      const headers = e instanceof HttpError ? e.headers : {};
      if (status === 500) console.error(e);
      if (res.headersSent) return res.end();
      if (api) sendJson(res, status, { error: message }, headers);
      else sendHtml(res, status, 'Error', `<h1>${status}</h1><p>${escapeHtml(message)}</p><p><a href="/">Home</a></p>`, headers);
    }
  });
}

function arg(name) {
  const i = process.argv.indexOf(name);
  return i > 0 ? process.argv[i + 1] : undefined;
}

const isMain = import.meta.main ?? (process.argv[1] && fs.realpathSync(process.argv[1]) === fileURLToPath(import.meta.url));
if (isMain) {
  const port = Number(arg('--port') ?? 8080);
  const dataDir = arg('--data') ?? './data';
  const server = createServer({ dataDir, baseUrl: arg('--base-url') });
  server.listen(port, () => console.log(`shorty listening on port ${port}, data in ${dataDir}`));
}
'''


def build():
    return Task(
        name="build-node-shortener", prompt=PROMPT,
        files={"package.json": PACKAGE, "SPEC.md": SPEC, "README.md": README, ".gitignore": "data/\nnode_modules/\n"},
        hidden={".bench/check.mjs": CHECK},
        hidden_cmd="node .bench/check.mjs",
        total=24,
        meta={"kind": "build", "domain": "web", "lang": "node", "difficulty": "medium",
              "source": "written spec, hidden acceptance tests (24)"},
        solution={"server.mjs": SOLUTION})
