// This phone's connection to one computer: opened, greeted (seal.ts), and opened again by itself when a network drops.
import { greet, pair, type Me, type Said, type Sealed } from "./seal.ts";

/** A computer this phone is connected to, as kept (keep.ts). `url`: where its connection goes; `old`: where it went before,
 *  tried now and then where that leads nowhere (the computer went back to it while this phone was away). */
export type Pc = { id: string; name: string; host: Uint8Array<ArrayBuffer>; url: string; old?: string; dev: string };
export type Msg = { t: string; [k: string]: any };
export type State = "connecting" | "on" | "off";

const GONE = "Your computer cannot be reached.";
/** No reply: unlike a refusal, the same request may need to go again. */
export class Disconnected extends Error { constructor() { super(GONE); } }
/** The computer answered, and said no: trying again changes nothing. */
export class Refused extends Error {}
/** The relay is reached, and the computer is not: the relay says so once that is back. */
class Away extends Error {}
/** The relay's own two words; all others are the computer's. */
const HERE = '{"t":"here"}', AWAY = '{"t":"away"}';

/** The greeting's lines: one asked, one answered. */
function lines(ws: WebSocket) {
  let take: ((v: Said) => void) | null = null, stop: ((e: Error) => void) | null = null;
  const on = (e: MessageEvent) => {
    if (typeof e.data !== "string" || e.data === "pong" || e.data === HERE) return;
    if (e.data === AWAY) return stop?.(new Away(GONE));
    const v = JSON.parse(e.data);
    if (v.t === "bye") stop?.(v.end ? new Refused(v.why) : new Error(v.why)); else take?.(v);
  };
  const end = () => stop?.(new Error(GONE));
  ws.addEventListener("message", on);
  ws.addEventListener("close", end);
  return {
    ask: (v: object) => new Promise<Said>((ok, no) => { take = ok; stop = no; ws.send(JSON.stringify(v)); }),
    say: (v: object) => ws.send(JSON.stringify(v)),
    done: () => { ws.removeEventListener("message", on); ws.removeEventListener("close", end); },
  };
}

/** Longer than this no answer takes, over a slow network too. */
const PATIENT = 8000, EACH = 20_000, PART = 192 << 10;
const within = <T>(ms: number, p: Promise<T>) => { let t: ReturnType<typeof setTimeout>; return Promise.race([p, new Promise<never>((_, no) => { t = setTimeout(() => no(new Error(GONE)), ms); })]).finally(() => clearTimeout(t)); };

/** Where a computer is reached whose code was typed: at the relay by the code's first half, which is all it hears of it. */
export async function whereIs(site: string, code: string): Promise<string> {
  const r = await fetch(`${site.replace(/^ws/, "http")}/code?p=${code.slice(0, 4)}`, { cache: "no-store" }).catch(() => { throw new Error("There is no connection to the internet."); });
  if (r.status === 429) throw new Error("Too many tries. Wait a minute.");
  if (!r.ok) throw new Error("No computer shows this code. Look at it again there.");
  return `${site}/ws?r=${(await r.json()).r}`;
}

const open = (url: string) => new Promise<WebSocket>((ok, no) => {
  const ws = new WebSocket(url), late = setTimeout(() => { ws.close(); no(new Error(GONE)); }, 12_000);
  ws.binaryType = "arraybuffer";
  ws.onopen = () => { clearTimeout(late); ok(ws); };
  ws.onerror = () => { clearTimeout(late); no(new Error(GONE)); };
});

/** Pairs with the computer at `url`: `shown` gets the number to compare, and the promise ends when the user said yes there. */
export async function connectNew(url: string, me: Me, name: string, secret: Uint8Array<ArrayBuffer>, typed: boolean, shown: (n: string) => void): Promise<Pc> {
  const ws = await open(url), l = lines(ws);
  // what the computer says before the greeting's end is worked out here waits: one lost, and none after it can be opened
  const early: MessageEvent[] = [];
  ws.onmessage = (e) => { if (typeof e.data !== "string") early.push(e); };
  try {
    const { sealed, host, number } = await within(2 * PATIENT, pair(me, name, secret, typed, l.ask));
    l.done();
    shown(number);
    return await new Promise<Pc>((ok, no) => {
      const broke = () => no(new Error("The connection broke off. Show a new code on your computer."));
      ws.onclose = broke;
      const take = (e: MessageEvent) => {
        if (typeof e.data === "string") return void (e.data === AWAY && broke());
        sealed.open(e.data).then((m) => {
          const v = m as Msg;
          if (v.t === "paired") ok({ id: v.id, dev: v.id, name: v.pc, host, url });
          else if (v.t === "bye") no(new Refused(v.why));
        }, broke);
      };
      ws.onmessage = take;
      early.forEach(take);
    });
  } finally { ws.onclose = null; ws.close(); }
}

/** The connection to `pc`, for as long as `close` is not called. */
export class Line {
  state: State = "connecting";
  private ws: WebSocket | null = null;
  private sealed: Sealed | null = null;
  private tries = 0;
  /** the way it came before is being tried */
  private past = false;
  private again: ReturnType<typeof setTimeout> | undefined;
  private over = false;
  private beat: ReturnType<typeof setInterval> | undefined;
  private pong: (() => void) | null = null;
  /** the last message, opened and taken */
  private last: Promise<void> = Promise.resolve();
  /** the greeting that is under way, by its number */
  private turn = 0;
  /** parts of files on their way: over a slow network an answer takes longer then */
  private parts = 0;
  private rid = 0;
  private asked = new Map<number, [(v: any) => void, (e: Error) => void]>();
  private pc: Pc;
  private me: Me;
  private got: (m: Msg) => void;
  private now: (s: State, why?: string) => void;
  constructor(pc: Pc, me: Me, got: (m: Msg) => void, now: (s: State, why?: string) => void) {
    [this.pc, this.me, this.got, this.now] = [pc, me, got, now];
    void this.connect();
  }

