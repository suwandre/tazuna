// Speaking instead of typing: what is said into the microphone, written down by the model picked for it (Settings, Models by job).
// The page records it as those models hear it, 16,000 samples a second of one channel, and it leaves the page only when the
// words are asked for: to this computer's core (src-tauri `dictate`), which sends it to that model and keeps nothing.
import { core, inTauri } from "./tazuna";

export type Mic = {
  /** how loud it is right now, 0 to 1 */ level: () => number;
  /** ends it: the words that were said. Asked again after an error, for the same recording */ text: () => Promise<string>;
  /** ends it, and nothing of it is kept or sent */ drop: () => void };

const RATE = 16_000;
/** One message, in seconds: longer than that is a recording of its own, to be attached. */
export const LONGEST = 600;

/** Who records: this app's own window, or the stand-in of the clickable preview. Undefined: nobody (a phone's page). */
export const recorder = (): (() => Promise<Mic>) | undefined => (window as { __MIC__?: () => Promise<Mic> }).__MIC__ ?? (inTauri ? () => listen((wav) => core.dictate(wav)) : undefined);

const NO: Record<string, string> = {
  NotAllowedError: "tazuna may not use the microphone. Allow it in the system’s settings, under Privacy.", NotFoundError: "No microphone was found.",
  NotReadableError: "The microphone does not answer. Another program may have it.", OverconstrainedError: "No microphone was found." };

/** The microphone, from now on. `write`: a WAV to its words. */
export async function listen(write: (wav: Uint8Array) => Promise<string>): Promise<Mic> {
  if (!navigator.mediaDevices?.getUserMedia) throw new Error("This system’s page engine has no microphone for tazuna.");
  const stream = await navigator.mediaDevices.getUserMedia({ audio: { channelCount: 1, echoCancellation: false, noiseSuppression: true, autoGainControl: true } }).catch((e: DOMException) => { throw new Error(NO[e.name] ?? `The microphone could not be opened: ${e.message || e.name}`); });
  // (at that rate already, where the engine does it; else made so below)
  let ctx: AudioContext; try { ctx = new AudioContext({ sampleRate: RATE }); } catch { ctx = new AudioContext(); }
  const parts: Float32Array[] = [], from = ctx.createMediaStreamSource(stream), ear = ctx.createAnalyser(), take = ctx.createScriptProcessor(4096, 1, 1), now = new Float32Array(1024);
  let long = 0, ended = false, next: (() => void) | null = null, wav: Uint8Array | null = null;
  ear.fftSize = 1024;
  take.onaudioprocess = (e) => { if (ended) return; if (long < LONGEST * ctx.sampleRate) { const d = new Float32Array(e.inputBuffer.getChannelData(0)); parts.push(d); long += d.length; } next?.(); };
  from.connect(ear); from.connect(take); take.connect(ctx.destination);
  void ctx.resume();
  const end = () => { if (ended) return; ended = true; take.onaudioprocess = null; from.disconnect(); take.disconnect(); for (const t of stream.getTracks()) t.stop(); void ctx.close(); };
  return {
    level: () => { ear.getFloatTimeDomainData(now); let s = 0; for (const v of now) s += v * v; return Math.min(1, Math.sqrt(Math.sqrt(s / now.length)) * 1.9); },
    text: async () => {
      if (!wav) {
        // (the piece that is being filled holds the last word)
        if (!ended) await new Promise<void>((r) => { const t = setTimeout(r, 700); next = () => { clearTimeout(t); r(); }; });
        end(); wav = wavOf(parts, ctx.sampleRate); parts.length = 0;
      }
      return write(wav);
    },
    drop: () => { end(); parts.length = 0; wav = null; } };
}

/** The samples as a WAV of 16 bits, at 16,000 a second. */
export function wavOf(parts: Float32Array[], rate: number): Uint8Array {
  const all = new Float32Array(parts.reduce((n, p) => n + p.length, 0)); let at = 0;
  for (const p of parts) { all.set(p, at); at += p.length; }
  // (each is the middle of those it stands for: what is too high to be heard at the lower rate would hiss)
  const step = rate / RATE, n = Math.floor(all.length / step), b = new Uint8Array(44 + n * 2), v = new DataView(b.buffer);
  const word = (o: number, t: string) => [...t].forEach((c, i) => v.setUint8(o + i, c.charCodeAt(0)));
  word(0, "RIFF"); v.setUint32(4, 36 + n * 2, true); word(8, "WAVEfmt "); v.setUint32(16, 16, true); v.setUint16(20, 1, true); v.setUint16(22, 1, true); v.setUint32(24, RATE, true); v.setUint32(28, RATE * 2, true); v.setUint16(32, 2, true); v.setUint16(34, 16, true); word(36, "data"); v.setUint32(40, n * 2, true);
  for (let i = 0; i < n; i++) { const a = Math.floor(i * step), z = Math.max(a + 1, Math.floor((i + 1) * step)); let s = 0; for (let j = a; j < z; j++) s += all[j]; v.setInt16(44 + i * 2, Math.round(Math.max(-1, Math.min(1, s / (z - a))) * 32767), true); }
  return b;
}

/** What was said, put where the caret stood: apart from the word before it and the one after. */
export function spoken(text: string, at: [number, number], said: string): { text: string; at: number } {
  const t = said.trim(), before = text.slice(0, at[0]), after = text.slice(at[1]);
  if (!t) return { text, at: at[1] };
  const put = `${before && !/\s$/.test(before) ? " " : ""}${t}${after && !/^[\s.,;:!?)]/.test(after) ? " " : ""}`;
  return { text: before + put + after, at: before.length + put.length };
}

/** A check: `npx tsx -e 'import("./src/lib/mic.ts").then(m => m.demo())'`. */
export function demo() {
  const is = (got: unknown, want: unknown) => { if (JSON.stringify(got) !== JSON.stringify(want)) throw new Error(`mic: ${JSON.stringify(got)}`); };
  is(spoken("", [0, 0], " Fix it. "), { text: "Fix it.", at: 7 });
  is(spoken("Please", [6, 6], "fix it"), { text: "Please fix it", at: 13 });
  is(spoken("Please now", [6, 6], "fix it"), { text: "Please fix it now", at: 13 });
  is(spoken("a WRONG b", [2, 7], "right"), { text: "a right b", at: 7 });
  is(spoken("a, b", [1, 1], "x"), { text: "a x, b", at: 3 });
  is(spoken("as it was", [3, 3], "  "), { text: "as it was", at: 3 });
  const w = (parts: number[][], rate: number) => { const b = wavOf(parts.map((p) => new Float32Array(p)), rate), v = new DataView(b.buffer); return [b.length, v.getUint32(24, true), v.getUint32(40, true), ...Array.from({ length: (b.length - 44) / 2 }, (_, i) => v.getInt16(44 + i * 2, true))]; };
  is(w([[0, 0.5], [-1, 2]], 16_000), [52, 16_000, 8, 0, 16384, -32767, 32767]);
  is(w([[0.5, 0.5, 0.5, -0.5, -0.5, -0.5, 1]], 48_000), [48, 16_000, 4, 16384, -16383]);
  is(w([], 48_000), [44, 16_000, 0]);
  console.log("mic ok");
}
