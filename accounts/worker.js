// The web app's server on Cloudflare (docs/SYNC.md): its static files, and accounts that hold what linked computers sent. All
// of that is sealed before it comes (src/sync/, desktop/site/you/account.ts): nothing here opens it, and there is no email
// address, no name and no password. Keeps no log.
import { DurableObject } from "cloudflare:workers";

const MINUTE = 60_000, DAY = 86_400_000;
/** A challenge is good for so long, a session, and a passkey that was just used. */
const ASKED = 5 * MINUTE, SESSION = 30 * DAY, SURE = 5 * MINUTE;
/** Of one account, and of one request: what a request may bring, in letters. */
const PASSKEYS = 20, COMPUTERS = 30, SESSIONS = 30, RECORDS = 20_000, PUTS = 200, GOTS = 1000, BOX = 32_000, SMALL = 64 << 10, LARGE = 2 << 20;
/** All records of an account together, in one answer, and how many it may write in a day (a first link brings years at once). */
const ALL = 32 << 20, ANSWER = 4 << 20, WRITES = 6000;
/** New accounts from one address in a day, and how long one stays that never linked a computer. */
const NEW = 10, EMPTY = 7 * DAY;
/** A code is good for so long (as at the computer, src/sync/link.rs); one side says at most so much. */
const GOOD = 10 * MINUTE, WORDS = 40, LONGEST = 8192;
const ID = /^[\w-]{22}$/, HASH = /^[\w-]{43}$/, SEALED = /^[\w-]+$/, START = /^[A-Z2-9]{4}$/;

const te = new TextEncoder(), S = crypto.subtle;
const unb64 = (s) => Uint8Array.from(atob(String(s).replace(/-/g, "+").replace(/_/g, "/")), (c) => c.charCodeAt(0));
const b64 = (b) => { let s = ""; for (const x of new Uint8Array(b)) s += String.fromCharCode(x); return btoa(s).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, ""); };
const random = (n) => b64(crypto.getRandomValues(new Uint8Array(n)));
const bytes = (x) => (typeof x === "string" ? te.encode(x) : x);
const sha = async (x) => new Uint8Array(await S.digest("SHA-256", bytes(x)));
const same = (a, b) => { const x = bytes(a), y = bytes(b); return x.length === y.length && S.timingSafeEqual(x, y); };
const text = (v, most, shape) => typeof v === "string" && v.length <= most && (!shape || shape.test(v));

const said = (v, status = 200, more = {}) => new Response(JSON.stringify(v), { status, headers: { "Content-Type": "application/json", "Cache-Control": "no-store", "X-Content-Type-Options": "nosniff", ...more } });
/** What an account's object answers instead of throwing: only its words would come through. */
const no = (status, why, more = {}) => ({ no: status, why, ...more });
const answer = ({ no: status, why, ...more }) => said({ why, ...more }, status);
const OUT = no(401, "You are signed out."), BAD = no(400, "That cannot be read.");

const origins = (env) => String(env.ORIGINS).split(/[\s,]+/).filter(Boolean);
/** Who asks, for counting: an address, or the network of one where a home has them by the billion (IPv6, /64). */
export function who(req) {
  const at = req.headers.get("CF-Connecting-IP") ?? "";
  if (!at.includes(":")) return at;
  const [a, b] = at.split("::").map((x) => x.split(":").filter(Boolean));
  return (b ? [...a, ...Array(Math.max(0, 8 - a.length - b.length)).fill("0"), ...b] : a).slice(0, 4).map((x) => x.replace(/^0+(?=.)/, "")).join(":");
}

// ---- the session: a cookie that no script can read, sent by our own pages only

const cookie = (url) => (url.protocol === "https:" ? "__Host-tazuna" : "tazuna");
const keeps = (url, value, secs) => ({ "Set-Cookie": `${cookie(url)}=${value}; Path=/; Max-Age=${secs}; HttpOnly; SameSite=Strict${url.protocol === "https:" ? "; Secure" : ""}` });
function session(req, url) {
  const name = `${cookie(url)}=`, v = (req.headers.get("Cookie") ?? "").split(/;\s*/).find((c) => c.startsWith(name))?.slice(name.length) ?? "", [a, token] = v.split(".");
  return ID.test(a) && HASH.test(token ?? "") ? { a, token } : null;
}