  private set(s: State, why?: string) { this.state = s; this.now(s, why); }

  private async connect() {
    clearTimeout(this.again);
    this.leave();
    try {
      this.past = !!this.pc.old && this.tries % 3 === 2;
      const ws = await open(this.past ? this.pc.old! : this.pc.url);
      // (closed meanwhile, or another try was faster)
      if (this.over || this.ws) return ws.close();
      clearTimeout(this.again);
      this.ws = ws;
      // (what came before the close is still being opened: it may say why)
      ws.onclose = () => void this.last.then(() => { if (this.ws === ws) this.lost(); });
      ws.onmessage = (e) => { if (this.ws === ws) this.heard(e.data); };
      clearInterval(this.beat);
      this.beat = setInterval(() => void this.alive(), EACH);
      await this.greet(ws);
    } catch { if (!this.ws) this.lost(); }
  }

  private heard(data: string | ArrayBuffer) {
    const s = this.sealed;
    if (typeof data !== "string") { if (s) this.last = s.open(data).then((v) => { if (this.sealed === s) this.take(v as Msg); }, () => { if (this.sealed === s) this.lost(); }); }
    else if (data === "pong") this.pong?.();
    // the computer went; the relay is still there, and says when it is back
    else if (data === AWAY) { if (this.past) return this.lost(); this.none(); this.set("off"); }
    else if (data === HERE && this.ws) void this.greet(this.ws);
  }

  /** The two know each other, and what follows is sealed. */
  private async greet(ws: WebSocket) {
    this.none();
    const l = lines(ws), turn = ++this.turn, mine = () => this.ws === ws && this.turn === turn;
    try {
      const sealed = await within(PATIENT, greet(this.me, this.pc.host, this.pc.dev, l.ask, l.say));
      if (!mine()) return;
      this.sealed = sealed;
      this.tries = 0;
      this.set("on");
    } catch (e) {
      if (!mine() || (e instanceof Away && !this.past)) return;
      if (e instanceof Refused) { this.over = true; this.leave(); return this.set("off", e.message); }
      this.lost();
    } finally { l.done(); }
  }

  /** Whether the other end is still there: a connection looks well for a long time after a computer fell asleep or a network
   *  went. While the computer is away it is the relay that answers. */
  private async alive(ms = PATIENT) {
    const ws = this.ws;
    if (!ws || globalThis.document?.visibilityState === "hidden") return;
    try { await within(this.parts ? 45_000 : ms, this.sealed ? this.ask({ op: "ping" }) : new Promise<void>((ok) => { this.pong = ok; ws.send("ping"); })); }
    catch { if (this.ws === ws) { this.leave(); void this.connect(); } }
  }

  /** What was asked gets no answer any more. */
  private none() {
    this.sealed = null;
    for (const [, no] of this.asked.values()) no(new Disconnected());
    this.asked.clear();
  }
  private leave() { const ws = this.ws; this.ws = null; clearInterval(this.beat); this.none(); if (ws) { ws.onclose = ws.onmessage = null; ws.close(); } }

  private take(v: Msg) {
    if (v.t === "bye") { if (!v.end) return this.lost(); this.over = true; this.leave(); return this.set("off", v.why); }
    if (v.t !== "re") return this.got(v);
    const w = this.asked.get(v.rid);
    this.asked.delete(v.rid);
    if (w) v.error ? w[1](new Error(v.error)) : w[0](v.v);
  }

  private lost() {
    this.leave();
    if (this.over) return;
    this.set(this.tries++ ? "off" : "connecting");
    this.again = setTimeout(() => void this.connect(), Math.min(15_000, 400 * 2 ** Math.min(this.tries, 6)) * (0.8 + Math.random() * 0.4));
  }

  /** The page came back or the network did: now, not when the next try is due. */
  wake() {
    if (this.over) return;
    if (this.ws?.readyState === WebSocket.OPEN) return void this.alive(3500);
    this.tries = 0;
    void this.connect();
  }

  send(v: object, more?: Uint8Array) { if (this.sealed && this.ws) { const ws = this.ws; void this.sealed.seal(v, more).then((b) => ws.readyState === WebSocket.OPEN && ws.send(b)); return true; } return false; }

  ask<T = any>(v: object, more?: Uint8Array): Promise<T> {
    const rid = ++this.rid;
    return new Promise((ok, no) => {
      this.asked.set(rid, [ok, no]);
      if (!this.send({ ...v, rid }, more)) { this.asked.delete(rid); no(new Disconnected()); }
    });
  }

  /** File `f` to the computer, in parts: its path there. `now`: how much of it is there. */
  async file(f: string, name: string, data: Blob, now: (part: number) => void): Promise<string> {
    this.parts++;
    try {
      for (let at = 0; ;) {
        const r = await this.ask<{ at?: number; path?: string }>({ op: "file", f, name, at, of: data.size }, new Uint8Array(await data.slice(at, at + PART).arrayBuffer()));
        if (r.path) return r.path;
        now((at = r.at!) / data.size);
      }
    } finally { this.parts--; }
  }

  close() { this.over = true; clearTimeout(this.again); this.leave(); }
}
