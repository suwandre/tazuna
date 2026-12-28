// The relay between a phone and its computer (docs/PHONE.md): both connect out to it, from any network, and it hands on what
// each says. All of that is sealed between the two (src/phone/seal.rs): the relay sees that a computer and a phone talk, when
// and how much, and nothing of what. It keeps no log and stores one thing, for ten minutes: which computer a typed code is of.
//
//   GET /            the phone's page (static files)
//   GET /ws?r=ROOM   a phone, for the computer whose room it is
//   GET /host?r=ROOM the computer, which proves that the room is its own: ROOM is a hash of its key, and it signs the time
//   GET /code?p=ABCD the room of the computer that shows a code beginning so
//
// Between the relay and a computer each message is [phone, u32][kind, u8][data]; a phone gets and sends the data alone.
import { DurableObject } from "cloudflare:workers";

const TEXT = 0, BYTES = 1, GONE = 2, CODE = 3;
/** Phones of one computer at once, a message's bytes, and messages in ten seconds of one side. */
const PHONES = 8, LONGEST = 24 << 20, OFTEN = 600;
/** Before a phone has proved who it is it says two short words, at once: who has said none to the computer in so long makes
 * room for others. (Only what the computer heard counts: it sends a stranger away. Eight that spoke while it was away held
 * every place for good, a phone taken off the list among them.) */
const WORDS = 2, SHORT = 4096, MUTE = 20_000;
/** A computer says something every 45 seconds: one silent for longer sleeps, or its network is gone. */
const SILENT = 100_000;
/** How long a code is good, as at the computer (host.rs). */
const GOOD = 600_000;
const ROOM = /^[\w-]{22}$/, START = /^[A-Z2-9]{4}$/;

const no = (status, why) => new Response(why, { status, headers: { "Cache-Control": "no-store" } });
const unb64 = (s) => Uint8Array.from(atob(s.replace(/-/g, "+").replace(/_/g, "/")), (c) => c.charCodeAt(0));
const b64 = (b) => btoa(String.fromCharCode(...b)).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");

/** Who asks, for counting: an address, or the network of one where a home has them by the billion (IPv6, /64). */
function who(req) {
  const at = req.headers.get("CF-Connecting-IP") ?? "";
  if (!at.includes(":")) return at;
  const [a, b] = at.split("::").map((x) => x.split(":").filter(Boolean));
  return (b ? [...a, ...Array(Math.max(0, 8 - a.length - b.length)).fill("0"), ...b] : a).slice(0, 4).map((x) => x.replace(/^0+(?=.)/, "")).join(":");
}

/** ROOMS (a secret of the worker: rooms with a space or a comma between them): the computers it serves. Unset: any. */
const serves = (env, room) => !env.ROOMS || env.ROOMS.split(/[\s,]+/).includes(room);

/** Whether `proof` ("KEY.SECONDS.SIGNATURE") says that who asks owns `room`, here and now. */
async function owns(room, here, proof) {
  try {
    const [key, at, sig] = proof.split("."), pub = unb64(key);
    if (Math.abs(Date.now() / 1000 - Number(at)) > 120) return false;
    if (b64(new Uint8Array(await crypto.subtle.digest("SHA-256", pub)).slice(0, 16)) !== room) return false;
    const k = await crypto.subtle.importKey("raw", pub, { name: "ECDSA", namedCurve: "P-256" }, false, ["verify"]);
    return await crypto.subtle.verify({ name: "ECDSA", hash: "SHA-256" }, k, unb64(sig), new TextEncoder().encode(`relay\n${here}\n${room}\n${at}`));
  } catch { return false; }
}

export default {
  async fetch(req, env) {
    const url = new URL(req.url), from = who(req);
    if (!["/ws", "/host", "/code"].includes(url.pathname)) return env.PAGE.fetch(req);
    if (url.pathname === "/code") {
      // (few tries: whoever goes through all the beginnings would find the computers that pair right now)
      if (!(await env.CODES_ASKED.limit({ key: from })).success) return no(429, "Too many codes. Wait a minute.");
      const start = url.searchParams.get("p") ?? "", room = START.test(start) ? await env.CODE.get(env.CODE.idFromName(start)).room() : null;
      return room ? Response.json({ r: room }, { headers: { "Cache-Control": "no-store" } }) : no(404, "No computer shows this code.");
    }
    const room = url.searchParams.get("r") ?? "";
    if (req.headers.get("Upgrade")?.toLowerCase() !== "websocket") return no(426, "a WebSocket goes here");
    if (!ROOM.test(room)) return no(400, "no such room");
    if (!serves(env, room)) return no(403, "This relay serves its owner's computers alone.");
    if (!(await env.OPENED.limit({ key: from })).success) return no(429, "too often");
    if (url.pathname === "/host" && !(await owns(room, url.host, req.headers.get("X-Tazuna") ?? ""))) {
      // (its clock may be wrong: with the time here it asks once more)
      return new Response("not this computer's room", { status: 401, headers: { "X-Now": String(Math.floor(Date.now() / 1000)) } });
    }
    return env.ROOM.get(env.ROOM.idFromName(room)).fetch(req);
  },
};

/** One computer and its phones. It sleeps between messages (hibernation): all it knows is on the connections themselves. */
export class Room extends DurableObject {
  constructor(ctx, env) {
    super(ctx, env);
    ctx.setWebSocketAutoResponse(new WebSocketRequestResponsePair("ping", "pong"));
    /** messages of each connection in these ten seconds */
    this.often = new Map();
  }