// ---- challenges: signed here and not kept, until they are used

let secret = null;
/** One of its kind by name, kept where `WHERE` says ("eu"): decided before there is any, an object stays where it was made. */
const its = (env, kind, name) => { const all = env.WHERE ? env[kind].jurisdiction(env.WHERE) : env[kind]; return all.get(all.idFromName(name)); };
const gate = (env) => its(env, "GATE", "gate");
async function signer(env) {
  secret ??= S.importKey("raw", unb64(await gate(env).secret()), { name: "HMAC", hash: "SHA-256" }, false, ["sign", "verify"]);
  try { return await secret; } catch (e) { secret = null; throw e; }
}
/** `for_`: "in", or the name of the account to be made. */
async function challenge(env, for_) {
  const c = `${random(16)}.${Date.now() + ASKED}`;
  return b64(te.encode(`${c}.${b64(await S.sign("HMAC", await signer(env), te.encode(`${for_}.${c}`)))}`));
}
async function asked(env, for_, c) {
  try {
    const [r, until, sig] = new TextDecoder().decode(unb64(c)).split(".");
    return Number(until) > Date.now() && (await S.verify("HMAC", await signer(env), unb64(sig), te.encode(`${for_}.${r}.${until}`)));
  } catch { return false; }
}

// ---- passkeys (WebAuthn)

/** The two halves of a DER signature, as WebCrypto wants them. */
function plain(der) {
  const out = new Uint8Array(64);
  let at = 2;
  for (const end of [32, 64]) {
    if (der[at] !== 2) throw new Error("no signature");
    const len = der[at + 1], n = der.slice(at + 2, at + 2 + len), short = n.slice(Math.max(0, n.findIndex((b) => b)));
    if (short.length > 32) throw new Error("no signature");
    out.set(short, end - short.length);
    at += 2 + len;
  }
  return out;
}
const KINDS = { "-7": [{ name: "ECDSA", namedCurve: "P-256" }, { name: "ECDSA", hash: "SHA-256" }], "-257": [{ name: "RSASSA-PKCS1-v1_5", hash: "SHA-256" }, { name: "RSASSA-PKCS1-v1_5" }] };
const keyOf = (alg, spki) => S.importKey("spki", spki, KINDS[alg][0], false, ["verify"]);
/** What the browser says it signed, and for whom: its challenge, or null where any of it is not ours. */
async function meant(env, type, client, auth) {
  const c = JSON.parse(new TextDecoder().decode(client));
  // (present, and known by finger, face or PIN: the passkey is all there is)
  if (c.type !== type || !origins(env).includes(c.origin) || c.crossOrigin === true || auth.length < 37 || (auth[32] & 5) !== 5) return null;
  return same(auth.slice(0, 32), await sha(env.RP)) ? String(c.challenge) : null;
}
/** A new passkey as the page brings it. (No attestation is asked for: nobody vouches for the device, so its key is what the page says.) */
async function made(env, v, for_) {
  try {
    const client = unb64(v.client), auth = unb64(v.auth), key = unb64(v.key), alg = String(v.alg);
    const c = await meant(env, "webauthn.create", client, auth);
    if (!c || !KINDS[alg] || key.length > 1200 || !(auth[32] & 0x40) || !(await asked(env, for_, c))) return null;
    const id = auth.slice(55, 55 + new DataView(auth.buffer).getUint16(53));
    if (!id.length || b64(id) !== v.id) return null;
    await keyOf(alg, key);
    return { id: v.id, alg, key: b64(key), aaguid: [...auth.slice(37, 53)].map((x) => x.toString(16).padStart(2, "0")).join(""), lock: text(v.lock, 200, SEALED) ? v.lock : null, challenge: c };
  } catch { return null; }
}

// ---- the way in

