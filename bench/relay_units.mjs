// What the relay lets strangers do (relay/worker.js), on a stand-in runtime with a clock of its own: in a moment, for nothing.
// End to end with the real one: relay_check.mjs.
//
//     node bench/relay_units.mjs
import fs from "node:fs";

let now = 1_800_000_000_000, wrong = 0, writes = 0;
Date.now = () => now;
const ok = (what, good, said = "") => { if (!good) wrong++; console.log(`${good ? "ok   " : "WRONG"} ${what}${good ? "" : `   ${JSON.stringify(said)}`}`); };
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
const code = fs.readFileSync(new URL("../relay/worker.js", import.meta.url), "utf8").replace(/^import \{ DurableObject \}.*$/m, "class DurableObject { constructor(ctx, env) { this.ctx = ctx; this.env = env; } }\nexport { who };");
const { Room, Code, who, default: site } = await import(`data:text/javascript,${encodeURIComponent(code)}`);

const codes = new Map(), limits = new Map();
const store = () => { const m = new Map(); return { storage: { get: async (k) => m.get(k), put: async (k, v) => { writes++; m.set(k, v); }, setAlarm: async () => { writes++; }, deleteAlarm: async () => {}, deleteAll: async () => { writes++; m.clear(); } } }; };
/** So many in a minute for each key, as Cloudflare counts. */
const limit = (most) => ({ limit: async ({ key }) => { const k = `${most} ${key} ${Math.floor(now / 60_000)}`, n = (limits.get(k) ?? 0) + 1; limits.set(k, n); return { success: n <= most }; } });
const env = { CODES_SHOWN: limit(6), CODE: { idFromName: (n) => n, get: (n) => { if (!codes.has(n)) codes.set(n, new Code(store(), {})); return codes.get(n); } } };
const room = () => {
  const all = [], ctx = { setWebSocketAutoResponse() {}, acceptWebSocket: (w, t) => all.push([w, t]), getWebSockets: (t) => all.filter(([w, x]) => w.readyState === 1 && x.includes(t)).map(([w]) => w), getWebSocketAutoResponseTimestamp: () => null };
  const r = new Room(ctx, env), id = "a".repeat(22);
  return { r, open: async (p, ip = "1.2.3.4") => { const got = await r.fetch({ url: `https://relay${p}?r=${id}`, headers: new Headers({ "CF-Connecting-IP": ip }) }); return got.status === 101 ? all.at(-1)[0] : got.status; } };
};
const text = (n) => "x".repeat(n);

{
  const { r, open } = room(), host = await open("/host"), mute = [];
  for (let i = 0; i < 8; i++) mute.push(await open("/ws"));
  ok("eight phones at once", (await open("/ws")) === 429);
  await r.webSocketMessage(mute[0], text(100));
  now += 21_000;
  const ninth = await open("/ws");
  ok("the one silent for longest makes room", typeof ninth === "object" && mute[1].closed === 4003 && mute.filter((w) => w.closed).length === 1, mute.map((w) => w.closed));
  await r.webSocketMessage(ninth, text(4097));
  ok("a stranger's first words are short", ninth.closed === 1008 && host.sent.length === 1, [ninth.closed, host.sent.length]);
  const known = mute[0];
  await r.webSocketMessage(known, text(100));
  await r.webSocketMessage(known, text(200_000));
  ok("a phone that came in sends what it likes", !known.closed && host.sent.length === 3, [known.closed, host.sent.length]);
}
{
  // somebody who knows the room (a phone that was taken off the list) speaks on eight connections while the computer is away
  const { r, open } = room(), held = [];
  for (let i = 0; i < 8; i++) { const s = await open("/ws", "6.6.6.6"); await r.webSocketMessage(s, "x"); await r.webSocketMessage(s, "x"); held.push(s); }
  ok("nobody is sent away at once", (await open("/ws", "1.1.1.1")) === 429);
  now += 21_000;
  const mine = await open("/ws", "1.1.1.1"), host = await open("/host");
  ok("they hold no place for good", typeof mine === "object" && held.filter((s) => s.closed).length === 1, [typeof mine, held.map((s) => s.closed)]);
  ok("and say nothing long before the computer heard them", (await r.webSocketMessage(held[1], text(5000)), held[1].closed) === 1008 && !host.sent.length, [held[1].closed, host.sent.length]);
  await r.webSocketMessage(mine, "x");
  now += 21_000;
  for (let i = 0; i < 6; i++) await open("/ws", "6.6.6.6");
  ok("a phone the computer talks with keeps its place", !mine.closed && host.sent.length === 1, [mine.closed, host.sent.length]);
}
{
  const { r, open } = room(), host = await open("/host", "2001:db8:1:2:3:4:5:6"), other = room(), next = await other.open("/host", "2001:db8:1:2::9");
  const say = (s) => { const b = new Uint8Array(5 + s.length); b[4] = 3; b.set(new TextEncoder().encode(s), 5); return b.buffer; };
  for (let i = 0; i < 590; i++) await r.webSocketMessage(host, say(i % 2 ? "AAAA" : "BBBB"));
  ok("codes are written down a few times a minute", writes < 40 && !host.closed, writes);
  const before = writes;
  await other.r.webSocketMessage(next, say("CCCC"));
  ok("whatever address of its network it comes from", writes === before);
  now += 60_000;
  await other.r.webSocketMessage(next, say("CCCC"));
  ok("and a minute later again", writes > before && (await env.CODE.get("CCCC").room()) !== null);
}
{
  const mine = "A".repeat(22), seen = [], e = (ROOMS) => ({ ROOMS, OPENED: limit(120), ROOM: { idFromName: (n) => n, get: (n) => ({ fetch: async () => { seen.push(n); return new Response("in"); } }) } });
  const ask = async (env, r) => (await site.fetch({ url: `https://relay/ws?r=${r}`, headers: new Headers({ Upgrade: "websocket", "CF-Connecting-IP": "9.9.9.9" }) }, env)).status, list = e(`${"B".repeat(22)}, ${mine}`);
  ok("a relay with a list serves those computers alone", (await ask(list, mine)) === 200 && (await ask(list, "C".repeat(22))) === 403 && (await ask(e(undefined), "C".repeat(22))) === 200 && seen.join() === `${mine},${"C".repeat(22)}`, seen);
}
const from = (ip) => who({ headers: new Headers({ "CF-Connecting-IP": ip }) });
ok("one home is one address", from("2001:db8::1") === from("2001:0db8:0:0:ffff::2") && from("2001:db8:0:1::1") !== from("2001:db8::1") && from("::1") === "0:0:0:0" && from("10.1.2.3") === "10.1.2.3", [from("2001:db8::1"), from("2001:0db8:0:0:ffff::2"), from("::1")]);
console.log(wrong ? `${wrong} wrong` : "all right");
process.exit(wrong ? 1 : 0);
