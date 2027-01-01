// What a model that can see wrote down of a picture for one that cannot (the core's `see` tool), read from the text the agent
// got: the window shows exactly that and asks nothing again.
//   Seen by GPT-6.3 Astra through Mortera, $0.0009. It can miss a detail.
//   The checkout page on a phone. …

export const isSee = (name: string) => /^(mcp__\w+?__)?see$/.test(name);
export const SEEN = "Looked at";
export const SEEN_NOW: Record<string, string> = { [SEEN]: "Looking at" };
export const SEEN_WAIT: Record<string, string> = { [SEEN]: "Look at" };

export type SeenText = { by?: string; via?: string; cost?: string; text: string };
export function seenOf(result: string): SeenText {
  const m = /^Seen by (.+?)(?: through (.+?))?(?:, (\$[\d.]+|free|on your plan))?\. [^\n]*\n*/.exec(result);
  return m ? { by: m[1], via: m[2], cost: m[3], text: result.slice(m[0].length).trim() } : { text: result.trim() };
}

/** A check: `npx tsx -e 'import("./src/lib/seeing.ts").then(m => m.demo())'`. */
export function demo() {
  const must = (got: unknown, want: unknown, what: string) => { if (JSON.stringify(got) !== JSON.stringify(want)) throw new Error(`${what}: ${JSON.stringify(got)}`); };
  must(seenOf("Seen by GPT-6.3 Astra through Mortera, $0.0009. It can miss a detail.\n\nA page.\n\nIts button is cut off."), { by: "GPT-6.3 Astra", via: "Mortera", cost: "$0.0009", text: "A page.\n\nIts button is cut off." }, "what was seen");
  must([seenOf("Seen by Haiku 5.5, free. It can miss a detail.\nA cat."), seenOf("Seen by Haiku 5.5 through Claude, on your plan. It can miss a detail.\n\nIt is 9 by 9 pixels.\n\nA cat."), seenOf("A cat.")], [{ by: "Haiku 5.5", cost: "free", text: "A cat." }, { by: "Haiku 5.5", via: "Claude", cost: "on your plan", text: "It is 9 by 9 pixels.\n\nA cat." }, { text: "A cat." }], "with less said");
  must([isSee("see"), isSee("mcp__tazuna_window__see"), isSee("mcp__x__oversee")], [true, true, false], "its name");
  console.log("seeing ok");
}