/** The name of the account that a sign-in is for: the passkey carries it. */
const handle = (v) => { try { const a = new TextDecoder().decode(unb64(v.user)); return ID.test(a) ? a : null; } catch { return null; } };
const account = (env, a) => its(env, "ACCOUNT", a);
const door = (env, find) => its(env, "WORDS", find);
const enters = (url, a, r) => (r.no ? answer(r) : said({ ...r, token: undefined }, 200, keeps(url, `${a}.${r.token}`, SESSION / 1000)));

/** Whether somebody may make an account: everyone once `OPEN` is "yes", before that whoever has the word in the secret `INVITE` (without one, nobody). */
const welcome = async (env, v) => env.OPEN === "yes" || (!!env.INVITE && text(v.invite, 200) && same(await sha(v.invite), await sha(env.INVITE)));
const FULL = no(403, "New accounts are not open yet.", { full: true }), UNINVITED = no(403, "New accounts are not open yet. If you are invited, open your invitation's link first.", { full: true });

/** What a page asks that is not signed in. */
const STRANGER = {
  async ask(env, url, v) {
    if (!v.new) return said({ rp: env.RP, challenge: await challenge(env, "in") });
    if (!(await welcome(env, v))) return answer(UNINVITED);
    if (!(await gate(env).room())) return answer(FULL);
    const a = random(16);
    return said({ rp: env.RP, a, challenge: await challenge(env, a) });
  },
  async make(env, url, v, from) {
    if (!ID.test(v.a ?? "")) return answer(BAD);
    if (!(await welcome(env, v))) return answer(UNINVITED);
    const key = await made(env, v, v.a);
    if (!key) return answer(no(400, "This passkey could not be read. Try once more."));
    const full = await gate(env).enter(from);
    if (full) return answer(full);
    const r = await account(env, v.a).make(v.a, key);
    if (r.no) await gate(env).leave();
    return enters(url, v.a, r);
  },
  async open(env, url, v) {
    const a = handle(v);
    return a ? enters(url, a, await account(env, a).open(v)) : answer(BAD);
  },
  async words(env, url, v) {
    if (!ID.test(v.find ?? "") || !HASH.test(v.prove ?? "")) return answer(BAD);
    const a = await door(env, v.find).whose(), r = a && (await account(env, a).words(v.prove));
    return r && !r.no ? enters(url, a, r) : answer(no(404, "No account opens with these words."));
  },
};
/** What a page asks that is. */
const OWNER = ["all", "sure", "computer", "passkey", "unpasskey", "recovery", "unlink", "forget", "leave", "erase"];

/** The text of a request, or null as soon as it is too long: what it says of its length may be missing. */
async function read(req, most) {
  if (Number(req.headers.get("Content-Length") ?? 0) > most) return null;
  const parts = [];
  let n = 0;
  if (req.body) for (const r = req.body.getReader(); ; ) {
    const { done, value } = await r.read();
    if (done) break;
    if ((n += value.length) > most) { await r.cancel(); return null; }
    parts.push(value);
  }
  const all = new Uint8Array(n);
  let at = 0;
  for (const p of parts) { all.set(p, at); at += p.length; }
  return new TextDecoder().decode(all);
}

