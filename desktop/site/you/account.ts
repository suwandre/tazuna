// The browser's side of the accounts (docs/SYNC.md): passkeys, the key that opens the numbers, linking a computer. What is
// sealed is opened here and nowhere else. All of it from the browser's own WebCrypto; the server is accounts/worker.js.
import { b64, makeMe, pair, unb64, type Said } from "../../phone/seal.ts";

type Bytes = Uint8Array<ArrayBuffer>;
const S = crypto.subtle, te = new TextEncoder(), AES = { name: "AES-GCM", length: 256 };

/** What went wrong, in words for whoever reads it. */
export class Refused extends Error { constructor(why: string, readonly status = 0, readonly sure = false, readonly full = false) { super(why); } }

async function api<T = Record<string, never>>(name: string, v: object = {}): Promise<T> {
  let r: Response;
  try { r = await fetch(`/api/${name}`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(v) }); } catch { throw new Refused("The server cannot be reached. Are you online?"); }
  const got = await r.json().catch(() => null);
  if (!r.ok || !got) throw new Refused(got?.why || "The server could not do that. Try once more.", r.status, !!got?.sure, !!got?.full);
  return got;
}

// ---- keys

const base = (secret: Bytes) => S.importKey("raw", secret, "HKDF", false, ["deriveKey", "deriveBits"]);
const kdf = (info: string) => ({ name: "HKDF", hash: "SHA-256", salt: te.encode("tazuna account"), info: te.encode(info) });
const aes = (k: CryptoKey, info: string) => S.deriveKey(kdf(info), k, AES, false, ["encrypt", "decrypt"]);
const bits = async (k: CryptoKey, info: string, n: number): Promise<Bytes> => new Uint8Array(await S.deriveBits(kdf(info), k, n * 8));

/** The account's key under another one, for this account alone. */
async function lock(secret: Bytes, info: string, a: string, k: Bytes) {
  const iv = crypto.getRandomValues(new Uint8Array(12)), box = new Uint8Array(await S.encrypt({ name: "AES-GCM", iv, additionalData: te.encode(`key\n${a}`) }, await aes(await base(secret), info), k)), out = new Uint8Array(12 + box.length);
  out.set(iv); out.set(box, 12);
  return b64(out);
}
async function unlock(secret: Bytes, info: string, a: string, locked: string): Promise<Bytes> {
  const b = unb64(locked);
  return new Uint8Array(await S.decrypt({ name: "AES-GCM", iv: b.subarray(0, 12), additionalData: te.encode(`key\n${a}`) }, await aes(await base(secret), info), b.subarray(12)));
}
/** What a computer sealed (src/phone/seal.rs `lock`): a number, then whether it is deflated, its length, itself and zeros. */
async function opened(k: CryptoKey, at: string, sealed: string): Promise<unknown> {
  const b = unb64(sealed), p = new Uint8Array(await S.decrypt({ name: "AES-GCM", iv: b.subarray(0, 12), additionalData: te.encode(at) }, k, b.subarray(12))), data = p.subarray(5, 5 + new DataView(p.buffer).getUint32(1));
  if (p[0] > 1) throw new Error("of a newer tazuna");
  return JSON.parse(p[0] ? await new Response(new Blob([data]).stream().pipeThrough(new DecompressionStream("deflate-raw"))).text() : new TextDecoder().decode(data));
}

// ---- what this browser keeps: the key it reads with, and the sealed records it has, so that a visit asks only for new ones

type Kept = { a: string; /** opens records, and cannot be taken out of the browser */ reads: CryptoKey | null; /** the key itself, only where no passkey gives it back */ raw: Bytes | null; n: number; /** by computer and name */ records: Map<string, [computer: string, name: string, box: string]> };
const db = () => new Promise<IDBDatabase>((yes, no) => { const r = indexedDB.open("tazuna", 1); r.onupgradeneeded = () => r.result.createObjectStore("kept"); r.onsuccess = () => yes(r.result); r.onerror = () => no(r.error); });
async function store<T>(mode: IDBTransactionMode, f: (s: IDBObjectStore) => IDBRequest<T>): Promise<T | null> {
  // (a private window may have none: then it is asked again next time)
  try { const d = await db(); try { return await new Promise<T>((yes, no) => { const t = d.transaction("kept", mode), r = f(t.objectStore("kept")); t.oncomplete = () => yes(r.result); t.onerror = t.onabort = () => no(t.error); }); } finally { d.close(); } } catch { return null; }
}
let kept: Kept | null = null;
const keep = () => store("readwrite", (s) => s.put(kept, "all"));
/** The key itself, for as long as the server lets this page do what needs it. */
let near: { k: Bytes; until: number } | null = null;
const SURE = 4.5 * 60_000, holds = (k: Bytes) => { near = { k, until: Date.now() + SURE }; };

