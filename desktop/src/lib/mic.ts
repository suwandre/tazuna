// Speaking instead of typing: what is said into the microphone, written down by the model picked for it (Settings, Models by job).
// Who records is the core's part, which is not built yet: the clickable preview puts a stand-in in its place, and without one
// there is no microphone at the box.
export type Mic = {
  /** how loud it is right now, 0 to 1 */ level: () => number;
  /** ends it: the words that were said */ text: () => Promise<string>;
  /** ends it, and nothing of it is kept or sent */ drop: () => void };
export const recorder = (): (() => Promise<Mic>) | undefined => (window as { __MIC__?: () => Promise<Mic> }).__MIC__;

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
  console.log("mic ok");
}