export default {
  async fetch(req, env) {
    const url = new URL(req.url);
    if (url.pathname === "/.well-known/webauthn") return said({ origins: origins(env) });
    // (the app was at the website's own address for a day: what a browser kept there goes, its links and computers find the way)
    if (/^\/you(\/|$)/.test(url.pathname)) { const to = origins(env)[0]; return new Response(null, { status: 302, headers: { Location: `${to}/`, "Cache-Control": "no-store", ...(url.origin === to ? {} : { "Clear-Site-Data": '"storage"', ...keeps(url, "", 0) }) } }); }
    if (!url.pathname.startsWith("/api/")) return env.SITE.fetch(req);
    const name = url.pathname.slice(5), from = who(req);
    try {
      if (name === "link") return await link(req, env, url, from);
      if (req.method !== "POST") return answer(no(405, "Nothing is here."));
      if (name === "sync") return await sync(req, env, url, from);
      if (!origins(env).includes(req.headers.get("Origin")) || !req.headers.get("Content-Type")?.startsWith("application/json")) return answer(no(403, "Only the web app may ask that."));
      if (!(await env.ASKS.limit({ key: from })).success || (name === "words" && !(await env.TRIES.limit({ key: from })).success)) return answer(no(429, "Too many tries. Wait a minute."));
      const t = await read(req, SMALL);
      let v = null;
      try { v = JSON.parse(t); } catch { /* said below */ }
      if (!v || typeof v !== "object") return answer(BAD);
      if (Object.hasOwn(STRANGER, name)) return await STRANGER[name](env, url, v, from);
      if (!OWNER.includes(name)) return answer(no(404, "Nothing is here."));
      const s = session(req, url);
      if (!s) return answer(OUT);
      const r = await account(env, s.a).asks(name, s.token, v);
      const out = r.no === 401 || (!r.no && (name === "leave" || name === "erase"));
      return r.no ? said({ why: r.why, sure: r.sure }, r.no, out ? keeps(url, "", 0) : {}) : said(r, 200, out ? keeps(url, "", 0) : {});
    } catch (e) {
      // (what went wrong is not said to strangers, and nothing is logged)
      if (env.LOUD) console.error(e);
      return answer(no(500, "The server could not do that. Try once more."));
    }
  },
};

/** A computer brings its records and gets the others'. */
async function sync(req, env, url, from) {
  const [a, c, at, sig] = (req.headers.get("X-Tazuna") ?? "").split(".");
  if (!ID.test(a) || !ID.test(c ?? "") || !/^\d{13}$/.test(at ?? "") || !sig) return answer(BAD);
  // (by its address first: a name is quickly invented)
  if (!(await env.ASKS.limit({ key: `sync ${from}` })).success || !(await env.SENDS.limit({ key: c })).success) return answer(no(429, "Too often."));
  // (its clock may be wrong: with the time here it asks once more)
  if (Math.abs(Date.now() - Number(at)) > 2 * MINUTE) return answer(no(401, "The clock is wrong.", { now: Date.now() }));
  const body = await read(req, LARGE);
  if (body === null) return answer(no(413, "Too much at once."));
  const r = await account(env, a).sync(c, Number(at), sig, url.host, body);
  return r.no ? answer(r) : said(r);
}

/** The two sides of a code: a computer that shows it, and a page that is signed in. */
async function link(req, env, url, from) {
  const start = url.searchParams.get("p") ?? "", as = url.searchParams.get("as");
  if (req.headers.get("Upgrade")?.toLowerCase() !== "websocket") return answer(no(426, "A WebSocket goes here."));
  if (!START.test(start) || !["computer", "page"].includes(as)) return answer(BAD);
  if (!(await env.LINKS.limit({ key: from })).success) return answer(no(429, "Too often."));
  if (as === "page") {
    const s = origins(env).includes(req.headers.get("Origin")) && session(req, url);
    if (!s || (await account(env, s.a).asks("here", s.token, {})).no) return answer(OUT);
  }
  return its(env, "LINK", start).fetch(req);
}

/** How many accounts there are, and the secret that signs challenges. One for all. */
export class Gate extends DurableObject {
  async secret() {
    let s = await this.ctx.storage.get("secret");
    if (!s) await this.ctx.storage.put("secret", (s = random(32)));
    return s;
  }
  async room() { return ((await this.ctx.storage.get("accounts")) ?? 0) < Number(this.env.ACCOUNTS); }
  /** One more, or why not. How many came from an address today is remembered here and never written down. */
  async enter(from) {
    if (!(await this.room())) return FULL;
    const today = Math.floor(Date.now() / DAY);
    if (this.day !== today) (this.day = today), (this.from = new Map());
    const n = this.from.get(from) ?? 0;
    if (n >= NEW) return no(429, "Too many new accounts from here today.");
    this.from.set(from, n + 1);
    await this.ctx.storage.put("accounts", ((await this.ctx.storage.get("accounts")) ?? 0) + 1);
    return null;
  }
  async leave() { await this.ctx.storage.put("accounts", Math.max(0, ((await this.ctx.storage.get("accounts")) ?? 0) - 1)); }
}