async function came(a: string, k: Bytes | null, raw: boolean) {
  const was = kept?.a === a ? kept : await store<Kept>("readonly", (s) => s.get("all")), same = was?.a === a ? was : null;
  kept = { a, reads: k ? await base(k) : same?.reads ?? null, raw: k && raw ? k : same?.raw ?? null, n: same?.n ?? 0, records: same?.records ?? new Map() };
  if (k) holds(k); else if (kept.raw) holds(kept.raw);
  await keep();
}
const forget = async () => { kept = near = null; await store("readwrite", (s) => s.clear()); };

// ---- passkeys

/** What a passkey is asked for beside its signature: a secret of its own (WebAuthn's PRF extension), always for these words. */
const PRF = { prf: { eval: { first: te.encode("tazuna account key") } } };
type Prf = { prf?: { enabled?: boolean; results?: { first?: BufferSource } } };
const bytes = (b: BufferSource): Bytes => new Uint8Array(b instanceof ArrayBuffer ? b : (b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength) as ArrayBuffer));
const secretOf = (c: PublicKeyCredential) => { const r = (c.getClientExtensionResults() as Prf).prf?.results?.first; return r ? bytes(r) : null; };
export const able = () => typeof PublicKeyCredential === "function" && !!navigator.credentials;
/** (whoever closes the browser's question, or has no passkey here, comes back with the same error) */
const closed = (e: unknown): never => { if (e instanceof Refused) throw e; const n = (e as Error)?.name; throw new Refused(n === "InvalidStateError" ? "This device has a passkey for your account already." : n === "SecurityError" ? "Passkeys do not work at this address." : n === "NotAllowedError" || n === "AbortError" ? "No passkey was used." : "This browser could not use a passkey."); };

async function show(ids?: string[]) {
  if (!able()) throw new Refused("This browser knows no passkeys.");
  const { rp, challenge } = await api<{ rp: string; challenge: string }>("ask");
  const c = (await navigator.credentials.get({ publicKey: { challenge: unb64(challenge), rpId: rp, userVerification: "required", allowCredentials: ids?.map((id) => ({ type: "public-key", id: unb64(id) })), extensions: PRF as AuthenticationExtensionsClientInputs } }).catch(closed)) as PublicKeyCredential;
  const r = c.response as AuthenticatorAssertionResponse;
  return { secret: secretOf(c), v: { id: c.id, user: r.userHandle ? b64(new Uint8Array(r.userHandle)) : "", client: b64(new Uint8Array(r.clientDataJSON)), auth: b64(new Uint8Array(r.authenticatorData)), sig: b64(new Uint8Array(r.signature)) } };
}
async function make(rp: string, a: string, challenge: string, k: Bytes, not: string[] = []) {
  if (!able()) throw new Refused("This browser knows no passkeys.");
  // (two accounts have to be told apart in the browser's list)
  const name = `tazuna, ${new Date().toLocaleDateString("en-GB", { day: "numeric", month: "short", year: "numeric" })}`;
  const c = (await navigator.credentials.create({ publicKey: { rp: { id: rp, name: "tazuna" }, user: { id: te.encode(a), name, displayName: name }, challenge: unb64(challenge), pubKeyCredParams: [{ type: "public-key", alg: -7 }, { type: "public-key", alg: -257 }],
    authenticatorSelection: { residentKey: "required", requireResidentKey: true, userVerification: "required" }, attestation: "none", excludeCredentials: not.map((id) => ({ type: "public-key", id: unb64(id) })), extensions: PRF as AuthenticationExtensionsClientInputs } }).catch(closed)) as PublicKeyCredential;
  const r = c.response as AuthenticatorAttestationResponse, key = r.getPublicKey();
  if (!key) throw new Refused("This passkey is of a kind that is not known here.");
  let secret = secretOf(c);
  // some give their secret only when they are used, not when they are made
  if (!secret && (c.getClientExtensionResults() as Prf).prf?.enabled) {
    secret = await navigator.credentials.get({ publicKey: { challenge: crypto.getRandomValues(new Uint8Array(32)), rpId: rp, userVerification: "required", allowCredentials: [{ type: "public-key", id: unb64(c.id) }], extensions: PRF as AuthenticationExtensionsClientInputs } }).then((g) => secretOf(g as PublicKeyCredential), () => null);
  }
  return { id: c.id, client: b64(new Uint8Array(r.clientDataJSON)), auth: b64(new Uint8Array(r.getAuthenticatorData())), key: b64(new Uint8Array(key)), alg: r.getPublicKeyAlgorithm(), lock: secret && (await lock(secret, "passkey", a, k)) };
}

