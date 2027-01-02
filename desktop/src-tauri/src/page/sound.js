// What a page plays, taken where it makes it: the files its sounds come from, byte for byte; what its scripts make themselves as
// the recipe (tones, times, volumes, filters); and the mix of it. Unlike read.js and design.js this has to run among the page's
// own scripts, so it is put there only once somebody listens. Nothing is changed in what the page hears of itself. `$key` is a
// name of this view's own. A call or a microphone is never recorded. The page can see all of this and call it: it holds what
// the page has anyway, and nothing it says is taken as it is (web.rs, `heard`).
(() => {
  "use strict";
  const KEY = "$key"; if (Object.hasOwn(window, KEY)) return;
  // A frame of another site is let be: what is typed and played there is nothing for the page around it, and that page could ask
  // for it as well as tazuna. It is told with its address (`others`), to be opened by itself.
  for (let w = window; w !== w.parent; w = w.parent) if (!w.frameElement) return;
  const own = Object.getOwnPropertyDescriptor, now = () => performance.now(), Ctx = window.BaseAudioContext ?? window.AudioContext, KEEP = 64e6, MIX = 60, BIG = "-";
  const S = { who: Math.random().toString(36).slice(2, 10), on: false, from: 0, last: 0, loud: 0, all: [], sounds: [], presses: [], held: [], with: new Set(), mix: new Map(), kept: 0, copies: [], done: false, live: new WeakSet(), late: document.readyState !== "loading" };
  Object.defineProperty(window, KEY, { value: S });
  /** `o[k]` with something done beside it: never in its way, whatever happens there. */
  const beside = (o, k, before, after) => { const d = o && own(o, k), was = d?.value; if (typeof was !== "function") return; const f = { [k](...a) { let x; try { x = before?.(this, a); } catch { /* the page goes first */ } const r = Reflect.apply(was, this, a); try { after?.(this, a, r, x); } catch { /* the page goes first */ } return r; } }[k]; Object.defineProperty(f, "length", { value: was.length }); Object.defineProperty(o, k, { ...d, value: f }); };
  const real = AudioNode.prototype.connect, note = (e) => { if (!S.on || S.all.length >= 4000) return null; S.last = now(); e.t = S.last - S.from; S.all.push(e); return e; };

  // ── where the bytes of a sound came from ──
  const from = new WeakMap(), files = new WeakMap();
  beside(Response.prototype, "arrayBuffer", null, (r, _, p) => p.then((b) => from.set(b, r.url), () => {}));
  beside(Response.prototype, "blob", null, (r, _, p) => p.then((b) => from.set(b, r.url), () => {}));
  beside(Blob.prototype, "arrayBuffer", null, (b, _, p) => p.then((x) => from.has(b) && from.set(x, from.get(b)), () => {}));
  beside(XMLHttpRequest.prototype, "send", (x) => x.addEventListener("load", () => { if (x.responseType === "arraybuffer" || x.responseType === "blob") from.set(x.response, x.responseURL); }));
  const got = (b, f) => { if (b) files.set(b, f); };
  beside(Ctx?.prototype, "decodeAudioData", (c, a) => {
    const b = a[0]; if (!(b instanceof ArrayBuffer)) return null;
    // (taken now: decoding empties it)
    const f = { url: from.get(b) ?? "", size: b.byteLength, bytes: !S.done && S.kept + b.byteLength <= KEEP ? b.slice(0) : null }; if (f.bytes) { S.kept += b.byteLength; S.copies.push(f); }
    if (typeof a[1] === "function") { const say = a[1]; a[1] = function (x) { got(x, f); return say.apply(this, arguments); }; }
    return f;
  }, (_, __, p, f) => { if (f) p?.then?.((b) => got(b, f), () => {}); });

  // ── how it is played: the way from a source to the loudspeaker, and what is set along it ──
  // (`held`: WebKit lets go of a value's own object while its sound still plays, and its plan would go with it)
  const ways = new WeakMap(), plans = new WeakMap(), PARAMS = ["gain", "frequency", "detune", "Q", "playbackRate", "delayTime", "pan", "offset"];
  const part = AudioNode.prototype.disconnect;
  // (it has to lead somewhere to run. Not to the loudspeaker: WebKit takes a page for one that plays as long as this is there)
  const run = (m, on) => { if (m.on === on) return; m.on = on; Reflect.apply(on ? real : part, m.p, [m.end]); };
  // Blocks that are not whole. The engine tells when a block is handed over, not when it was recorded: a page that is busy gets it late,
  // and nothing is missing. It fills two by turns, so only one fetched later than a whole block has been written over meanwhile.
  const BLOCK = 16384, gaps = (m) => { const long = BLOCK / m.rate, late = m.at.map((t, i) => t - i * long), due = Math.min(...late); return late.filter((t) => t - due > long + 0.001).length; };
  const tap = (c) => {
    if (S.mix.has(c)) return S.mix.get(c);
    const p = c.createScriptProcessor(BLOCK, 2, 2), m = { p, on: false, end: c.createAnalyser(), rate: c.sampleRate, parts: [], n: 0, at: [], loud: false };
    p.onaudioprocess = (e) => {
      if (!S.on || S.live.has(c) || m.n > MIX * m.rate) return;
      m.at.push(e.playbackTime); const two = [0, 1].map((i) => new Float32Array(e.inputBuffer.getChannelData(i))); m.parts.push(two); m.n += e.inputBuffer.length;
      if (two.some((d) => d.some((v) => v > 1e-4 || v < -1e-4))) { S.loud = now(); m.loud = true; }
    };
    S.mix.set(c, m); if (!S.done) run(m, true); return m;
  };
  const ends = (n) => n instanceof AudioDestinationNode && n.context instanceof AudioContext;
  // (somebody's voice, however it came in: from then on nothing of this sound is kept)
  const voice = (n) => { const c = n.context; if (S.live.has(c) || !((window.MediaStreamAudioSourceNode && n instanceof MediaStreamAudioSourceNode) || (n instanceof MediaElementAudioSourceNode && n.mediaElement.srcObject))) return; S.live.add(c); const m = S.mix.get(c); if (m) { run(m, false); m.parts = []; S.mix.delete(c); } note({ kind: "live" }); };
  beside(AudioNode.prototype, "connect", null, (n, [to]) => { voice(n); if (!ways.has(n)) ways.set(n, new Set()); ways.get(n).add(to); if (ends(to) && !S.live.has(n.context)) Reflect.apply(real, n, [tap(n.context).p]); });
  beside(AudioNode.prototype, "disconnect", null, (n, [to]) => { if (to === undefined || typeof to === "number") ways.delete(n); else { ways.get(n)?.delete(to); if (ends(to) && S.mix.has(n.context)) Reflect.apply(part, n, [S.mix.get(n.context).p]); } });
  for (const [k, how] of [["setValueAtTime", "set"], ["linearRampToValueAtTime", "line"], ["exponentialRampToValueAtTime", "curve"], ["setTargetAtTime", "near"], ["setValueCurveAtTime", "list"]])
    beside(AudioParam.prototype, k, null, (p, a) => { if (!S.on) return; const l = plans.get(p) ?? []; if (!l.length) { plans.set(p, l); if (S.held.length < 20000) S.held.push(p); } if (l.length < 24) l.push([how, how === "list" ? a[0][a[0].length - 1] : a[0], a[1], a[2]]); });

  // (what the page set is told as it is, but for the noise of its 32 bits; what was measured here, in two or three digits)
  const round = (v, n = 6) => (Number.isFinite(v) ? String(Number(v.toPrecision(n))) : "?"), set = (s) => (s >= 60 ? secs(s) : `${Number(s.toFixed(3))} s`), secs = (s) => (s >= 60 ? `${Math.floor(s / 60)}:${String(Math.round(s % 60)).padStart(2, "0")} min` : `${round(s, s < 1 ? 2 : 3)} s`);
  /** One value along the time: "0.4 → 0.001 in 0.2 s (curve)". */
  const said = (p, at, unit = "") => {
    const l = plans.get(p); if (!l?.length) return `${round(p.value)}${unit}`;
    // (from the moment the page set it from: its clock has moved on a little by the time the sound starts)
    let t = l[0][0] === "set" && at - l[0][2] < 0.1 ? Math.min(at, l[0][2]) : at, out = ""; for (const [how, v, when, more] of l.slice(0, 8)) { const d = Math.max(0, when - t); out += !out ? `${round(v)}${unit}` : how === "set" ? `, ${round(v)}${unit} at ${set(Math.max(0, when - at))}` : how === "near" ? ` → towards ${round(v)}${unit} (${set(more ?? 0)})` : ` → ${round(v)}${unit} in ${set(d)}${how === "curve" ? " (curve)" : ""}`; t = Math.max(t, when); }
    return out + (l.length > 8 ? ", …" : "");
  };
  const way = (n, at) => {
    const out = [], seen = new Set([n]); let x = n, end = false, vol = 1;
    for (let i = 0; i < 24 && x && !end; i++) {
      const to = [...(ways.get(x) ?? [])].filter((o) => !seen.has(o)); end = to.some((o) => o instanceof AudioDestinationNode); x = to.find((o) => o instanceof AudioNode && !(o instanceof AnalyserNode)) ?? null; if (!x || end) break; seen.add(x);
      if (x instanceof GainNode) { if (plans.get(x.gain)?.length) out.push(`volume ${said(x.gain, at)}`); else vol *= x.gain.value; }
      else if (x instanceof BiquadFilterNode) out.push(`${x.type} at ${said(x.frequency, at, " Hz")}${x.Q.value !== 1 ? `, Q ${round(x.Q.value)}` : ""}`);
      else if (x instanceof DelayNode) out.push(`${set(x.delayTime.value)} later`); else if (x instanceof ConvolverNode) out.push(`room (${set(x.buffer?.duration ?? 0)})`);
      else if (x instanceof WaveShaperNode) out.push("driven"); else if (x instanceof DynamicsCompressorNode) out.push("compressed");
      else if (x instanceof StereoPannerNode) { if (x.pan.value) out.push(`pan ${round(x.pan.value)}`); } else if (!(x instanceof ChannelMergerNode || x instanceof ChannelSplitterNode)) out.push(x.constructor.name);
    }
    if (round(vol) !== "1") out.push(`volume ${round(vol)}`); return out;
  };

  // ── a sound in numbers, for a reader that cannot hear it ──
  const about = (b) => {
    const r = b.sampleRate, n = Math.min(b.length, r * 30), d = new Float32Array(n); for (let c = 0; c < b.numberOfChannels; c++) { const x = b.getChannelData(c); for (let i = 0; i < n; i++) d[i] += x[i] / b.numberOfChannels; }
    const hop = Math.max(64, Math.round(r / 200)), env = []; let peak = 0; for (let i = 0; i < n; i += hop) { let s = 0; const e = Math.min(n, i + hop); for (let j = i; j < e; j++) { s += d[j] * d[j]; const a = Math.abs(d[j]); if (a > peak) peak = a; } env.push(Math.sqrt(s / (e - i))); }
    if (peak < 1e-4) return "silent"; const db = (v) => Math.round(20 * Math.log10(v)), top = Math.max(...env), i1 = env.findIndex((v) => v > top * 0.9), i0 = env.findIndex((v) => v > top * 0.05), last = env.findLastIndex((v) => v > top * 0.05), out = [`peak ${db(peak)} dB`];
    if (b.duration < 4) { const up = ((i1 - i0) * hop) / r; out.push(up < 0.012 ? "loud at once" : `loudest after ${secs(up)}`, `faded after ${secs(((last + 1 - i0) * hop) / r)}`); }
    // the tone at a point: how well the wave repeats itself, and after how long
    const tone = (at) => { const w = Math.min(2048, n - at), lo = Math.floor(r / 4000), hi = Math.min(Math.floor(r / 50), w >> 1); if (w < 256) return null; const f = (lag) => { let a = 0, x = 0, y = 0; for (let i = 0; i < w - hi; i++) { const p = d[at + i], q = d[at + i + lag]; a += p * q; x += p * p; y += q * q; } return a / (Math.sqrt(x * y) || 1); };
      const c = []; for (let l = lo; l <= hi; l++) c.push(f(l)); let k = c.findIndex((v) => v < 0.3); if (k < 0) return null; let m = k; for (let i = k; i < c.length; i++) if (c[i] > c[m]) m = i; for (let i = k + 1; i < m; i++) if (c[i] > c[m] * 0.94 && c[i] >= c[i - 1] && c[i] >= (c[i + 1] ?? 0)) { m = i; break; } if (c[m] < 0.8) return null;
      const [p, q, s] = [c[m - 1] ?? c[m], c[m], c[m + 1] ?? c[m]], bend = p - 2 * q + s; return r / (lo + m + (bend ? (p - s) / 2 / bend : 0)); };
    const a = i0 * hop, z = Math.max(a, (last - 2) * hop), tones = b.duration < 4 ? [0.05, 0.3, 0.55, 0.8].map((k) => tone(Math.round(a + (z - a) * k))).filter(Boolean) : [];
    if (tones.length >= 2) { const [x, y] = [tones[0], tones.at(-1)]; out.push(Math.abs(x - y) / x > 0.06 ? `a tone from ${round(x, 3)} to ${round(y, 3)} Hz` : `a tone of ${round(x, 3)} Hz`); }
    else { let c = 0, k = i1 * hop, e = Math.min(n, k + 4096); for (let j = k + 1; j < e; j++) if (d[j - 1] < 0 !== d[j] < 0) c++; const h = (c * r) / 2 / Math.max(1, e - k); if (b.duration < 4) out.push(`no clear tone, ${h > 3000 ? "bright" : h > 800 ? "middle" : "dull"} (around ${round(h, 2)} Hz)`); }
    if (b.duration >= 4) { const o = env.map((v, i) => Math.max(0, v - (env[i - 1] ?? 0))), per = r / hop, sum = (l) => { let s = 0; for (let i = l; i < o.length; i++) s += o[i] * o[i - l]; return s / (o.length - l); }, zero = sum(0); let best = [0, 0]; for (let bpm = 60; bpm <= 180; bpm++) { const v = sum(Math.round((60 / bpm) * per)); if (v > best[1]) best = [bpm, v]; } if (best[1] > zero * 0.15) out.push(`about ${best[0]} beats a minute`); const q = env.reduce((s, v) => s + v * v, 0) / env.length; out.push(`on average ${db(Math.sqrt(q))} dB`); }
    return out.join(", ");
  };
  const wav = (parts, rate) => { // 24 bits: more than there is to hear, and every program reads it
    const ch = parts[0].length, n = parts.reduce((s, p) => s + p[0].length, 0), v = new DataView(new ArrayBuffer(44 + n * ch * 3)), t = (o, s) => [...s].forEach((c, i) => v.setUint8(o + i, c.charCodeAt(0)));
    t(0, "RIFF"); v.setUint32(4, 36 + n * ch * 3, true); t(8, "WAVEfmt "); v.setUint32(16, 16, true); v.setUint16(20, 1, true); v.setUint16(22, ch, true); v.setUint32(24, rate, true); v.setUint32(28, rate * ch * 3, true); v.setUint16(32, ch * 3, true); v.setUint16(34, 24, true); t(36, "data"); v.setUint32(40, n * ch * 3, true);
    let o = 44; for (const p of parts) for (let i = 0; i < p[0].length; i++) for (let c = 0; c < ch; c++) { const x = Math.round(Math.max(-1, Math.min(1, p[c][i])) * 8388607); v.setUint8(o, x & 255); v.setUint8(o + 1, (x >> 8) & 255); v.setUint8(o + 2, (x >> 16) & 255); o += 3; }
    return v.buffer; };

  // ── what is started ──
  const sound = (k, make) => { let s = S.sounds.find((x) => x.key === k); if (!s && S.sounds.length < 200) S.sounds.push((s = { id: `s${S.sounds.length + 1}`, key: k, ...make() })); return s; };
  const name = (u) => { try { return decodeURIComponent(new URL(u, location.href).pathname.split("/").pop()) || u; } catch { return u; } };
  const started = (n, a) => {
    // (a sound worked out ahead is told when it is played)
    if (!S.on || !(n.context instanceof AudioContext)) return; const at = Math.max(a[0] ?? 0, n.context.currentTime), e = { kind: "", at: n.context };
    // (told a moment later: what belongs to it is often set right after)
    note(e); setTimeout(() => {
      const w = way(n, at);
      if (n instanceof AudioBufferSourceNode) {
        const b = n.buffer; if (!b) { e.kind = "nothing"; return; } const f = files.get(b), s = sound(b, () => ({ what: f ? name(f.url) || `a sound of the page's` : "a sound its script filled in", url: f?.url ?? "", size: f?.size, f, bytes: () => f?.bytes ?? (/^https?:/.test(f?.url) ? null : b.length * b.numberOfChannels * 3 > KEEP ? BIG : wav([Array.from({ length: b.numberOfChannels }, (_, i) => b.getChannelData(i))], b.sampleRate)), long: b.duration, about: about(b) }));
        if (n.loop) w.unshift(n.loopEnd ? `loops ${round(n.loopStart)} to ${round(n.loopEnd)} s` : "loops"); const v = said(n.playbackRate, at); if (v !== "1") w.unshift(`speed ${v}`); if (n.detune?.value) w.unshift(`${round(n.detune.value)} cents`); Object.assign(e, { kind: "file", id: s?.id });
      } else { const osc = n instanceof OscillatorNode; Object.assign(e, { kind: "tone", text: osc ? `${n.type === "custom" ? "a wave of its own" : n.type} ${said(n.frequency, at, " Hz")}${n.detune.value ? `, ${round(n.detune.value)} cents` : ""}` : "a steady value" }); if (n.__end) w.push(`${set(n.__end - at)} long`); }
      e.way = w.join(", ");
    }, 60);
  };
  const ending = new WeakMap(); beside(AudioScheduledSourceNode.prototype, "start", null, started); if (own(AudioBufferSourceNode.prototype, "start")) beside(AudioBufferSourceNode.prototype, "start", null, started);
  beside(AudioScheduledSourceNode.prototype, "stop", null, (n, a) => { if (a[0]) { ending.set(n, a[0]); Object.defineProperty(n, "__end", { get: () => ending.get(n), configurable: true }); } });
  const plays = (m) => { if (!S.on) return null; if (m.srcObject) return note({ kind: "live" }); const u = m.currentSrc || m.src; if (!u) return null; const s = sound(u, () => ({ what: /^(blob|data):/.test(u) ? "a sound its script handed over" : name(u), url: u, el: m, long: m.duration })); if (S.all.some((e) => e.id === s?.id && e.el === m && S.last - S.from - e.t < 80 && now() - S.last < 80)) return null; return note({ kind: "file", id: s?.id, el: m, way: [m.muted ? "muted" : m.volume !== 1 ? `volume ${round(m.volume)}` : "", m.loop ? "loops" : "", m.playbackRate !== 1 ? `speed ${round(m.playbackRate)}` : "", m.localName === "video" ? "with a video" : ""].filter(Boolean).join(", ") }); };
  beside(HTMLMediaElement.prototype, "play", null, (m, _, p) => { const e = plays(m); if (e) p?.catch?.((x) => { if (x?.name !== "AbortError") e.not = x?.name === "NotAllowedError" ? "not played: the page has to be pressed first" : "could not be played"; }); }); addEventListener("play", (e) => { if (e.target instanceof HTMLMediaElement) plays(e.target); }, true);
  if (window.speechSynthesis) beside(SpeechSynthesis.prototype, "speak", null, (_, [u]) => note({ kind: "tone", text: `the system's voice: “${String(u.text).slice(0, 200)}”`, way: [u.voice?.name, u.rate !== 1 ? `speed ${round(u.rate)}` : "", u.pitch !== 1 ? `pitch ${round(u.pitch)}` : ""].filter(Boolean).join(", ") }));
  // (which key is told of a game, never of a field; an element of the page's own making may be one)
  const pressed = (e) => { const t = e.composedPath()[0] ?? e.target; return t?.isContentEditable || /^(?:input|textarea|select)$|-/.test(t?.localName ?? "") ? "a key" : `key ${e.key}`; };
  for (const k of ["pointerdown", "keydown"]) addEventListener(k, (e) => { if (!S.on || !e.isTrusted || e.repeat) return; const x = k === "keydown" ? pressed(e) : (e.target?.closest?.("button,a,[role=button],input") ?? e.target)?.innerText?.trim().slice(0, 40); S.presses.push([now() - S.from, x ? (k === "keydown" ? x : `press on “${x.replace(/\s+/g, " ")}”`) : "press"]); }, true);

  // ── asked by tazuna ──
  S.begin = () => { Object.assign(S, { on: true, done: false, from: now(), last: 0, loud: 0, all: [], presses: [], held: [], sounds: [] }); for (const m of S.mix.values()) { Object.assign(m, { parts: [], n: 0, at: [], loud: false }); run(m, true); } for (const m of document.querySelectorAll("audio, video")) if (!m.paused && !m.ended) plays(m); };
  /** Over: nothing is followed, copied or recorded any more. What was told can still be saved. */
  S.end = () => { const told = new Set(S.sounds.map((s) => s.f)); Object.assign(S, { on: false, done: true, held: [] }); S.copies = S.copies.filter((f) => { if (told.has(f)) return true; S.kept -= f.size; f.bytes = null; return false; }); for (const m of S.mix.values()) run(m, false); };
  addEventListener("pagehide", () => S.end());
  /** How long nothing has been heard (0: something plays), and how much was begun. */
  S.quiet = () => ({ for: S.all.some((e) => e.el && !e.el.paused && !e.el.ended && !e.not) ? 0 : S.last ? now() - Math.max(S.last, S.loud) : null, n: S.all.length });
  /** What the frames of the same site answer: each is entered in the page around it, and asked directly. */
  const frames = async (what, arg) => { for (const w of S.with) if (w.closed) S.with.delete(w); return (await Promise.all([...S.with].slice(0, 40).map(async (w) => { try { return await Promise.race([w[KEY]?.ask(what, arg), new Promise((r) => setTimeout(r, 20000))]); } catch { S.with.delete(w); return null; } }))).filter((x) => x != null).flat(); };
  if (parent !== window) parent[KEY]?.with.add(window);
  /** Frames of other sites that are more than an advertisement. */
  const others = () => [...document.querySelectorAll("iframe")].filter((f) => { const r = f.getBoundingClientRect(); return !f.contentDocument && /^https?:/.test(f.src) && r.width >= 400 && r.height >= 300; }).slice(0, 3).map((f) => f.src);
  const heard = async () => {
    S.on = false; await new Promise((r) => setTimeout(r, 80));
    // (what a script starts before anybody pressed something waits in some engines, and nobody hears it)
    for (const e of S.all) if (e.at?.state === "suspended" && !S.mix.get(e.at)?.n) e.not ??= "not played: the page has to be pressed first";
    // (what an element plays is a file: read once more where the site lets its page, to say what it is like. Not an hour of it:
    // unpacked it is ten times its size and more)
    for (const s of S.sounds.filter((s) => s.el).slice(0, 12)) try { if (s.el.duration >= 900) throw 0; const b = await (await fetch(s.url, { signal: AbortSignal.timeout(4000) })).arrayBuffer(); if (b.byteLength > 32e6) throw 0; const f = b.slice(0), x = await new OfflineAudioContext(1, 1, 44100).decodeAudioData(b); Object.assign(s, { about: about(x), long: x.duration, size: f.byteLength, bytes: () => f }); } catch { s.long = Number.isFinite(s.el.duration) ? s.el.duration : s.long; }
    const mix = [...S.mix.values()]; return { who: S.who, zero: performance.timeOrigin + S.from, sounds: S.sounds.map((s) => ({ id: s.id, what: s.what, url: /^https?:/.test(s.url ?? "") ? s.url : "", size: s.size, long: s.long, about: s.about })), all: S.all.filter((e) => e.kind).map(({ t, kind, id, text, way, not }) => ({ t, kind, id, text, way, not })), presses: S.presses.slice(-2000), late: S.late, others: others(), mix: mix.filter((m) => m.loud).map((m) => ({ secs: m.n / m.rate, holes: gaps(m) })) };
  };
  const b64 = (b) => { const u = new Uint8Array(b); let s = ""; for (let i = 0; i < u.length; i += 32766) s += btoa(String.fromCharCode(...u.subarray(i, i + 32766))); return s; };
  S.ask = async (what, arg) => {
    if (what === "begin") { S.begin(); await frames(what); return true; }
    if (what === "end") { S.end(); await frames(what); return true; }
    if (what === "quiet") return [S.quiet(), ...(await frames(what))];
    // (none: listened to once, and over)
    if (what === "heard") return S.done ? [] : [await heard(), ...(await frames(what))];
    if (what === "bytes") { // arg: [whose, "s1" or "mix0", the first of its recordings]; "": none, "-": more than is handed over
      if (arg[0] !== S.who) return (await frames(what, arg)).find((x) => x) ?? "";
      const k = /^mix(\d+)$/.exec(arg[1]), m = k && [...S.mix.values()].filter((m) => m.loud)[+k[1]], b = m ? wav(m.parts, m.rate) : S.sounds.find((s) => s.id === arg[1])?.bytes?.(); return !b ? "" : b === BIG || b.byteLength > KEEP ? BIG : b64(b);
    }
  };
  if ($begin) S.begin();
})();