/** Which account a recovery key opens. */
export class Words extends DurableObject {
  async whose() { return (await this.ctx.storage.get("a")) ?? null; }
  async take(a) {
    if (await this.whose()) return false;
    await this.ctx.storage.put("a", a);
    return true;
  }
  async free() { await this.ctx.storage.deleteAll(); }
}

/** One account. Its database is made with it: a name nobody has leaves nothing here. */
export class Account extends DurableObject {
  rows(q, ...v) { return this.ctx.storage.sql.exec(q, ...v).toArray(); }
  one(q, ...v) { return this.rows(q, ...v)[0] ?? null; }
  there() { return (this.is ??= !!this.one("SELECT 1 FROM sqlite_master WHERE name = 'kept'")); }
  get(k) { return this.one("SELECT v FROM kept WHERE k = ?", k)?.v ?? null; }
  set(k, v) { if (v === null) this.rows("DELETE FROM kept WHERE k = ?", k); else this.rows("INSERT OR REPLACE INTO kept (k, v) VALUES (?, ?)", k, v); }
  next(by = 1) { const n = Number(this.get("n") ?? 0) + by; this.set("n", n); return n; }

  /** A challenge is used once: kept until it would be too old anyway. */
  once(c) {
    this.rows("DELETE FROM used WHERE until < ?", Date.now());
    if (this.one("SELECT 1 FROM used WHERE c = ?", c)) return false;
    this.rows("INSERT INTO used (c, until) VALUES (?, ?)", c, Date.now() + ASKED);
    return true;
  }
  async enter(by) {
    const token = random(32), now = Date.now();
    this.rows("DELETE FROM sessions WHERE until < ?", now);
    this.rows("DELETE FROM sessions WHERE hash IN (SELECT hash FROM sessions ORDER BY until DESC LIMIT -1 OFFSET ?)", SESSIONS - 1);
    this.rows("INSERT INTO sessions (hash, by, until, sure) VALUES (?, ?, ?, ?)", b64(await sha(token)), by, now + SESSION, now + SURE);
    return token;
  }
  add(k) { this.rows("INSERT INTO passkeys (id, alg, key, aaguid, lock, made, used) VALUES (?, ?, ?, ?, ?, ?, ?)", k.id, k.alg, k.key, k.aaguid, k.lock, Date.now(), Date.now()); }

  async make(a, key) {
    if (this.there()) return no(409, "This account is there already.");
    for (const t of ["kept (k TEXT PRIMARY KEY, v) WITHOUT ROWID", "used (c TEXT PRIMARY KEY, until INTEGER) WITHOUT ROWID",
      "passkeys (id TEXT PRIMARY KEY, alg TEXT, key TEXT, aaguid TEXT, lock TEXT, made INTEGER, used INTEGER)",
      "sessions (hash TEXT PRIMARY KEY, by TEXT, until INTEGER, sure INTEGER) WITHOUT ROWID",
      "computers (id TEXT PRIMARY KEY, key TEXT, about TEXT, made INTEGER, seen INTEGER, at INTEGER, gone INTEGER)",
      "records (computer TEXT, id TEXT, n INTEGER, box TEXT, PRIMARY KEY (computer, id)) WITHOUT ROWID"]) this.rows(`CREATE TABLE ${t}`);
    this.rows("CREATE INDEX by_n ON records (n)");
    this.is = true;
    this.set("a", a);
    this.set("made", Date.now());
    this.once(key.challenge);
    this.add(key);
    await this.ctx.storage.setAlarm(Date.now() + EMPTY);
    return { token: await this.enter(key.id), a };
  }
  /** One that never linked a computer goes again: whoever makes them for nothing takes nobody's place for long. */
  async alarm() { if (this.there() && !this.get("used")) await this.end(); }
  async end() {
    const find = this.get("find");
    await this.ctx.storage.deleteAlarm();
    await this.ctx.storage.deleteAll();
    this.is = false;
    if (find) await door(this.env, find).free();
    await gate(this.env).leave();
  }
  /** The records after `since` that fit into one answer, and whether there are more. */
  after(since, but = "") {
    const got = [];
    let size = 0, more = false;
    for (const r of this.ctx.storage.sql.exec("SELECT id, computer, n, box FROM records WHERE n > ? AND computer != ? ORDER BY n", since, but)) {
      if (got.length === GOTS || (got.length && size + r.box.length > ANSWER)) { more = true; break; }
      got.push(r);
      size += r.box.length;
    }
    // (all of it: next time from the newest there is, whoever's that was)
    return { n: more ? got.at(-1).n : Number(this.get("n") ?? 0), more, all: got.map((r) => [r.id, r.computer, r.box]) };
  }

