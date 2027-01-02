// Pictures, music and recordings. The foxes stand in the page; the tune is made here, by plucked strings that are worked out as it is asked for; the
// recording's lines come one after the other.
import { $, $$, calm, inSight, make, onSight, wait } from "../shared.ts";

/** The tune: [when, how high (steps from the A below middle C), how loud], a minor scale of five notes, slow. */
const NOTES: [number, number, number][] = [[0, -12, 1], [0, 0, 0.8], [0.5, 3, 0.55], [1, 7, 0.6], [1.5, 12, 0.7], [2, 10, 0.5], [2.5, 7, 0.45], [3, -5, 0.9], [3, 2, 0.6], [3.5, 7, 0.5], [4, 10, 0.55], [4.5, 14, 0.7], [5, 12, 0.5], [5.5, 10, 0.45], [6, -9, 0.95], [6, 3, 0.65], [6.5, 7, 0.5], [7, 12, 0.6], [7.5, 15, 0.75], [8, 14, 0.5], [8.5, 10, 0.45], [9, -12, 1], [9, 0, 0.7], [9.5, 7, 0.5], [10, 12, 0.6], [10.75, 19, 0.65], [11.5, 24, 0.5]], LONG = 15, BARS = 56;

export function makes() {
  // the pictures: one is picked, and goes into the project
  const foxes = $$<HTMLButtonElement>(".foxes button"), draws = $(".draws"), under = $(".draws .under"), pick = (b: HTMLButtonElement) => { foxes.forEach((x) => { x.ariaChecked = String(x === b); x.tabIndex = x === b ? 0 : -1; }); draws.classList.add("picked"); $("span", under).textContent = `art/fox-${foxes.indexOf(b) + 1}.png`; $("b", under).hidden = false; };
  foxes.forEach((b, i) => { b.tabIndex = i ? -1 : 0; b.style.setProperty("--i", String(i)); b.addEventListener("click", () => pick(b)); b.addEventListener("keydown", (e) => { const d = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key]; if (!d) return; e.preventDefault(); const n = foxes[(i + d + foxes.length) % foxes.length]; n.focus(); pick(n); }); });

  // the tune
  const tune = $(".tune"), play = $<HTMLButtonElement>("button", tune), loud = Array.from({ length: BARS }, (_, i) => { const t = ((i + 0.5) / BARS) * LONG; return NOTES.reduce((n, [at, , v]) => n + (t >= at - 0.1 ? v * Math.exp(-(t - at) * 1.5) : 0), 0); }), most = Math.max(...loud), bars = loud.map((v, i) => { const b = make("i"); b.style.setProperty("--v", (0.08 + 0.92 * (v / most)).toFixed(3)); b.style.setProperty("--i", String(i)); return b; }); $(".bars", tune).append(...bars);
  let stop: (() => void) | null = null; const mark = (t: number) => bars.forEach((b, i) => b.classList.toggle("gone-by", t >= 0 && i / BARS <= t));
  /** A plucked string after Karplus and Strong: a burst of noise that goes round and round and loses its edge. */
  const strings = (ctx: AudioContext) => {
    const rate = ctx.sampleRate, buffer = ctx.createBuffer(2, rate * LONG, rate), sides = [buffer.getChannelData(0), buffer.getChannelData(1)]; let seed = 7; const noise = () => { seed = (seed * 16807) % 2147483647; return (seed / 2147483647) * 2 - 1; };
    for (const [at, high, v] of NOTES) { const size = rate / (220 * 2 ** (high / 12)), n = Math.floor(size), ring = new Float32Array(n); let soft = 0; for (let i = 0; i < n; i++) ring[i] = soft = soft * 0.62 + noise() * 0.38; const from = Math.floor(at * rate), to = Math.min(rate * LONG, from + rate * 5), pan = 0.5 + Math.max(-0.3, Math.min(0.3, high / 50)); for (let i = from, k = 0; i < to; i++, k = (k + 1) % n) { const a = ring[k], b = ring[(k + 1) % n]; ring[k] = (a * 0.52 + b * 0.48) * 0.9985; const s = a * v * 0.6 * Math.min(1, (to - i) / rate); sides[0][i] += s * (1 - pan); sides[1][i] += s * pan; } }
    return buffer;
  };
  const room = (ctx: AudioContext) => { const n = ctx.sampleRate * 2.4, b = ctx.createBuffer(2, n, ctx.sampleRate); for (let c = 0; c < 2; c++) { const s = b.getChannelData(c); for (let i = 0; i < n; i++) s[i] = (Math.random() * 2 - 1) * (1 - i / n) ** 3.2; } return Object.assign(ctx.createConvolver(), { buffer: b }); };
  play.addEventListener("click", () => {
    if (stop) return stop(); const ctx = new AudioContext(), from = ctx.createBufferSource(), dry = ctx.createGain(), wet = ctx.createGain(), hall = room(ctx), tone = ctx.createBiquadFilter(); from.buffer = strings(ctx); tone.type = "lowpass"; tone.frequency.value = 4200; dry.gain.value = 0.85; wet.gain.value = 0.2; from.connect(tone); tone.connect(dry).connect(ctx.destination); tone.connect(hall).connect(wet).connect(ctx.destination); from.start(); const began = ctx.currentTime; let frame = 0;
    const name = (on: boolean) => { tune.classList.toggle("sounds", on); play.ariaLabel = on ? "Stop the tune" : "Play the tune"; }; name(true);
    stop = () => { cancelAnimationFrame(frame); stop = null; name(false); mark(-1); void ctx.close(); }; const go = () => { const t = (ctx.currentTime - began) / LONG; if (t >= 1 || !inSight(tune)) return stop?.(); mark(t); frame = requestAnimationFrame(go); }; go();
  });

  // the recording
  const rows = $$(".hears li");
  if (!calm.matches) { rows.forEach((l) => l.classList.add("unheard")); onSight($(".hears"), async () => { for (const l of rows) { await wait(520); l.classList.remove("unheard"); } }); }
}