/** An account of one's own, with its first passkey. `invite`: the word that lets somebody in before it is open to everyone. */
export async function signUp(invite: string | null) {
  const { rp, a, challenge } = await api<{ rp: string; a: string; challenge: string }>("ask", { new: true, invite }), k = crypto.getRandomValues(new Uint8Array(32)), v = await make(rp, a, challenge, k);
  await api("make", { a, invite, ...v });
  await came(a, k, !v.lock);
}
export async function signIn() {
  const { secret, v } = await show(), { a, lock: l } = await api<{ a: string; lock: string | null }>("open", v);
  await came(a, l && secret ? await unlock(secret, "passkey", a, l).catch(() => null) : null, false);
}
/** The key itself, with the passkey once more where it was a while ago. */
async function key(ids: string[]): Promise<Bytes> {
  if (near && Date.now() < near.until) return near.k;
  const { secret, v } = await show(ids), { lock: l } = await api<{ lock: string | null }>("sure", v), k = l && secret ? await unlock(secret, "passkey", kept!.a, l) : kept?.raw;
  if (!k) throw new Refused("This passkey cannot open your numbers. Use another one, or sign in with your recovery key.");
  holds(k);
  return k;
}
export async function addPasskey(ids: string[]) {
  const k = await key(ids), { rp, challenge } = await api<{ rp: string; challenge: string }>("ask"), v = await make(rp, kept!.a, challenge, k, ids);
  await api("passkey", v);
  return !!v.lock;
}
export async function removePasskey(ids: string[], id: string) { await key(ids); await api("unpasskey", { id }); }

// ---- the recovery key

const list = () => import("./words.ts").then((m) => m.default);
/** Six words of 2,048. */
export async function newWords() { const all = await list(); return [...crypto.getRandomValues(new Uint16Array(6))].map((n) => all[n & 2047]).join(" "); }
/** The words as they were written down, or what is wrong with them. */
export async function readWords(text: string): Promise<string> {
  const all = await list(), w = text.toLowerCase().split(/[^a-z]+/).filter(Boolean);
  // (its first four letters tell a word from every other)
  const read = w.map((x) => (all.includes(x) ? x : x.length === 4 ? all.find((y) => y.startsWith(x)) : undefined)), not = w.filter((_, i) => !read[i]);
  if (!w.length) throw new Refused("Type the six words first.");
  if (not.length) throw new Refused(not.length === 1 ? `"${not[0]}" is not one of the words. Look at it once more.` : `${not.map((x) => `"${x}"`).join(" and ")} are not among the words. Look at them once more.`);
  if (w.length !== 6) throw new Refused(`${w.length === 1 ? "That is one word" : `Those are ${w.length} words`}. The key has six.`);
  return read.join(" ");
}
async function ofWords(words: string) {
  const slow = await S.importKey("raw", te.encode(words), "PBKDF2", false, ["deriveBits"]), secret = new Uint8Array(await S.deriveBits({ name: "PBKDF2", hash: "SHA-256", salt: te.encode("tazuna recovery key"), iterations: 600_000 }, slow, 256)), k = await base(secret);
  return { secret, find: b64(await bits(k, "find", 16)), prove: b64(await bits(k, "prove", 32)) };
}
export async function keepWords(ids: string[], words: string) {
  const k = await key(ids), { secret, find, prove } = await ofWords(words);
  await api("recovery", { find, prove, lock: await lock(secret, "words", kept!.a, k) });
}
export async function openWords(text: string) {
  const { secret, find, prove } = await ofWords(await readWords(text)), { a, lock: l } = await api<{ a: string; lock: string }>("words", { find, prove });
  await came(a, await unlock(secret, "words", a, l), true);
}

// ---- what is there

export type Computer = { id: string; name: string; system: string; version: string; made: number; seen: number | null; gone: number | null };
export type Passkey = { id: string; name: string; made: number; used: number; opens: boolean; /** this browser came in with it */ here: boolean };
/** [the hour's start (seconds), model, provider, on a plan, cost, input, cache write, cache read, output, replies] (src/sync/sums.rs) */
export type Hour = [number, string, string | null, boolean, number, number, number, number, number, number];
export type All = { now: number; made: number; words: number | null; computers: Computer[]; passkeys: Passkey[]; /** by computer */ hours: Map<string, Hour[]>; /** the newest record, opened and as the server has it */ newest: { computer: string; day: number; rows: Hour[]; box: string } | null };