  /** A passkey's word that it is here: which one, or null. */
  async fits(v) {
    if (!this.there() || !text(v.id, 1400, SEALED)) return null;
    const k = this.one("SELECT * FROM passkeys WHERE id = ?", v.id);
    if (!k) return null;
    try {
      const client = unb64(v.client), auth = unb64(v.auth), c = await meant(this.env, "webauthn.get", client, auth);
      if (!c || !(await asked(this.env, "in", c))) return null;
      const all = new Uint8Array(auth.length + 32);
      all.set(auth);
      all.set(await sha(client), auth.length);
      const sig = unb64(v.sig);
      if (!(await S.verify(KINDS[k.alg][1], await keyOf(k.alg, unb64(k.key)), k.alg === "-7" ? plain(sig) : sig, all)) || !this.once(c)) return null;
      this.rows("UPDATE passkeys SET used = ? WHERE id = ?", Date.now(), k.id);
      return k;
    } catch { return null; }
  }
  async open(v) {
    const k = await this.fits(v);
    return k ? { token: await this.enter(k.id), a: this.get("a"), lock: k.lock } : no(404, "This passkey opens no account here. It may be of one that was deleted.");
  }
  async words(prove) {
    if (!this.there() || !this.get("proof") || !same(this.get("proof"), b64(await sha(prove)))) return no(404, "");
    return { token: await this.enter("words"), a: this.get("a"), lock: this.get("lock") };
  }

