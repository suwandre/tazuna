// Shorty: a URL shortener on node:http. See SPEC.md.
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