/** Who keeps a passkey, by the number it gives of its maker (github.com/passkeydeveloper/passkey-authenticator-aaguids). */
const KEEPERS: Record<string, string> = {
  "ea9b8d664d011d213ce4b6b48cb575d4": "Google Password Manager", "adce000235bcc60a648b0b25f1f05503": "Chrome on a Mac", "08987058cadc4b81b6e130de50dcbe96": "Windows Hello",
  "9ddd1817af5a4672a2b93e3dd95000a9": "Windows Hello", "6028b017b1d44c02b4b3afcdafc96bb2": "Windows Hello", "dd4ec289e01d41c9bb8970fa845d4bf2": "Apple Passwords",
  "531126d6e717415c93203d9aa6981239": "Dashlane", "bada5566a7aa401fbd9645619a55120d": "1Password", "b84e404815dc4dd08640f4f60813c8af": "NordPass",
  "0ea242b443c44a1b8b17dd6d0b6baec6": "Keeper", "f38095407f1449c1a8b38f813b225541": "Enpass", "771b48fdd3d44f749232fc157ab0507a": "Edge on a Mac",
  "d548826e79b4db40a3d811116f7e8349": "Bitwarden", "fbfc3007154e4ecc8c0b6e020557d7bd": "Apple Passwords", "53414d53554e47000000000000000000": "Samsung Pass",
  "50726f746f6e5061737350726f746f6e": "Proton Pass", "fdb141b25d84443e8a354698c205a502": "KeePassXC", "b78a0a556ef8d246a042ba0f6d55050c": "LastPass",
  "d345266801fd4c12926c83a4204853aa": "Microsoft Password Manager",
};

/** Everything of the account that this browser can open. Null where nobody is signed in; "sealed" where its key is not here. */
export async function load(): Promise<All | "sealed" | null> {
  type Got = { now: number; a: string; made: number; n: number; more: boolean; records: [string, string, string][]; computers: { id: string; about: string | null; made: number; seen: number | null; gone: number | null }[]; passkeys: { id: string; aaguid: string; made: number; used: number; opens: number }[]; by: string; words: number | null };
  kept ??= await store<Kept>("readonly", (s) => s.get("all"));
  let g: Got, news = false;
  for (;;) {
    try { g = await api<Got>("all", { since: kept?.n ?? 0 }); } catch (e) { if ((e as Refused).status === 401) { await forget(); return null; } throw e; }
    if (!kept || kept.a !== g.a) { const again = !!kept?.n; kept = { a: g.a, reads: null, raw: null, n: 0, records: new Map() }; if (again) continue; }
    for (const [id, computer, box] of g.records) { const at = `${computer} ${id}`; kept.records.delete(at); kept.records.set(at, [computer, id, box]); news = true; }
    kept.n = g.n;
    if (!g.more) break;
  }
  const there = new Set(g.computers.map((c) => c.id));
  for (const [at, [c]] of kept.records) if (!there.has(c)) { kept.records.delete(at); news = true; }
  if (news) await keep();
  if (!kept.reads) return "sealed";
  const k = await aes(kept.reads, "records"), hours = new Map<string, Hour[]>(g.computers.map((c) => [c.id, []]));
  let newest: All["newest"] = null;
  // (one that does not open is none of this account's making: left out)
  const open = await Promise.all([...kept.records.values()].map(async ([computer, id, box]) => ({ computer, box, v: (await opened(k, `record\n${computer}\n${id}`, box).catch(() => null)) as { day: number; rows: Hour[] } | null })));
  for (const { computer, box, v } of open) if (v) { hours.get(computer)?.push(...v.rows); newest = { computer, day: v.day, rows: v.rows, box }; }
  const computers = await Promise.all(g.computers.map(async (c) => {
    const say = (c.about && ((await opened(k, `about\n${c.id}`, c.about).catch(() => null)) as Partial<Computer> | null)) || {}, text = (x: unknown, or: string) => (typeof x === "string" && x ? x.slice(0, 40) : or);
    return { ...c, name: text(say.name, "Computer"), system: text(say.system, ""), version: text(say.version, "") };
  }));
  return { now: g.now, made: g.made, words: g.words, computers, hours, newest, passkeys: g.passkeys.map((p) => ({ ...p, opens: !!p.opens, name: KEEPERS[p.aaguid] ?? "Passkey", here: p.id === g.by })) };
}
/** Whether a passkey of this account gives its key here; if none does, the six words are the only way to it. */
export const needsWords = (all: All) => !!kept?.raw && !all.words && !all.passkeys.some((p) => p.opens);

