// What the accounts let strangers do (accounts/worker.js), on a stand-in runtime with a clock of its own and passkeys made
// here: in a moment, for nothing. End to end, with a browser, the real server and two real tazunas: ../desktop/review/sync.mjs.
//
//     node bench/sync_units.mjs       (Node 24: its own SQLite)
import fs from "node:fs";
import { timingSafeEqual, webcrypto } from "node:crypto";
import { DatabaseSync } from "node:sqlite";

let now = 1_800_000_000_000, wrong = 0, right = 0;
Date.now = () => now;
const MINUTE = 60_000, DAY = 86_400_000;
const ok = (what, good, said = "") => { if (good) right++; else wrong++; if (!good || process.env.ALL) console.log(`${good ? "ok   " : "WRONG"} ${what}${good ? "" : `   ${JSON.stringify(said)}`}`); };

// ---- the runtime
class Socket {
  readyState = 1; sent = []; closed = 0;
  serializeAttachment(a) { this.a = structuredClone(a); }
  deserializeAttachment() { return structuredClone(this.a); }
  send(m) { this.sent.push(m); }
  close(c) { this.readyState = 3; this.closed = c; }
}
globalThis.WebSocket = { OPEN: 1 };
globalThis.WebSocketPair = class { 0 = new Socket(); 1 = new Socket(); };
globalThis.WebSocketRequestResponsePair = class {};
const Plain = globalThis.Response;
globalThis.Response = class extends Plain { constructor(b, i) { super(b, i?.status === 101 ? { status: 200 } : i); if (i?.status === 101) Object.defineProperty(this, "status", { value: 101 }); } };
Object.getPrototypeOf(webcrypto.subtle).timingSafeEqual = (a, b) => timingSafeEqual(a, b);
const code = fs.readFileSync(new URL("../accounts/worker.js", import.meta.url), "utf8").replace(/^import \{ DurableObject \}.*$/m, "class DurableObject { constructor(ctx, env) { this.ctx = ctx; this.env = env; } }");
const W = await import(`data:text/javascript,${encodeURIComponent(code)}`);
const state = () => {
  let db = null, m = new Map(); const socks = [], sql = () => (db ??= new DatabaseSync(":memory:"));
  return { storage: { get: async (k) => m.get(k), put: async (k, v) => void m.set(k, v), deleteAll: async () => { m = new Map(); db = null; }, setAlarm: async () => {}, deleteAlarm: async () => {}, sql: { exec: (q, ...v) => { const got = sql().prepare(q).all(...v).map((r) => ({ ...r })); return { toArray: () => got, [Symbol.iterator]: () => got[Symbol.iterator]() }; } },
    transactionSync: (f) => { sql().exec("BEGIN"); try { const r = f(); db.exec("COMMIT"); return r; } catch (e) { db.exec("ROLLBACK"); throw e; } } }, has: () => db,
    setWebSocketAutoResponse() {}, acceptWebSocket: (w, tags) => socks.push([w, tags]), getWebSockets: (tag) => socks.filter(([w, t]) => w.readyState !== 3 && (!tag || t.includes(tag))).map(([w]) => w) };
};
const limits = new Map(), limit = (most) => ({ limit: async ({ key }) => { const k = `${most} ${key} ${Math.floor(now / MINUTE)}`, n = (limits.get(k) ?? 0) + 1; limits.set(k, n); return { success: n <= most }; } });
const all = {}, env = { RP: "tazuna.example", ORIGINS: "https://tazuna.example, https://other.example", ACCOUNTS: "3", OPEN: "yes", WHERE: "eu", ASKS: limit(120), TRIES: limit(5), LINKS: limit(20), SENDS: limit(30), SITE: { fetch: async () => new Plain("a page") } };
for (const [name, Kind] of [["GATE", W.Gate], ["ACCOUNT", W.Account], ["WORDS", W.Words], ["LINK", W.Link]]) { const m = (all[name] = new Map()); const eu = { idFromName: (n) => n, get: (n) => { if (!m.has(n)) m.set(n, new Kind(state(), env)); return m.get(n); } }; env[name] = { jurisdiction: (j) => { if (j !== "eu") throw new Error(j); return eu; } }; }

