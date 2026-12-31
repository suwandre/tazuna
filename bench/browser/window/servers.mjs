// What the window's checks talk to: a small site (4871), a site with more on it (4892), and a stand-in for a model (4872) that
// says and does what its script has, one step for each result it has seen. What the model is sent is kept, a line each.
import { appendFileSync, readFileSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { site } from "../site.mjs";

const SAYS = {
  shop: [
    ["I'll open the shop.", { for: "look at the shop", do: [{ do: "open", on: "localhost:4871" }] }],
    [null, { for: "put it in the cart and take a picture", do: [{ do: "click", on: 1 }, { do: "type", on: "5", text: "Ada" }, { do: "look" }] }],
    [null, { for: "remove it again", do: [{ do: "click", on: "Delete" }] }],
    [null, { do: [{ do: "open", on: "localhost:4871/nowhere-9.html" }, { do: "click", on: 77 }, { do: "read" }] }],
    ["Done: it is out of the cart.", null]],
  slow: [["Waiting there.", { for: "wait for a word", do: [{ do: "open", on: "localhost:4871/second.html" }, { do: "wait", text: "never there", ms: 25000 }] }], ["Not there.", null]],
  site: [[null, { do: [{ do: "open", on: "example.com" }] }], ["Read it.", null]],
  login: [[null, { for: "sign in", do: [{ do: "open", on: "localhost:4871/login.html" }, { do: "login" }] }], ["You are in.", null]],
  hear: [
    [null, { for: "hear what the page plays", do: [{ do: "open", on: "localhost:4871/sound.html" }, { do: "listen" }, { do: "click", on: "Click" }, { do: "click", on: "Tone" }] }],
    [null, { for: "keep the sounds", do: [{ do: "save", files: ["s1", "heard"], text: "assets" }] }],
    ["The click is in `assets/click.wav`, all of it in `assets/heard.wav`.", null]],
  ears: [
    [null, { for: "record what the page plays", do: [{ do: "open", on: "localhost:4871/sound.html" }, { do: "listen" }, { do: "click", on: "Tone" }] }],
    [null, { tool: "hear", path: "heard", question: "Does the tone fall?" }],
    [null, { tool: "hear", path: "heard-7" }],
    ["The tone falls, as it should.", null]],
  page: [
    [null, { tool: "write", path: "report.html", content: '<!doctype html><title>Sales</title><link rel=stylesheet href=look/a.css><h1>Week 52</h1><script type=module src=look/a.js></script>' }],
    ["The week is in `report.html`.", null]],
  // (this shop's own address, and one of its pages in a second link)
  links: [["The shop runs at http://localhost:4871/ and [signs in here](http://127.0.0.1:4871/login.html).", null]],
  chime: [["Here it is:\n\n![Two notes](out/chime.wav)\n\nThe slower one is in `out/slow chime.wav`.", null]],
  redo: [[null, { tool: "edit", path: "report.html", old: "Week 52", new: "Week 53" }], ["Done: `report.html` has the new week.", null]],
  save: [[null, { for: "save the sound", do: [{ do: "open", on: "localhost:4871" }, { do: "design" }, { do: "save", files: ["/a.mp3"], text: "assets" }] }], ["Saved it.", null]],
};
const flat = (c) => (typeof c === "string" ? c : (c ?? []).map((p) => p.text ?? (/image/.test(p.type ?? "") ? "[picture]" : "")).join(" ")), first = (m) => flat(m.content).trim().split(/\s/)[0].toLowerCase();

const model = (log) => createServer(async (q, r) => {
  const json = (o) => { const b = JSON.stringify(o); r.writeHead(200, { "content-type": "application/json", "content-length": Buffer.byteLength(b) }); r.end(b); };
  if (q.method === "GET") return json({ object: "list", data: [{ id: "stand-in", object: "model", context_length: 200000 }] });
  let b = ""; for await (const c of q) b += c; b = JSON.parse(b);
  // (who listens for it, asked with a recording: what came along is kept by its size, a WAV or not)
  const sound = Array.isArray(b.messages?.[0]?.content) && b.messages[0].content.find((c) => c.type === "input_audio")?.input_audio;
  if (sound) {
    const w = Buffer.from(sound.data, "base64"); appendFileSync(log, JSON.stringify({ heard: { wav: w.toString("latin1", 0, 4) === "RIFF", rate: w.readUInt32LE(24), secs: (w.length - 44) / 2 / w.readUInt32LE(24), asks: b.messages[0].content[0].text }, tools: [], last: [] }) + "\n");
    return json({ id: "x", choices: [{ index: 0, message: { role: "assistant", content: "0.1 s: A buzzy tone that falls quickly.\n\n**Answer:** Yes, it falls." }, finish_reason: "stop" }], usage: { prompt_tokens: 100, completion_tokens: 20, total_tokens: 120 } });
  }
  const ms = b.messages ?? []; appendFileSync(log, JSON.stringify({ home: JSON.stringify(ms[0]).match(/home-\w+/)?.[0], tools: (b.tools ?? []).map((t) => t.function.name), last: ms.slice(-3) }) + "\n");
  const at = ms.findLastIndex((m) => m.role === "user" && first(m) in SAYS), script = at < 0 ? [["Hello.", null]] : SAYS[first(ms[at])], [say, does] = script[Math.min(ms.slice(at).filter((m) => m.role === "tool").length, script.length - 1)];
  const delta = { role: "assistant", content: say ?? "", ...(does ? { tool_calls: [{ index: 0, id: `c${ms.length}`, type: "function", function: { name: does.tool ?? "browser", arguments: JSON.stringify({ ...does, tool: undefined }) } }] } : {}) }, usage = { prompt_tokens: 1000, completion_tokens: 20, total_tokens: 1020 }, finish_reason = does ? "tool_calls" : "stop";
  if (!b.stream) return json({ id: "x", choices: [{ index: 0, message: delta, finish_reason }], usage });
  r.writeHead(200, { "content-type": "text/event-stream" }); for (const e of [{ id: "x", choices: [{ index: 0, delta, finish_reason: null }] }, { id: "x", choices: [{ index: 0, delta: {}, finish_reason }], usage }]) r.write(`data: ${JSON.stringify(e)}\n\n`); r.end("data: [DONE]\n\n");
});

/** A sound of its own, as a file: `hz` for `secs`, each `every` of them a new stroke that fades. */
const wav = (hz, secs, every = secs) => {
  const rate = 44100, n = Math.round(rate * secs), b = Buffer.alloc(44 + n * 2); b.write("RIFF"); b.writeUInt32LE(36 + n * 2, 4); b.write("WAVEfmt ", 8); b.writeUInt32LE(16, 16); b.writeUInt16LE(1, 20); b.writeUInt16LE(1, 22); b.writeUInt32LE(rate, 24); b.writeUInt32LE(rate * 2, 28); b.writeUInt16LE(2, 32); b.writeUInt16LE(16, 34); b.write("data", 36); b.writeUInt32LE(n * 2, 40);
  for (let i = 0; i < n; i++) b.writeInt16LE(Math.round(Math.sin((2 * Math.PI * hz * i) / rate) * Math.exp(-((i / rate) % every) * 20) * 16000), 44 + i * 2); return b;
};
export const SOUNDS = { "click.wav": wav(880, 0.25), "theme.wav": wav(220, 8, 0.5) };

const shop = () => createServer((q, r) => {
  const p = new URL(q.url, "http://x").pathname, name = p === "/" || p.startsWith("/route/") ? "index.html" : p.slice(1);
  if (SOUNDS[name]) { // (in parts, where they are asked for: WebKit plays nothing else)
    const all = SOUNDS[name], g = /bytes=(\d+)-(\d*)/.exec(q.headers.range ?? ""), h = { "content-type": "audio/wav", "accept-ranges": "bytes" }; if (!g) { r.writeHead(200, { ...h, "content-length": all.length }); return r.end(all); }
    const z = g[2] ? Math.min(+g[2], all.length - 1) : all.length - 1; r.writeHead(206, { ...h, "content-length": z + 1 - g[1], "content-range": `bytes ${g[1]}-${z}/${all.length}` }); return r.end(all.subarray(+g[1], z + 1));
  }
  if (name === "a.mp3") { r.writeHead(200, { "content-type": "audio/mpeg" }); return r.end("ID3 not"); }
  // (what stays: a cookie and a line in the page's storage; a file to load down; a small window that answers its page)
  const html = (t, h = {}) => { r.writeHead(200, { "content-type": "text/html", ...h }); r.end(`<!doctype html><title>${name}</title><p id=log>${t}`); }, who = q.headers.cookie?.match(/who=(\w+)/)?.[1] ?? "nobody";
  if (name === "in") return html(`<script>localStorage.setItem("k", "kept")</script>signed in`, { "set-cookie": "who=ada; Path=/; Max-Age=86400" });
  if (name === "who") return html(`<script>document.write("${who} " + (localStorage.getItem("k") ?? "empty"))</script>`);
  if (name === "pack.zip") { r.writeHead(200, { "content-type": "application/zip", "content-disposition": "attachment; filename=pack.zip" }); return r.end("PK not"); }
  if (name === "desk.html") return html(`nothing yet</p><button onclick="open('/small.html','s','width=320,height=240')">Sign in with a small window</button> <a href="/pack.zip">Get the pack</a><script>addEventListener("message", (e) => (log.textContent = e.data))</script>`);
  if (name === "small.html") return html(`<script>setTimeout(() => { opener?.postMessage("the small one said " + !!opener, "*"); close(); }, 400)</script>`);
  if (!["index.html", "frame.html", "login.html", "second.html", "wall.html", "consent.html", "sound.html", "tone.html", "foe.html"].includes(name)) { r.writeHead(404, { "content-type": "text/html" }); return r.end("<!doctype html><title>Not found</title><h1>Not found</h1>"); }
  r.writeHead(200, { "content-type": "text/html" }); r.end(readFileSync(new URL(`pages/${name}`, import.meta.url)));
});

/** All of them, on this computer alone ("localhost" is one of two addresses, by system). */
export async function serve(log) {
  writeFileSync(log, ""); const up = [];
  for (const [make, port] of [[shop, 4871], [() => model(log), 4872], [site, 4892]]) for (const host of ["127.0.0.1", "::1"]) { const s = make(); await new Promise((ok, no) => { s.once("error", (e) => (host === "::1" ? ok() : no(e))); s.listen(port, host, ok); }); up.push(s); }
  return { close: () => up.forEach((s) => { s.close(); s.closeAllConnections?.(); }) };
}
