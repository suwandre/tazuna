// What a model that can hear wrote down of a recording for one that cannot (the core's `hear` tool: src/hear.rs), read from
// the text the agent got: the window shows exactly that and asks nothing again.
//   Heard by GPT-6.3 Astra through Antseed, $0.007. It can mishear a detail; what is measured is exact.
//   Measured: 4.5 s, peak -8 dB, average -22 dB, sound at 0.5 to 0.6, 1.5 to 1.6 and 3 to 3.1 s
//   0.5 s: A short, clear beep.

export const isHear = (name: string) => /^(mcp__\w+?__)?hear$/.test(name);

/** What the browser recorded, by the name the agent has for it, not a file here (src/browse.rs, `is_recorded`). */
export const pageSound = (path: unknown) => typeof path === "string" && /^(heard(-\d{1,4})?|s\d{1,4})$/.test(path);
export const PAGE_SOUND = "the page's recording";

/** One line of what was heard: when it begins, where it says so. */
export type HeardLine = { at?: number; text: string };
export type HeardText = { by?: string; via?: string; cost?: string; measured: string[]; secs?: number; lines: HeardLine[] };

const seconds = (s: string) => { const m = /^(\d+):(\d\d(?:\.\d+)?)$/.exec(s); return m ? Number(m[1]) * 60 + Number(m[2]) : Number(s); };

export function heardOf(result: string): HeardText {
  const out: HeardText = { measured: [], lines: [] };
  for (const raw of result.split("\n")) {
    const l = raw.trim(); let m;
    if (!l) continue;
    if (!out.by && (m = /^Heard by (.+?)(?: through (.+?))?(?:, (\$[\d.]+|free))?\. /.exec(`${l} `))) { [out.by, out.via, out.cost] = [m[1], m[2], m[3]]; continue; }
    if (!out.measured.length && (m = /^Measured: (.+)$/.exec(l))) { out.measured = m[1].split(/, (?=[a-z\d])/).map((x) => x.trim()); const s = /^(?:(\d+):(\d\d)|([\d.]+) s)/.exec(m[1]); if (s) out.secs = s[3] ? Number(s[3]) : Number(s[1]) * 60 + Number(s[2]); continue; }
    if ((m = /^(\d+:\d\d(?:\.\d+)?|\d+(?:\.\d+)?)\s*s?: (.+)$/.exec(l))) out.lines.push({ at: seconds(m[1]), text: m[2] });
    else out.lines.push({ text: l });
  }
  return out;
}

export const HEARD = "Listened to";
export const HEARD_NOW: Record<string, string> = { [HEARD]: "Listening to" };
export const HEARD_WAIT: Record<string, string> = { [HEARD]: "Listen to" };
/** Its length, beside the row. */
export function heardLong(result: string): string | undefined {
  const s = heardOf(result).secs;
  return s === undefined ? undefined : s < 60 ? `${s} s` : `${Math.floor(s / 60)}:${String(Math.round(s % 60)).padStart(2, "0")}`;
}
/** The line that is being heard at `t`: the last one that has begun. */
export const lineAt = (lines: HeardLine[], t: number) => lines.reduce((k, l, i) => (l.at !== undefined && l.at <= t + 0.03 ? i : k), -1);

/** Who can listen (Settings): a model of one of your providers, what one recording costs there (dollars, ten seconds of it),
 * and what became of the test sound it was played. */
export type EarRoute = { id: string; name: string; via: string; price?: number | null; tried?: "heard" | "silent" | "wrong" | "failed" | null; why?: string | null;
  /** how many of the details of tazuna's own test it got right */ score?: [number, number] | null };
export type Ears = { on: boolean; pick?: string | null; trying?: string | null; routes: EarRoute[] };
export const priceSaid = (p?: number | null) => (p == null ? "" : p === 0 ? "free" : p < 0.001 ? "under $0.001" : `about $${p.toFixed(p < 0.0095 ? 3 : 2)}`);

/** A check: `npx tsx -e 'import("./src/lib/hearing.ts").then(m => m.demo())'`. */
export function demo() {
  const must = (got: unknown, want: unknown, what: string) => { if (JSON.stringify(got) !== JSON.stringify(want)) throw new Error(`${what}: ${JSON.stringify(got)}`); };
  const t = "Heard by GPT-6.3 Astra through Antseed, $0.007. It can mishear a detail; what is measured is exact.\nMeasured: 4.5 s, peak -8 dB, average -22 dB, sound at 0.5 to 0.6, 1.5 to 1.6 and 3 to 3.1 s\n\n0.5 s: A short, clear beep: high.\n1:01.5: Another one.\nNo speech, no fault.";
  must(heardOf(t), { measured: ["4.5 s", "peak -8 dB", "average -22 dB", "sound at 0.5 to 0.6", "1.5 to 1.6 and 3 to 3.1 s"], lines: [{ at: 0.5, text: "A short, clear beep: high." }, { at: 61.5, text: "Another one." }, { text: "No speech, no fault." }], by: "GPT-6.3 Astra", via: "Antseed", cost: "$0.007", secs: 4.5 }, "what was heard");
  must([heardLong(t), heardLong("Measured: 2:05, quiet"), heardLong("none")], ["4.5 s", "2:05", undefined], "its length");
  must([-1, 0, 0, 1, 1].map((_, i) => lineAt(heardOf(t).lines, [0.2, 0.5, 40, 61.5, 90][i])), [-1, 0, 0, 1, 1], "the line heard now");
  must([priceSaid(0.007), priceSaid(0.012), priceSaid(0.03), priceSaid(0.0004), priceSaid(0), priceSaid(null)], ["about $0.007", "about $0.01", "about $0.03", "under $0.001", "free", ""], "what one costs");
  must([isHear("hear"), isHear("mcp__tazuna_window__hear"), isHear("mcp__x__overhear")], [true, true, false], "its name");
  must(["heard", "heard-2", "s1", "heard.wav", "sounds/s1", undefined].map(pageSound), [true, true, true, false, false, false], "the page's recording");
  console.log("hearing ok");
}