  /** The computer's connection, unless it has been silent for too long. */
  host() {
    const [h] = this.ctx.getWebSockets("host").filter((w) => w.readyState === WebSocket.OPEN);
    if (!h) return null;
    const heard = Math.max(this.ctx.getWebSocketAutoResponseTimestamp(h)?.getTime() ?? 0, h.deserializeAttachment().at);
    if (Date.now() - heard < SILENT) return h;
    h.close(4002, "silent");
    return null;
  }

  async fetch(req) {
    const url = new URL(req.url), [theirs, ours] = Object.values(new WebSocketPair());
    if (url.pathname === "/host") {
      // (after a sleep or in another network the old one may still look alive)
      for (const old of this.ctx.getWebSockets("host")) old.close(4001, "replaced");
      this.ctx.acceptWebSocket(ours, ["host"]);
      ours.serializeAttachment({ at: Date.now(), room: url.searchParams.get("r"), from: who(req) });
      for (const p of this.ctx.getWebSockets("phone")) tell(p, '{"t":"here"}');
    } else {
      const here = this.ctx.getWebSockets("phone").filter((w) => w.readyState === WebSocket.OPEN);
      if (here.length >= PHONES) {
        const [longest] = here.map((w) => ({ w, ...w.deserializeAttachment() })).filter((p) => !p.said && Date.now() - p.at > MUTE).sort((a, b) => a.at - b.at);
        if (!longest) return no(429, "too many phones");
        longest.w.close(4003, "silent");
      }
      const id = crypto.getRandomValues(new Uint32Array(1))[0] || 1; // (0: the computer itself)
      this.ctx.acceptWebSocket(ours, ["phone", `p${id}`]);
      ours.serializeAttachment({ id, at: Date.now(), said: 0 });
      if (!this.host()) tell(ours, '{"t":"away"}');
    }
    return new Response(null, { status: 101, webSocket: theirs });
  }

  async webSocketMessage(ws, m) {
    const at = ws.deserializeAttachment(), first = at.id !== undefined && at.said < WORDS;
    if ((typeof m === "string" ? m.length : m.byteLength) > (first ? SHORT : LONGEST) || this.tooOften(ws)) return ws.close(1008, "too much");
    if (at.id !== undefined) {
      const h = this.host();
      if (first && h) ws.serializeAttachment({ ...at, said: at.said + 1 });
      return h ? tell(h, packet(at.id, typeof m === "string" ? TEXT : BYTES, m)) : tell(ws, '{"t":"away"}');
    }
    if (typeof m === "string" || m.byteLength < 5) return;
    const id = new DataView(m).getUint32(0), kind = new Uint8Array(m)[4], data = m.slice(5);
    if (kind === CODE) return this.code(ws, at, new TextDecoder().decode(data));
    const [p] = this.ctx.getWebSockets(`p${id}`);
    if (!p) return tell(ws, packet(id, GONE, ""));
    if (kind === GONE) p.close(1000, ""); else tell(p, kind === TEXT ? new TextDecoder().decode(data) : data);
  }

  webSocketClose(ws) { this.left(ws); }
  webSocketError(ws) { this.left(ws); }
  left(ws) {
    this.often.delete(ws);
    const at = ws.deserializeAttachment();
    if (at.id !== undefined) { const h = this.host(); if (h) tell(h, packet(at.id, GONE, "")); return; }
    // the computer went, and no newer connection of it is there
    if (!this.ctx.getWebSockets("host").some((w) => w !== ws && w.readyState === WebSocket.OPEN)) for (const p of this.ctx.getWebSockets("phone")) tell(p, '{"t":"away"}');
  }

  /** The computer shows a code that begins with `start` ("": none any more). Said back: "ok", or "taken" by another one's. */
  async code(ws, at, start) {
    // (each is written down: one address does not get to do that all day. The code is still good where it is scanned)
    if (start && !(await this.env.CODES_SHOWN.limit({ key: at.from })).success) return;
    if (at.code && at.code !== start) await this.env.CODE.get(this.env.CODE.idFromName(at.code)).free(at.room);
    const ok = START.test(start) && (await this.env.CODE.get(this.env.CODE.idFromName(start)).take(at.room));
    ws.serializeAttachment({ ...at, code: ok ? start : undefined });
    if (start) tell(ws, packet(0, CODE, ok ? "ok" : "taken"));
  }

  tooOften(ws) {
    const now = Date.now(), o = this.often.get(ws);
    if (!o || now - o.since > 10_000) { this.often.set(ws, { since: now, n: 1 }); return false; }
    return ++o.n > OFTEN;
  }
}

/** The beginning of a typed code: whose it is, until it is used or old. */
export class Code extends DurableObject {
  async room() {
    const k = await this.ctx.storage.get("k");
    return k && k.until > Date.now() ? k.room : null;
  }
  async take(room) {
    const now = await this.room();
    if (now && now !== room) return false;
    await this.ctx.storage.put("k", { room, until: Date.now() + GOOD });
    await this.ctx.storage.setAlarm(Date.now() + GOOD);
    return true;
  }
  async free(room) { if ((await this.room()) === room) await this.alarm(); }
  async alarm() { await this.ctx.storage.deleteAlarm(); await this.ctx.storage.deleteAll(); }
}

/** (one that closed a moment ago throws) */
function tell(ws, m) { try { ws.send(m); } catch { /* its close comes, or came */ } }

function packet(id, kind, data) {
  const d = typeof data === "string" ? new TextEncoder().encode(data) : new Uint8Array(data), b = new Uint8Array(5 + d.length);
  new DataView(b.buffer).setUint32(0, id);
  b[4] = kind;
  b.set(d, 5);
  return b;
}