export const unlink = (id: string) => api("unlink", { id });
export const drop = (id: string) => api("forget", { id });
export async function leave() { await api("leave"); await forget(); }
export async function erase(ids: string[]) {
  await key(ids);
  const { rp } = await api<{ rp: string }>("ask"), a = kept!.a;
  await api("erase");
  await forget();
  // (the browser may then take the passkeys, which open nothing any more, off its list)
  const p = PublicKeyCredential as unknown as { signalAllAcceptedCredentials?: (v: object) => Promise<void> };
  await p.signalAllAcceptedCredentials?.({ rpId: rp, userId: b64(te.encode(a)), allAcceptedCredentialIds: [] }).catch(() => {});
}

// ---- linking a computer

/** A code as it is typed or comes in a link, or null. */
export const readCode = (t: string) => { const c = t.toUpperCase().replace(/[^A-Z0-9]/g, ""); return /^[A-HJ-NP-Z2-9]{8}$/.test(c) ? c : null; };
const browser = () => { const u = navigator.userAgent, name = /Edg\//.test(u) ? "Edge" : /Firefox\//.test(u) ? "Firefox" : /Chrome\//.test(u) ? "Chrome" : /Safari\//.test(u) ? "Safari" : "A browser", on = /iPhone/.test(u) ? "iPhone" : /iPad/.test(u) ? "iPad" : /Android/.test(u) ? "Android" : /Mac OS/.test(u) ? "macOS" : /Windows/.test(u) ? "Windows" : /Linux/.test(u) ? "Linux" : ""; return on ? `${name} on ${on}` : name; };

export type Linking = { number: string; /** it is the same here: the account's key goes to that computer, which waits for a yes of its own */ yes: () => Promise<string>; /** whether that computer still waits */ there: () => boolean; close: () => void };
/** Meets the computer that shows `code`. `gone`: it went away before it was linked. */
export async function meet(code: string, ids: () => string[], gone: (why: string) => void): Promise<Linking> {
  const ws = new WebSocket(`${location.origin.replace(/^http/, "ws")}/api/link?p=${code.slice(0, 4)}&as=page`);
  ws.binaryType = "arraybuffer";
  let take: ((m: string | ArrayBuffer) => void) | null = null, stop: ((e: Error) => void) | null = null, over = false, opened_ = false;
  const next = (send?: string | Bytes) => new Promise<string | ArrayBuffer>((yes, no) => { take = yes; stop = no; if (send !== undefined) ws.send(send); });
  const end = (why: string) => { if (over) return; over = true; clearTimeout(slow); if (stop) stop(new Refused(why)); else gone(why); ws.close(); };
  const slow = setTimeout(() => end("That computer does not answer. Is tazuna still open there, with the code?"), 12_000);
  ws.onmessage = (e) => { const f = take; take = stop = null; f?.(e.data); };
  // (the browser does not tell why it was not let in: no computer shows that code, most of the time)
  ws.onclose = () => end(opened_ ? "Nothing was linked: that computer went away, or somebody there said that the number is another one." : "No computer shows this code. Look at it once more, or send /sync there again.");
  await new Promise<void>((yes, no) => { stop = no; ws.onopen = () => { opened_ = true; stop = null; yes(); }; });
  const ask = async (v: object): Promise<Said> => { const m = JSON.parse((await next(JSON.stringify(v))) as string); if (m.t) throw new Refused("That was not the whole code. The computer shows a new one now."); return m; };
  try {
    const { sealed, host, number } = await pair(await makeMe(), browser(), te.encode(code) as Bytes, true, ask);
    clearTimeout(slow);
    return { number, there: () => !over, close: () => { over = true; ws.close(); }, yes: async () => {
      const k = await key(ids()), { id } = await api<{ id: string }>("computer", { key: b64(host) });
      try { const got = (await sealed.open((await next(await sealed.seal({ k: b64(k), a: kept!.a, c: id }))) as ArrayBuffer)) as { ok?: boolean }; if (!got.ok) throw new Refused("That computer could not be linked."); }
      // it never heard: it is not left standing in the list
      catch (e) { over = true; ws.close(); await api("unlink", { id }).then(() => api("forget", { id })).catch(() => {}); throw e; }
      over = true; ws.close();
      return id;
    } };
  } catch (e) { over = true; clearTimeout(slow); ws.close(); throw e instanceof Refused ? e : new Refused("That computer could not be read. Send /sync there again."); }
}
