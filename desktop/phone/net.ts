// This phone's connection to one computer: opened, greeted (seal.ts), and opened again by itself when a network drops.
import { greet, pair, type Me, type Said, type Sealed } from "./seal.ts";

/** A computer this phone is connected to, as kept (keep.ts). `url`: where its connection goes. */
export type Pc = { id: string; name: string; host: Uint8Array<ArrayBuffer>; url: string; dev: string };
export type Msg = { t: string; [k: string]: any };
export type State = "connecting" | "on" | "off";

/** The greeting's lines: one asked, one answered. */
function lines(ws: WebSocket) {
  let take: ((v: Said) => void) | null = null, stop: ((e: Error) => void) | null = null;
  const on = (e: MessageEvent) => {
    if (typeof e.data !== "string") return;
    const v = JSON.parse(e.data);
    if (v.t === "bye") stop?.(new Refused(v.why)); else take?.(v);
  };
  const end = () => stop?.(new Error("Your computer cannot be reached."));
  ws.addEventListener("message", on);
  ws.addEventListener("close", end);
  return {
    ask: (v: object) => new Promise<Said>((ok, no) => { take = ok; stop = no; ws.send(JSON.stringify(v)); }),
    say: (v: object) => ws.send(JSON.stringify(v)),
    done: () => { ws.removeEventListener("message", on); ws.removeEventListener("close", end); },
  };
}
/** The computer answered, and said no: trying again changes nothing. */
export class Refused extends Error {}

const open = (url: string) => new Promise<WebSocket>((ok, no) => {
  const ws = new WebSocket(url), late = setTimeout(() => { ws.close(); no(new Error("Your computer cannot be reached.")); }, 12_000);
  ws.binaryType = "arraybuffer";
  ws.onopen = () => { clearTimeout(late); ok(ws); };
  ws.onerror = () => { clearTimeout(late); no(new Error("Your computer cannot be reached.")); };
});

/** Pairs with the computer at `url`: `shown` gets the number to compare, and the promise ends when the user said yes there. */
export async function connectNew(url: string, me: Me, name: string, secret: Uint8Array<ArrayBuffer>, typed: boolean, shown: (n: string) => void): Promise<Pc> {
  const ws = await open(url), l = lines(ws);
  try {
    const { sealed, host, number } = await pair(me, name, secret, typed, l.ask);
    l.done();
    shown(number);
    return await new Promise<Pc>((ok, no) => {
      ws.onclose = () => no(new Error("The connection broke off. Show a new code on your computer."));
      ws.onmessage = async (e) => {
        const v = (await sealed.open(e.data)) as Msg;
        if (v.t === "paired") ok({ id: v.id, dev: v.id, name: v.pc, host, url });
        else if (v.t === "bye") no(new Refused(v.why));
      };
    });
  } finally { ws.onclose = null; ws.close(); }
}

/** The connection to `pc`, for as long as `close` is not called. */
export class Line {
  state: State = "connecting";
  private ws: WebSocket | null = null;
  private sealed: Sealed | null = null;
  private tries = 0;
  private again: ReturnType<typeof setTimeout> | undefined;
  private over = false;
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
    let ws: WebSocket | null = null;
    try {
      ws = await open(this.pc.url);
      if (this.over) return ws.close();
      this.ws = ws;
      const l = lines(ws), sealed = await greet(this.me, this.pc.host, this.pc.dev, l.ask, l.say);
      l.done();
      this.sealed = sealed;
      ws.onmessage = (e) => void sealed.open(e.data).then((v) => this.take(v as Msg), () => ws!.close());
      ws.onclose = () => this.lost();
      this.tries = 0;
      this.set("on");
    } catch (e) {
      ws?.close();
      if (e instanceof Refused) return this.set("off", e.message);
      this.lost();
    }
  }

  private take(v: Msg) {
    if (v.t === "bye") { this.over = true; this.ws?.close(); return this.set("off", v.why); }
    if (v.t !== "re") return this.got(v);
    const w = this.asked.get(v.rid);
    this.asked.delete(v.rid);
    if (w) v.error ? w[1](new Error(v.error)) : w[0](v.v);
  }

  private lost() {
    this.sealed = null;
    for (const [, no] of this.asked.values()) no(new Error("Your computer cannot be reached."));
    this.asked.clear();
    if (this.over) return;
    this.set(this.tries++ ? "off" : "connecting");
    this.again = setTimeout(() => void this.connect(), Math.min(15_000, 400 * 2 ** Math.min(this.tries, 6)) * (0.8 + Math.random() * 0.4));
  }

  /** The page came back or the network did: now, not when the next try is due. */
  wake() {
    if (this.over || this.state === "on" && this.ws?.readyState === WebSocket.OPEN) return;
    this.tries = 0;
    void this.connect();
  }

  send(v: object) { if (this.sealed && this.ws) { const ws = this.ws; void this.sealed.seal(v).then((b) => ws.readyState === WebSocket.OPEN && ws.send(b)); return true; } return false; }

  ask<T = any>(v: object): Promise<T> {
    const rid = ++this.rid;
    return new Promise((ok, no) => {
      this.asked.set(rid, [ok, no]);
      if (!this.send({ ...v, rid })) { this.asked.delete(rid); no(new Error("Your computer cannot be reached.")); }
    });
  }

  close() { this.over = true; clearTimeout(this.again); this.ws?.close(); }
}