  /** What the page of somebody signed in asks. */
  async asks(name, token, v) {
    const hash = b64(await sha(token)), s = this.there() ? this.one("SELECT * FROM sessions WHERE hash = ? AND until > ?", hash, Date.now()) : null;
    if (!s) return OUT;
    const sure = s.sure > Date.now();
    if (["computer", "passkey", "unpasskey", "recovery", "erase"].includes(name) && !sure) return no(403, "Your passkey once more, please.", { sure: true });
    switch (name) {
      case "here": return {};
      case "all": {
        const got = this.after(Number(v.since) || 0);
        return { now: Date.now(), a: this.get("a"), made: this.get("made"), n: got.n, more: got.more, records: got.all, computers: this.computers(),
          passkeys: this.rows("SELECT id, aaguid, made, used, lock IS NOT NULL AS opens FROM passkeys ORDER BY made"), by: s.by, words: this.get("words"), until: s.until };
      }
      case "sure": {
        const k = await this.fits(v);
        if (!k) return no(403, "That passkey is not one of this account's.");
        this.rows("UPDATE sessions SET sure = ? WHERE hash = ?", Date.now() + SURE, hash);
        return { lock: k.lock };
      }
      case "computer": {
        if (!text(v.key, 90, SEALED)) return BAD;
        try { await S.importKey("raw", unb64(v.key), KINDS["-7"][0], false, ["verify"]); } catch { return BAD; }
        if (this.one("SELECT COUNT(*) AS n FROM computers").n >= COMPUTERS) return no(409, `An account holds ${COMPUTERS} computers. Delete the numbers of one you no longer have.`);
        const id = random(16);
        this.rows("INSERT INTO computers (id, key, made, at) VALUES (?, ?, ?, 0)", id, v.key, Date.now());
        this.set("used", 1);
        return { id };
      }
      case "passkey": {
        const k = await made(this.env, v, "in");
        if (!k || !this.once(k.challenge)) return no(400, "This passkey could not be read. Try once more.");
        if (this.one("SELECT 1 FROM passkeys WHERE id = ?", k.id)) return no(409, "This passkey is there already.");
        if (this.one("SELECT COUNT(*) AS n FROM passkeys").n >= PASSKEYS) return no(409, `An account holds ${PASSKEYS} passkeys.`);
        this.add(k);
        return {};
      }
      case "unpasskey": {
        if (this.one("SELECT COUNT(*) AS n FROM passkeys").n < 2) return no(409, "This is your only passkey. Add another one first.");
        this.rows("DELETE FROM passkeys WHERE id = ?", String(v.id));
        // whoever came in with it is out, but for the page that asks
        this.rows("DELETE FROM sessions WHERE by = ? AND hash != ?", String(v.id), hash);
        return {};
      }
      case "recovery": {
        if (!ID.test(v.find ?? "") || !HASH.test(v.prove ?? "") || !text(v.lock, 200, SEALED)) return BAD;
        if (!(await door(this.env, v.find).take(this.get("a")))) return no(409, "These words are taken. Make others.");
        const old = this.get("find");
        const proof = b64(await sha(v.prove));
        this.ctx.storage.transactionSync(() => { this.set("find", v.find); this.set("proof", proof); this.set("lock", v.lock); this.set("words", Date.now()); });
        if (old) await door(this.env, old).free();
        // (whoever came in with the old words)
        this.rows("DELETE FROM sessions WHERE by = 'words' AND hash != ?", hash);
        return {};
      }
      case "unlink": this.rows("UPDATE computers SET gone = ? WHERE id = ? AND gone IS NULL", Date.now(), String(v.id)); return {};
      case "forget": {
        if (!this.one("SELECT 1 FROM computers WHERE id = ? AND gone IS NOT NULL", String(v.id))) return no(409, "Unlink it first.");
        this.ctx.storage.transactionSync(() => { this.rows("DELETE FROM records WHERE computer = ?", v.id); this.rows("DELETE FROM computers WHERE id = ?", v.id); const left = this.one("SELECT COUNT(*) AS n, COALESCE(SUM(LENGTH(box)), 0) AS size FROM records"); this.set("holds", `${left.n} ${left.size}`); });
        return {};
      }
      case "leave": this.rows("DELETE FROM sessions WHERE hash = ?", hash); return {};
      case "erase": await this.end(); return {};
    }
    return BAD;
  }
  computers() { return this.rows("SELECT id, about, made, seen, gone FROM computers ORDER BY made"); }

  async sync(c, at, sig, host, body) {
    const gone = no(410, "This computer is not linked any more."), pc = this.there() ? this.one("SELECT * FROM computers WHERE id = ?", c) : null;
    if (!pc) return gone;
    let fits = false;
    try {
      const key = await S.importKey("raw", unb64(pc.key), KINDS["-7"][0], false, ["verify"]);
      fits = await S.verify(KINDS["-7"][1], key, unb64(sig), te.encode(`sync\n${host}\n${this.get("a")}\n${c}\n${at}\n${b64(await sha(body))}`));
    } catch { /* it does not */ }
    if (!fits) return no(403, "That is not this computer's signature.");
    if (pc.gone) return gone;
    // (read again: meanwhile another request of it may have come in, or it was unlinked)
    const now = this.one("SELECT at, gone FROM computers WHERE id = ?", c), last = now?.at;
    if (!now || now.gone) return gone;
    if (at <= last) return no(401, "The clock is wrong.", { now: Math.max(Date.now(), last + 1) });
    let v;
    try { v = JSON.parse(body); } catch { return BAD; }
    const put = v?.put ?? [];
    if (!Array.isArray(put) || put.length > PUTS || !put.every((p) => Array.isArray(p) && ID.test(p[0]) && text(p[1], BOX, SEALED)) || !(v.about === undefined || text(v.about, 2000, SEALED))) return BAD;
    if (v.leave === true) { this.rows("UPDATE computers SET gone = ?, at = ? WHERE id = ?", Date.now(), at, c); return {}; }
    const two = (k) => String(this.get(k) ?? "0 0").split(" ").map(Number), [day, wrote] = two("wrote"), today = Math.floor(Date.now() / DAY), all = (day === today ? wrote : 0) + put.length;
    if (put.length && all > WRITES) return no(429, "That is all for today. The rest goes tomorrow.");
    let full = false;
    try {
      this.ctx.storage.transactionSync(() => {
        if (put.length) {
          // (how much there is, is kept: to add it up would read every record each time)
          let n = this.next(put.length) - put.length, [rows, size] = two("holds");
          for (const [id, box] of put) {
            const old = this.one("SELECT LENGTH(box) AS n FROM records WHERE computer = ? AND id = ?", c, id);
            if (!old) rows++;
            size += box.length - (old?.n ?? 0);
            this.rows("INSERT OR REPLACE INTO records (computer, id, n, box) VALUES (?, ?, ?, ?)", c, id, ++n, box);
          }
          if ((full = rows > RECORDS || size > ALL)) throw new Error("full");
          this.set("holds", `${rows} ${size}`);
          this.set("wrote", `${today} ${all}`);
        }
        this.rows("UPDATE computers SET at = ?, seen = ?, about = COALESCE(?, about) WHERE id = ?", at, Date.now(), v.about ?? null, c);
      });
    } catch (e) { if (!full) throw e; return no(409, "This account is full. Delete the numbers of a computer you no longer have."); }
    const got = this.after(Number(v.since) || 0, c);
    return { n: got.n, more: got.more, got: got.all, computers: this.computers() };
  }
}