// ---- who asks
const b64 = (b) => Buffer.from(b).toString("base64url"), rnd = (n) => webcrypto.getRandomValues(new Uint8Array(n)), sha = async (x) => new Uint8Array(await webcrypto.subtle.digest("SHA-256", typeof x === "string" ? Buffer.from(x) : x));
const HOME = "https://tazuna.example";
let ip = 1;
/** A page: its cookie, and who it is on the network. */
function page(more = {}) {
  const p = { cookie: "", ip: `10.0.0.${ip++}`, ask: async (name, v = {}, head = {}, raw) => {
    const r = await W.default.fetch(new Request(`${HOME}/api/${name}`, { method: "POST", headers: { Origin: HOME, "Content-Type": "application/json", "CF-Connecting-IP": p.ip, Cookie: p.cookie, ...more, ...head }, body: raw ?? JSON.stringify(v) }), env), set = r.headers.get("Set-Cookie");
    if (set) { p.set = set; p.cookie = /Max-Age=0/.test(set) ? "" : set.split(";")[0]; }
    return { status: r.status, ...(await r.json()) };
  } };
  return p;
}
/** A device that keeps a passkey, and lies where it is told to. */
async function device(alg = -7) {
  const kind = alg === -7 ? { name: "ECDSA", namedCurve: "P-256" } : { name: "RSASSA-PKCS1-v1_5", modulusLength: 2048, publicExponent: new Uint8Array([1, 0, 1]), hash: "SHA-256" };
  const k = await webcrypto.subtle.generateKey(kind, true, ["sign", "verify"]), id = rnd(20), d = { id: b64(id), user: "" };
  const client = (type, challenge, o) => Buffer.from(JSON.stringify({ type, challenge, origin: HOME, crossOrigin: false, ...o.client }));
  const auth = async (flags, o, rest = []) => Buffer.concat([await sha(o.rp ?? env.RP), Buffer.from([o.flags ?? flags, 0, 0, 0, 0]), ...rest]);
  d.make = async (a, challenge, o = {}) => { d.user = b64(Buffer.from(a)); const len = Buffer.alloc(2); len.writeUInt16BE(id.length);
    return { a, id: d.id, client: b64(client(o.type ?? "webauthn.create", challenge, o)), auth: b64(await auth(0x45, o, [Buffer.alloc(16, 7), len, id, Buffer.from([0xa0])])), key: b64(await webcrypto.subtle.exportKey("spki", k.publicKey)), alg, lock: "lock" }; };
  d.show = async (challenge, o = {}) => {
    const c = client(o.type ?? "webauthn.get", challenge, o), a = await auth(5, o), over = Buffer.concat([a, await sha(c)]);
    let sig = Buffer.from(await webcrypto.subtle.sign(alg === -7 ? { name: "ECDSA", hash: "SHA-256" } : "RSASSA-PKCS1-v1_5", o.key ?? k.privateKey, over));
    if (alg === -7) { const int = (n) => { let i = 0; while (i < 31 && !n[i]) i++; n = n.subarray(i); if (n[0] & 0x80) n = Buffer.concat([Buffer.from([0]), n]); return Buffer.concat([Buffer.from([2, n.length]), n]); }, body = Buffer.concat([int(sig.subarray(0, 32)), int(sig.subarray(32))]); sig = Buffer.concat([Buffer.from([0x30, body.length]), body]); }
    return { id: d.id, user: d.user, client: b64(c), auth: b64(o.auth ?? a), sig: b64(sig), ...o.v };
  };
  return d;
}
const signUp = async (p = page(), alg = -7) => { const d = await device(alg), { a, challenge } = await p.ask("ask", { new: true }), r = await p.ask("make", await d.make(a, challenge)); return { p, d, a, r }; };
const signIn = async (d, o, p = page()) => { const { challenge } = await p.ask("ask"); return { p, r: await p.ask("open", await d.show(challenge, o)) }; };
/** A computer with a key of its own, that sends. */
async function computer(p) {
  const k = await webcrypto.subtle.generateKey({ name: "ECDSA", namedCurve: "P-256" }, true, ["sign"]), r = await p.ask("computer", { key: b64(await webcrypto.subtle.exportKey("raw", k.publicKey)) }), { a } = await p.ask("all"), c = { id: r.id, last: 0, a };
  c.send = async (v, o = {}) => {
    const at = o.at ?? Math.max(now, c.last + 1), body = o.raw ?? JSON.stringify(v), sig = o.sig ?? b64(await webcrypto.subtle.sign({ name: "ECDSA", hash: "SHA-256" }, k.privateKey, Buffer.from(`sync\n${o.host ?? "tazuna.example"}\n${a}\n${c.id}\n${at}\n${b64(await sha(o.signed ?? body))}`)));
    c.last = at; c.sig = sig;
    const q = await W.default.fetch(new Request(`${HOME}/api/sync`, { method: "POST", headers: { "X-Tazuna": `${o.a ?? a}.${o.id ?? c.id}.${at}.${sig}` }, body }), env);
    return { status: q.status, ...(await q.json()) };
  };
  return c;
}
const name = () => b64(rnd(16)), is = (r, s) => r.status === s;

