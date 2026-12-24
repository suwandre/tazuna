// The phone's side of src/phone/seal.rs: what goes between this phone and the computer, sealed so that nothing in between
// can read or change it. All of it from the browser's own WebCrypto; the phone's key cannot be read out of the browser.

const S = crypto.subtle, te = new TextEncoder(), P256 = { name: "ECDSA", namedCurve: "P-256" }, SIGN = { name: "ECDSA", hash: "SHA-256" }, ECDH = { name: "ECDH", namedCurve: "P-256" };
type Bytes = Uint8Array<ArrayBuffer>;

export const b64 = (b: Uint8Array) => btoa(String.fromCharCode(...b)).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
export const unb64 = (s: string): Bytes => Uint8Array.from(atob(s.replace(/-/g, "+").replace(/_/g, "/")), (c) => c.charCodeAt(0));
const join = (...parts: (Uint8Array | string)[]): Bytes => {
  const bs = parts.map((p) => (typeof p === "string" ? te.encode(p) : p)), out = new Uint8Array(bs.reduce((n, b) => n + b.length, 0));
  let at = 0;
  for (const b of bs) { out.set(b, at); at += b.length; }
  return out;
};
const sha = async (...parts: (Uint8Array | string)[]) => new Uint8Array(await S.digest("SHA-256", join(...parts)));
const raw = async (k: CryptoKey) => new Uint8Array(await S.exportKey("raw", k));

/** This phone's own signing key: made once, kept by the browser (keep.ts). */
export type Me = { pub: Bytes; key: CryptoKey };
export async function makeMe(): Promise<Me> {
  const k = await S.generateKey(P256, false, ["sign", "verify"]);
  return { pub: await raw(k.publicKey), key: k.privateKey };
}
const sign = async (me: Me, t: Uint8Array) => b64(new Uint8Array(await S.sign(SIGN, me.key, join("phone", t))));
async function signed(pub: Bytes, t: Uint8Array, sig: string) {
  const k = await S.importKey("raw", pub, P256, false, ["verify"]);
  if (!(await S.verify(SIGN, k, unb64(sig), join("host", t)))) throw new Error("This is not the computer you connected.");
}

async function derive(salt: Bytes, secret: Bytes, info: string, n: number): Promise<Bytes> {
  const k = await S.importKey("raw", secret, "HKDF", false, ["deriveBits"]);
  return new Uint8Array(await S.deriveBits({ name: "HKDF", hash: "SHA-256", salt, info: te.encode(info) }, k, n * 8));
}

/** One direction. Its packets are numbered and handled one after another, whatever takes how long. */
class Way {
  private n = 0;
  private last: Promise<unknown> = Promise.resolve();
  private key: CryptoKey;
  constructor(key: CryptoKey) { this.key = key; }
  run<T>(f: (key: CryptoKey, iv: Bytes) => Promise<T>): Promise<T> {
    const iv = new Uint8Array(12);
    new DataView(iv.buffer).setBigUint64(4, BigInt(this.n++));
    const r = this.last.then(() => f(this.key, iv));
    this.last = r.catch(() => {});
    return r;
  }
}

const STEP = 256, TAG = 16;
export class Sealed {
  private out: Way;
  private back: Way;
  constructor(out: Way, back: Way) { this.out = out; this.back = back; }
  /** Not deflated (its length alone is hidden, seal.rs does the same): what a phone says is short, and `more`, a part of a
   *  picture after the line that says of which, is packed already. */
  seal(v: unknown, more?: Uint8Array): Promise<Bytes> {
    const line = JSON.stringify(v), data = more ? join(line, "\n", more) : te.encode(line), size = Math.ceil((5 + data.length + TAG) / STEP) * STEP - TAG, b = new Uint8Array(size);
    new DataView(b.buffer).setUint32(1, data.length);
    b.set(data, 5);
    return this.out.run(async (key, iv) => new Uint8Array(await S.encrypt({ name: "AES-GCM", iv }, key, b)));
  }
  open(b: ArrayBuffer): Promise<unknown> {
    return this.back.run(async (key, iv) => {
      const p = new Uint8Array(await S.decrypt({ name: "AES-GCM", iv }, key, b)), data = p.subarray(5, 5 + new DataView(p.buffer).getUint32(1));
      if (p[0] > 1) throw new Error("Your computer's tazuna is newer than this page. Close and open it again.");
      const text = p[0] ? await new Response(new Blob([data]).stream().pipeThrough(new DecompressionStream("deflate-raw"))).text() : new TextDecoder().decode(data);
      return JSON.parse(text);
    });
  }
}

type Fresh = { pub: Bytes; key: CryptoKey };
async function fresh(): Promise<Fresh> {
  const k = await S.generateKey(ECDH, false, ["deriveBits"]);
  return { pub: await raw(k.publicKey), key: k.privateKey };
}
async function meet(mine: Fresh, theirs: Bytes, t: Bytes): Promise<Sealed> {
  const their = await S.importKey("raw", theirs, ECDH, false, []), secret = new Uint8Array(await S.deriveBits({ name: "ECDH", public: their }, mine.key, 256));
  const way = async (info: string, use: "encrypt" | "decrypt") => new Way(await S.importKey("raw", await derive(t, secret, info, 32), "AES-GCM", false, [use]));
  return new Sealed(await way("tazuna phone to host", "encrypt"), await way("tazuna host to phone", "decrypt"));
}

export type Said = { [k: string]: string };
/** A connection of a phone that is paired: `ask` sends a line and waits for the answer, `say` only sends it. */
export async function greet(me: Me, host: Bytes, dev: string, ask: (v: object) => Promise<Said>, say: (v: object) => void): Promise<Sealed> {
  const mine = await fresh(), a = await ask({ v: 1, dev, e: b64(mine.pub) }), theirs = unb64(a.e);
  const t = await sha("tazuna phone 1", host, me.pub, mine.pub, theirs);
  await signed(host, t, a.s);
  const sealed = await meet(mine, theirs, t);
  say({ s: await sign(me, t) });
  return sealed;
}

/** Pairing with the computer that shows `secret`: its key, and the number both screens show. */
export async function pair(me: Me, name: string, secret: Bytes, typed: boolean, ask: (v: object) => Promise<Said>): Promise<{ sealed: Sealed; host: Bytes; number: string }> {
  const mine = await fresh(), r = crypto.getRandomValues(new Uint8Array(16));
  const a = await ask({ v: 1, pair: true, c: b64(await sha("tazuna promise", me.pub, mine.pub, r)) }), host = unb64(a.h), theirs = unb64(a.e);
  const t = await sha("tazuna pair 1", host, me.pub, mine.pub, theirs, await sha(r));
  const k = await S.importKey("raw", secret, { name: "HMAC", hash: "SHA-256" }, false, ["sign", "verify"]);
  const m = b64(new Uint8Array(await S.sign("HMAC", k, join("phone", t))));
  const done = await ask({ d: b64(me.pub), e: b64(mine.pub), r: b64(r), name, typed, m, s: await sign(me, t) });
  if (!(await S.verify("HMAC", k, unb64(done.m), join("host", t)))) throw new Error("This is not the computer that shows the code.");
  await signed(host, t, done.s);
  const n = new DataView((await derive(t, new Uint8Array(0), "tazuna number", 8)).buffer).getBigUint64(0) % 1_000_000n, six = String(n).padStart(6, "0");
  return { sealed: await meet(mine, theirs, t), host, number: `${six.slice(0, 3)} ${six.slice(3)}` };
}