/** The beginning of a code that a computer shows: hands on what that computer and one page say, until it is used or old. */
export class Link extends DurableObject {
  constructor(ctx, env) {
    super(ctx, env);
    ctx.setWebSocketAutoResponse(new WebSocketRequestResponsePair("ping", "pong"));
  }
  side(as) { return this.ctx.getWebSockets(as).find((w) => w.readyState === WebSocket.OPEN) ?? null; }
  async fetch(req) {
    const as = new URL(req.url).searchParams.get("as");
    if (as === "computer" ? this.side("computer") : !this.side("computer")) return answer(as === "computer" ? no(409, "Another computer shows a code like this.") : no(404, "No computer shows this code."));
    // (a page that says nothing makes room for the next)
    const old = as === "page" && this.side("page");
    if (old) { const at = old.deserializeAttachment(); if (Date.now() - at.at < (at.said ? 3 * MINUTE : 20_000)) return answer(no(409, "This code is open on another page.")); old.close(4001, "replaced"); }
    const [theirs, ours] = Object.values(new WebSocketPair());
    this.ctx.acceptWebSocket(ours, [as]);
    ours.serializeAttachment({ as, at: Date.now(), said: 0 });
    // (its user hears it before a browser opens: who has no account cannot make one yet)
    if (as === "computer" && this.env.OPEN !== "yes") tell(ours, '{"t":"closed"}');
    if (as === "computer") await this.ctx.storage.setAlarm(Date.now() + GOOD + MINUTE);
    return new Response(null, { status: 101, webSocket: theirs });
  }
  webSocketMessage(ws, m) {
    const at = ws.deserializeAttachment();
    if ((typeof m === "string" ? m.length : m.byteLength) > LONGEST || at.said >= WORDS) return ws.close(1008, "too much");
    ws.serializeAttachment({ ...at, said: at.said + 1 });
    const other = this.side(at.as === "page" ? "computer" : "page");
    if (other) tell(other, m);
  }
  webSocketClose(ws) { this.left(ws); }
  webSocketError(ws) { this.left(ws); }
  left(ws) {
    const { as } = ws.deserializeAttachment(), still = this.ctx.getWebSockets(as).some((w) => w !== ws && w.readyState === WebSocket.OPEN);
    if (still) return;
    if (as === "page") { const c = this.side("computer"); if (c) tell(c, '{"t":"left"}'); } else for (const p of this.ctx.getWebSockets("page")) p.close(1000, "left");
  }
  async alarm() { for (const w of this.ctx.getWebSockets()) w.close(1000, "old"); }
}
/** (one that closed a moment ago throws) */
function tell(ws, m) { try { ws.send(m); } catch { /* its close comes, or came */ } }