// ---- an account
{
  const { p, d, a, r } = await signUp();
  ok("an account is made", is(r, 200) && r.a === a && !("token" in r), r);
  ok("its cookie is for our own pages, over TLS, and no script's", /^__Host-tazuna=/.test(p.set) && ["HttpOnly", "Secure", "SameSite=Strict", "Path=/"].every((x) => p.set.includes(x)) && !/Domain/.test(p.set), p.set);
  ok("its page is there", is(await p.ask("all"), 200));
  const s = await signIn(d); ok("the passkey opens it again", is(s.r, 200) && s.r.lock === "lock", s.r);
  ok("a session is no other's", is(await page().ask("all", {}, { Cookie: `__Host-tazuna=${a}.${b64(rnd(32))}` }), 401));
  for (const [what, o] of [["another website", { client: { origin: "https://tazuna.example.evil.test" } }], ["a frame of another website", { client: { crossOrigin: true } }], ["another address", { rp: "evil.test" }], ["one who was not checked", { flags: 1 }], ["one who was not there", { flags: 4 }], ["a passkey being made", { type: "webauthn.create" }],
    ["somebody else's key", { key: (await webcrypto.subtle.generateKey({ name: "ECDSA", namedCurve: "P-256" }, true, ["sign"])).privateKey }], ["a passkey nobody has", { v: { id: name() } }], ["other words than were signed", { auth: Buffer.concat([await sha(env.RP), Buffer.from([0x1d, 0, 0, 0, 1])]) }], ["no signature", { v: { sig: "" } }], ["another account", { v: { user: b64(Buffer.from(name())) } }]]) {
    const r = (await signIn(d, o)).r; ok(`not signed in: ${what}`, is(r, 404), r);
  }
  const q = page(), { challenge } = await q.ask("ask"), v = await d.show(challenge);
  ok("a passkey's answer opens it", is(await q.ask("open", v), 200)); ok("and is good once", is(await page().ask("open", v), 404));
  const late = await q.ask("ask"), w = await d.show(late.challenge); now += 5 * MINUTE + 1; ok("a challenge is good for five minutes", is(await q.ask("open", w), 404));
  ok("one that was not given here is none", is(await q.ask("open", await d.show(b64(Buffer.from(`${name()}.${now + MINUTE}.${b64(rnd(32))}`)))), 404));
  const n = await q.ask("ask", { new: true }), e = await device();
  ok("a new account's challenge is for that account alone", is(await q.ask("make", await e.make(name(), n.challenge)), 400));
  ok("and does not sign in", is(await q.ask("open", await d.show(n.challenge)), 404));
  ok("nobody makes an account that is there", is(await q.ask("make", { ...(await e.make(a, n.challenge)) }), 400));
  ok("a name nobody has leaves nothing", is((await signIn({ show: async (c) => ({ ...(await d.show(c)), user: b64(Buffer.from("A".repeat(22))) }) })).r, 404) && !all.ACCOUNT.get("A".repeat(22)).ctx.has()?.prepare("SELECT COUNT(*) AS n FROM sqlite_master").get().n);
  // who may ask at all
  for (const [what, h] of [["another website", { Origin: "https://evil.test" }], ["no website", { Origin: "" }], ["a form", { "Content-Type": "text/plain" }]]) ok(`${what} may not ask`, is(await p.ask("all", {}, h), 403));
  ok("the second address may", is(await p.ask("all", {}, { Origin: "https://other.example" }), 200));
  ok("too much at once is not read", is(await p.ask("all", {}, {}, JSON.stringify({ x: "x".repeat(70_000) })), 400)); ok("nor what is no JSON", is(await p.ask("all", {}, {}, "{"), 400));
  ok("what is not there", is(await p.ask("here"), 404) && is(await p.ask("constructor"), 404) && is(await p.ask("__proto__"), 404) && is(await p.ask("sync"), 400));
  ok("only a POST", (await W.default.fetch(new Request(`${HOME}/api/all`), env)).status === 405);
  // what needs the passkey now
  now += 6 * MINUTE;
  for (const x of ["computer", "passkey", "unpasskey", "recovery", "erase"]) { const r = await p.ask(x, {}); ok(`${x} wants the passkey once more`, is(r, 403) && r.sure, r); }
  const other = await signUp(), c2 = await p.ask("ask"); ok("somebody else's is not it", is(await p.ask("sure", await other.d.show(c2.challenge)), 403));
  const c3 = await p.ask("ask"); ok("its own is", is(await p.ask("sure", await d.show(c3.challenge)), 200)); ok("for five minutes", is(await p.ask("recovery", {}), 400));
  // the recovery key
  const words = { find: name(), prove: b64(rnd(32)), lock: "w" };
  ok("a recovery key is kept", is(await p.ask("recovery", words), 200)); ok("another account cannot take its place", is(await other.p.ask("recovery", { ...words, prove: b64(rnd(32)) }), 409));
  const byWords = page(), g = await byWords.ask("words", words); ok("it opens the account", is(g, 200) && g.lock === "w" && g.a === a, g);
  ok("a wrong one does not, nor says why", is(await page().ask("words", { ...words, prove: b64(rnd(32)) }), 404) && is(await page().ask("words", { ...words, find: name() }), 404));
  const guess = page(); for (let i = 0; i < 5; i++) await guess.ask("words", { find: name(), prove: b64(rnd(32)) }); ok("five tries a minute", is(await guess.ask("words", words), 429));
  const again = { find: name(), prove: b64(rnd(32)), lock: "w2" }; await p.ask("recovery", again);
  ok("a new one ends the old, and who came in with it", is(await page().ask("words", words), 404) && is(await byWords.ask("all"), 401) && is(await page().ask("words", again), 200));
  // passkeys
  ok("the only passkey stays", is(await p.ask("unpasskey", { id: d.id }), 409));
  const rsa = await device(-257), c4 = await p.ask("ask"); ok("a second one, of Windows' kind", is(await p.ask("passkey", await rsa.make(a, c4.challenge)), 200));
  const c5 = await p.ask("ask", { new: true }); ok("not with a challenge for a new account", is(await p.ask("passkey", await (await device()).make(a, c5.challenge)), 400));
  const two = await signIn(rsa); ok("it opens the account", is(two.r, 200), two.r);
  await p.ask("unpasskey", { id: rsa.id }); ok("taken off, it opens nothing, and who came in with it is out", is(await two.p.ask("all"), 401) && is((await signIn(rsa)).r, 404));
  // leaving
  const out = await signIn(d); await out.p.ask("all"); const was = out.p.cookie; await out.p.ask("leave"); ok("signed out is out", out.p.cookie === "" && is(await out.p.ask("all", {}, { Cookie: was }), 401));
  const old = await signIn(d); now += 30 * DAY + 1; ok("a session ends after thirty days", is(await old.p.ask("all"), 401));
  const back = await signIn(d, {}, p); ok("(and starts again)", is(back.r, 200));
  // how many there may be
  const third = await signUp(); ok("as many accounts as there may be", is(third.r, 200)); ok("and no more", is(await page().ask("ask", { new: true }), 403));
  ok("erased is erased", is(await p.ask("erase"), 200) && p.cookie === "" && !all.ACCOUNT.get(a).ctx.has() && is((await signIn(d)).r, 404) && is(await page().ask("words", again), 404));
  ok("which makes room for one", is((await signUp()).r, 200) && is(await page().ask("ask", { new: true }), 403));
  env.ACCOUNTS = "1000";
}
// ---- who may make one, before it is open to everyone
{
  const tries = async (invite, p = page()) => { const d = await device(), { a, challenge, why } = await p.ask("ask", { new: true, invite }); return a ? p.ask("make", { ...(await d.make(a, challenge)), invite }) : { status: 403, why }; };
  env.OPEN = ""; ok("nobody, where no invitation is set", is(await tries(), 403) && is(await tries("undefined"), 403) && is(await tries(""), 403));
  env.INVITE = "a long word"; ok("not without it, nor with another", is(await tries(), 403) && is(await tries("a long wore"), 403) && is(await tries({}), 403) && is(await tries(["a long word"]), 403)); ok("with it", is(await tries("a long word"), 200));
  const p = page(), d = await device(), { a, challenge } = await p.ask("ask", { new: true, invite: env.INVITE }); ok("asked for with it, it is not made without", is(await p.ask("make", await d.make(a, challenge)), 403));
  env.OPEN = "yes"; delete env.INVITE; const one = page(); let n = 0; while (n < 20 && is(await tries(undefined, one), 200)) n++; ok("ten new ones a day from one address", n === 10 && is(await tries(undefined, one), 429), n); now += DAY; ok("and again the next day", is(await tries(undefined, one), 200));
  const count = () => all.GATE.get("gate").ctx.storage.get("accounts"), had = await count(), idle = await signUp(), used = await signUp(); await computer(used.p); const objects = [idle, used].map((x) => all.ACCOUNT.get(x.a)); for (const o of objects) await o.alarm();
  ok("one that never linked a computer goes again", !objects[0].ctx.has() && is(await idle.p.ask("all"), 401) && (await count()) === had + 1); ok("one that did stays", is(await used.p.ask("all"), 200)); await objects[0].alarm(); ok("(and is counted off once)", (await count()) === had + 1);
}
// ---- its computers
{
  const { p } = await signUp(), other = await signUp(), x = await computer(p), y = await computer(p), z = await computer(other.p), id = name();
  let r = await x.send({ since: 0, put: [[id, "box1"]], about: "me" }); ok("a computer sends", is(r, 200) && r.got.length === 0 && r.computers.length === 2, r);
  r = await y.send({ since: 0, put: [] }); ok("another gets it", is(r, 200) && r.got.length === 1 && r.got[0][0] === id && r.got[0][1] === x.id && r.got[0][2] === "box1", r);
  ok("once", (await y.send({ since: r.n, put: [] })).got.length === 0); await x.send({ since: 0, put: [[id, "box2"]] }); r = await y.send({ since: r.n, put: [] }); ok("and again when it changed", r.got.length === 1 && r.got[0][2] === "box2", r);
  r = await p.ask("all"); ok("the page has it too", r.records.length === 1 && r.records[0][2] === "box2" && r.computers[0].about === "me", r);
  ok("another account sees none of it", (await z.send({ since: 0, put: [] })).got.length === 0 && (await other.p.ask("all")).records.length === 0);
  for (const [what, v, o, s] of [["a changed text", { put: [[id, "evil"]] }, { signed: "{}" }, 403], ["one signed for another server", { put: [] }, { host: "evil.test" }, 403], ["another computer's name", { put: [] }, { id: y.id }, 403], ["another account's name", { put: [] }, { a: z.a }, 410], ["a name nobody has", { put: [] }, { id: name() }, 410], ["no signature", { put: [] }, { sig: "AA" }, 403],
    ["too many", { put: Array.from({ length: 201 }, () => [name(), "x"]) }, {}, 400], ["a large one", { put: [[name(), "x".repeat(32_001)]] }, {}, 400], ["a strange name", { put: [["../x", "x"]] }, {}, 400], ["what is not sealed", { put: [[name(), "{\"a\": 1}"]] }, {}, 400], ["no list", { put: 5 }, {}, 400]])
    { const r = await x.send(v, o); ok(`not taken: ${what}`, is(r, s), r); }
  await y.send({ put: [["B".repeat(22), "its"]] }); now += MINUTE; ok("nothing of all that is kept", (await p.ask("all")).records.map((r) => r[2]).sort().join() === "box2,its");
  { const q = await signUp(), a = await computer(q.p), b = await computer(q.p), same = name(); await a.send({ put: [[same, "a"]] }); await b.send({ put: [[same, "b"]] }); const r = (await q.p.ask("all")).records; ok("one computer's record never stands in another's place", r.length === 2 && r.every(([, c, box]) => box === (c === a.id ? "a" : "b")), r); }
  await x.send({ put: [] }); const at = x.last; r = await x.send({ put: [] }, { at }); ok("the same moment twice is refused, with the clock's time", is(r, 401) && r.now > at, r);
  r = await x.send({ put: [] }, { at: now - 3 * MINUTE }); ok("a wrong clock hears the right one", is(r, 401) && r.now === now, r); x.last = now;
  ok("two million letters are too much", is(await x.send({}, { raw: "x".repeat((2 << 20) + 1) }), 413));
  { // (one that does not say how long it is, and never ends)
    let given = 0; const body = new ReadableStream({ pull(c) { given += 65536; c.enqueue(new Uint8Array(65536)); } }), r = await W.default.fetch(new Request(`${HOME}/api/sync`, { method: "POST", duplex: "half", headers: { "X-Tazuna": `${x.a}.${x.id}.${now}.AA` }, body }), env); ok("an endless one is not read to its end", r.status === 413 && given < 3 << 20, given); }
  ok("numbers stay until it is unlinked", is(await p.ask("forget", { id: x.id }), 409));
  ok("nobody unlinks another account's", is(await other.p.ask("unlink", { id: x.id }), 200) && is(await x.send({ put: [] }), 200));
  await p.ask("unlink", { id: x.id }); ok("unlinked it sends nothing more", is(await x.send({ put: [[name(), "late"]] }), 410) && (await p.ask("all")).records.length === 2);
  await p.ask("forget", { id: x.id }); r = await y.send({ since: 0, put: [] }); ok("forgotten it is gone from everywhere", r.computers.length === 1 && r.got.length === 0 && (await p.ask("all")).records.length === 1, r);
  ok("a computer unlinks itself", is(await y.send({ leave: true }), 200) && is(await y.send({ put: [] }), 410) && !!(await p.ask("all")).computers[0].gone);
  const w = await computer(p); now += MINUTE; for (let i = 0; i < 6; i++) await w.send({ put: Array.from({ length: 200 }, () => [name(), "x"]) }); r = await p.ask("all", { since: 0 }); const rest = await p.ask("all", { since: r.n }); ok("many come in parts", r.more && r.records.length === 1000 && !rest.more && rest.records.length === 201, [r.records.length, rest.records.length]);
  now += MINUTE; for (let i = 0; i < 30; i++) await w.send({ put: [] }); ok("thirty times a minute", is(await w.send({ put: [] }), 429));
  now += MINUTE; let n = 3; while (n < 40 && is(await p.ask("computer", { key: b64(await webcrypto.subtle.exportKey("raw", (await webcrypto.subtle.generateKey({ name: "ECDSA", namedCurve: "P-256" }, true, ["sign"])).publicKey)) }), 200)) n++; ok("an account holds thirty computers", (await p.ask("all")).computers.length === 30, n);
  ok("a key that is none", is(await p.ask("computer", { key: "AAAA" }), 400));
}
// ---- how much of it there may be
{
  const { p, a } = await signUp(), x = await computer(p), y = await computer(p), o = all.ACCOUNT.get(a), many = (n, box = "x", from = 0) => Array.from({ length: n }, (_, i) => [String(from + i).padStart(22, "0"), box]), holds = () => o.get("holds");
  await x.send({ put: many(3, "abcd") }); await x.send({ put: many(2, "ab") }); ok("what it holds is counted as it is", holds() === "3 8", holds());
  const big = "x".repeat(9000); for (let i = 0; i < 3; i++) await x.send({ put: many(200, big, 1000 + 200 * i) }); let since = 0, parts = 0, n = 0, r; do { r = await y.send({ since, put: [] }); parts++; n += r.got.length; ok("no answer is much over four million letters", JSON.stringify(r).length < 4.4e6); since = r.n; } while (r.more && parts < 9); ok("a long one comes in parts, all of it", parts === 2 && n === 603, [parts, n]);
  now += MINUTE; let left = null; for (let i = 0; i < 40 && !left; i++) { if (i % 25 === 24) now += MINUTE; const r = await y.send({ since: 1e9, put: many(200, "x", 200 * (i % 2)) }); if (r.status !== 200) left = [i, r]; } ok("six thousand records a day", left?.[1].status === 429 && left[0] === 26 && /tomorrow/.test(left[1].why), left);
  now += DAY; ok("and more the next day", is(await y.send({ since: 1e9, put: many(1) }), 200));
  o.set("holds", `5 ${(32 << 20) - 5}`); r = await y.send({ put: [["f".repeat(22), "123456"]] }); ok("thirty-two megabytes, and nothing of what is over", is(r, 409) && !o.one("SELECT 1 FROM records WHERE id = ?", "f".repeat(22)) && holds() === `5 ${(32 << 20) - 5}`, r); ok("it is still read", is(await y.send({ put: [] }), 200));
  await p.ask("unlink", { id: x.id }); await p.ask("forget", { id: x.id }); const now_ = o.one("SELECT COUNT(*) AS n, SUM(LENGTH(box)) AS size FROM records"); ok("deleted numbers make room", holds() === `${now_.n} ${now_.size}`, holds());
  // (unlinked while its request is being checked)
  const verify = webcrypto.subtle.verify, slow = Object.getPrototypeOf(webcrypto.subtle); slow.verify = async function (...v) { const r = await verify.apply(this, v); o.rows("UPDATE computers SET gone = 1 WHERE id = ?", y.id); return r; }; r = await y.send({ put: [["e".repeat(22), "late"]] }); slow.verify = verify; ok("unlinked meanwhile, it sends nothing", is(r, 410) && !o.one("SELECT 1 FROM records WHERE id = ?", "e".repeat(22)), r);
  // (by address, whatever computer it says to be)
  let asked = 0; const stranger = async () => (await W.default.fetch(new Request(`${HOME}/api/sync`, { method: "POST", headers: { "CF-Connecting-IP": "10.9.0.1", "X-Tazuna": `${name()}.${name()}.${now}.AA` }, body: "{}" }), env)).status; while (asked < 200 && (await stranger()) !== 429) asked++; ok("a stranger's sends are counted by address", asked === 120, asked);
}
// ---- linking: the two sides of a code
{
  const { p } = await signUp(), dial = async (as, cookie = "", from = "10.1.0.1", code = "ABCD", origin = HOME) => { const r = await W.default.fetch(new Request(`${HOME}/api/link?p=${code}&as=${as}`, { headers: { Upgrade: "websocket", Origin: origin, Cookie: cookie, "CF-Connecting-IP": from } }), env); return { status: r.status, ws: r.status === 101 ? all.LINK.get(code).ctx.getWebSockets(as).at(-1) : null }; };
  const link = () => all.LINK.get("ABCD");
  { env.OPEN = ""; const shut = await dial("computer", "", "10.1.0.9", "WXYZ"); env.OPEN = "yes"; const wide = await dial("computer", "", "10.1.0.9", "WXY2"); ok("a computer hears that new accounts are not open, and only then", shut.ws.sent.join() === '{"t":"closed"}' && !wide.ws.sent.length, [shut.ws, wide.ws]); }
  ok("no computer shows that code", is(await dial("page", p.cookie), 404)); const c = await dial("computer"); ok("a computer shows it", is(c, 101)); ok("no second one the same", is(await dial("computer"), 409));
  ok("only who is signed in meets it", is(await dial("page"), 401) && is(await dial("page", p.cookie, "10.1.0.1", "ABCD", "https://evil.test"), 401)); const g = await dial("page", p.cookie); ok("a page that is meets it", is(g, 101)); ok("one at a time", is(await dial("page", p.cookie), 409));
  link().webSocketMessage(g.ws, "hello"); link().webSocketMessage(c.ws, "hi"); ok("each hears the other", c.ws.sent.join() === "hello" && g.ws.sent.join() === "hi", [c.ws.sent, g.ws.sent]);
  link().webSocketMessage(g.ws, "x".repeat(8193)); ok("a long word ends it", g.ws.closed === 1008); link().webSocketClose(g.ws); ok("the computer hears that it left", c.ws.sent.at(-1) === '{"t":"left"}');
  const h = await dial("page", p.cookie); now += 21_000; ok("one that says nothing makes room", is(await dial("page", p.cookie), 101) && h.ws.closed === 4001);
  c.ws.close(1000); link().webSocketClose(c.ws); ok("the computer gone, the page is told", link().ctx.getWebSockets("page").length === 0);
  now += MINUTE; let n = 0; while (n < 50 && !is(await dial("computer", "", "10.2.0.1", `AB${"CDEFGHJKLMNPQRSTUVWXYZ"[n % 22]}${2 + (n % 8)}`), 429)) n++; ok("twenty codes a minute", n === 20, n);
  ok("what is no code's beginning", is(await dial("computer", "", "10.3.0.1", "ab"), 400));
}
// ---- which unlinked computer is an old copy of another (the page deletes that by itself, so nothing may be lost by it)
{
  const { twice } = await import("../desktop/site/you/data.ts"), r = (h, m, n) => [h * 3600, m, "anthropic", true, 0.5 * n, 10 * n, 20 * n, 300 * n, 40 * n, n], old = [r(1, "a", 3), r(2, "a", 2), r(3, "b", 1)];
  const is = (what, want, ...c) => { const got = twice({ computers: c.map(([gone], i) => ({ id: "xy"[i], gone: gone ? 1 : null })), hours: new Map(c.map(([, rows], i) => ["xy"[i], rows])) }).join(); ok(what, got === want, got); };
  is("linked again, with more since", "x", [1, old], [0, [...old, r(4, "a", 1)]]); is("its last hour went on", "x", [1, old], [0, [old[0], old[1], r(3, "b", 5)]]);
  is("an earlier hour differs", "", [1, old], [0, [r(1, "a", 4), old[1], old[2]]]); is("a row is missing", "", [1, old], [0, old.slice(1)]); is("another one that did more in its only hour", "", [1, [r(3, "b", 1)]], [0, [r(3, "b", 5)]]); is("it sent nothing", "", [1, []], [0, old]); is("both unlinked", "", [1, old], [1, old]); is("both linked", "", [0, old], [0, old]);
}
ok("who asks: an address", W.who(new Request(HOME, { headers: { "CF-Connecting-IP": "1.2.3.4" } })) === "1.2.3.4"); ok("or a home's network", W.who(new Request(HOME, { headers: { "CF-Connecting-IP": "2001:db8:0:1::9" } })) === "2001:db8:0:1");
ok("whose passkeys work here is said", JSON.stringify(await (await W.default.fetch(new Request(`${HOME}/.well-known/webauthn`), env)).json()) === JSON.stringify({ origins: ["https://tazuna.example", "https://other.example"] }));
{
  const at = async (u) => W.default.fetch(new Request(u, { redirect: "manual" }), env), old = await at("https://old.example/you/index.html"), own = await at(`${HOME}/you/`);
  ok("the address of the first day leads on, and leaves nothing in the browser", old.status === 302 && old.headers.get("Location") === `${HOME}/` && old.headers.get("Clear-Site-Data") === '"storage"' && /^__Host-tazuna=; .*Max-Age=0/.test(old.headers.get("Set-Cookie")), [...old.headers]);
  ok("at the app's own address nothing is cleared", own.status === 302 && !own.headers.get("Clear-Site-Data") && !own.headers.get("Set-Cookie"), [...own.headers]);
}
console.log(wrong ? `${wrong} wrong, ${right} right` : `all ${right} right`);
process.exit(wrong ? 1 : 0);
