// What the agent looked up in earlier conversations (the core's `earlier` tool: src/recall.rs, src/recap.rs), read from the
// text the agent got: the window shows exactly that and nothing is sent for it. The terminal's words for a call are in
// src/ui/mod.rs (`earlier_label`).

export const isEarlier = (name: string) => /^(mcp__\w+?__)?earlier$/.test(name);

/** One message a search found: when it was, what you asked, and the reply's words (or what it did, or a step's output). */
export type FoundMessage = { n: number; when?: string; asked?: string; reply?: string; did?: string; output?: string };
export type FoundTalk = { handle: string; title: string; when?: string; count?: number; messages: FoundMessage[] };
/** One part of a message read in full. */
export type ReadPart = { who: "you" | "agent" | "step" | "error" | "end"; text: string; /** what a tool was given, by name */ input?: Record<string, string>; output?: string; failed?: boolean };
export type Looked =
  | { kind: "found"; talks: FoundTalk[]; /** how many messages had the words, where more did than are shown */ of?: number; /** older ones left out of the list */ older?: number; /** no words: the latest conversations */ latest?: boolean; /** only what a step printed had the words */ output?: boolean }
  | { kind: "index"; rows: { n: number; asked: string; what?: string }[] }
  | { kind: "message"; n: number; of: number; parts: ReadPart[] }
  | { kind: "none"; text: string };

const text = (v: unknown) => (typeof v === "string" ? v.trim() : typeof v === "number" ? String(v) : "");

/** A call's words for its step: what it does and to what. A conversation is named by its title, which a search before it in
 * this conversation gave (`before`: those results), never by the code the tool calls it by. */
export function earlierSaid(input: Record<string, unknown> | null | undefined, before: string[]): { verb: string; target: string; detail?: string } {
  // still coming: most calls are searches
  if (!input) return { verb: SEARCHED, target: "" };
  const handle = text(input.conversation).replace(/^(?:chat )?\[?|\]$/gi, "").toLowerCase(), message = text(input.message), query = text(input.query);
  // words looked for in one conversation (with only a date it lists that one's messages, as without: src/recall.rs `within`)
  if (handle && !message && query && !/^[\d\s-]*\d{4}-\d\d-\d\d[\d\s-]*$/.test(query)) return { verb: IN_ONE, target: query };
  if (handle || message) {
    const title = handle && before.map((r) => talkLine(r.split("\n").find((l) => l.startsWith(`[${handle}] `)) ?? "")?.title).find(Boolean);
    return { verb: READ, target: title ? `“${title}”` : "", detail: message ? `message ${message}` : undefined };
  }
  return query ? { verb: SEARCHED, target: query } : { verb: LISTED, target: "" };
}
const SEARCHED = "Searched earlier conversations", IN_ONE = "Searched an earlier conversation", READ = "Read an earlier conversation", LISTED = "Listed earlier conversations";
/** Its steps' verbs while they run, and all of them for a fold's summary. */
export const EARLIER_NOW: Record<string, string> = { [SEARCHED]: "Searching earlier conversations", [IN_ONE]: "Searching an earlier conversation", [READ]: "Reading an earlier conversation", [LISTED]: "Listing earlier conversations" };
export const EARLIER_WAIT: Record<string, string> = { [SEARCHED]: "Search earlier conversations", [IN_ONE]: "Search an earlier conversation", [READ]: "Read an earlier conversation", [LISTED]: "List earlier conversations" };

/** "[k3f9a] “fix the login” (yesterday 14:02, 3 messages)" */
function talkLine(line: string): Omit<FoundTalk, "messages"> | null {
  const m = /^\[([a-z2-9]{5})\] “(.*)” \(([^()]*)\)$/.exec(line);
  if (!m) return null;
  const count = /(?:^|, )(\d+) messages?$/.exec(m[3]), when = (count ? m[3].slice(0, count.index) : m[3]).trim();
  return { handle: m[1], title: m[2], when: when || undefined, count: count ? Number(count[1]) : undefined };
}

export function looked(result: string): Looked {
  // (one of another project says so first: the row's title and its folder say it here)
  const lines = result.replace(/^\(a conversation of another project, [^\n]*\)\n/, "").split("\n"), first = lines[0] ?? "";
  const one = /^Message (\d+) of (\d+)$/.exec(first);
  if (one) return { kind: "message", n: Number(one[1]), of: Number(one[2]), parts: parts(lines.slice(1).join("\n")) };
  if (/^\d+ messages?; give `message` N/.test(first)) {
    return { kind: "index", rows: lines.slice(1).flatMap((l) => {
      const m = /^(\d+)\. (.*?)(?: \(((?:(?:\d+ files? changed|\d+ commands?|ended on an error|was stopped by the user|did not finish)(?:, )?)+)\))?$/.exec(l);
      return m ? [{ n: Number(m[1]), asked: m[2], what: m[3] }] : [];
    }) };
  }
  const talks: FoundTalk[] = [];
  for (const l of lines) {
    const head = talkLine(l);
    if (head) { talks.push({ ...head, messages: [] }); continue; }
    const talk = talks[talks.length - 1], last = talk?.messages[talk.messages.length - 1];
    if (!talk) continue;
    let m;
    if ((m = /^ {2}message (\d+), a step's output: (.*)$/.exec(l))) talk.messages.push({ n: Number(m[1]), output: m[2] });
    else if ((m = /^ {2}message (\d+) (answered|asked): (.*)$/.exec(l))) talk.messages.push({ n: Number(m[1]), [m[2] === "asked" ? "asked" : "reply"]: m[3] });
    else if ((m = /^ {2}message (\d+), (.+?): (.*)$/.exec(l))) talk.messages.push({ n: Number(m[1]), when: m[2], asked: m[3] });
    else if (last && (m = /^ {4}(reply|did): (.*)$/.exec(l))) last[m[1] as "reply" | "did"] = m[2];
  }
  // nothing found: its first sentence; the rest tells the agent what else to try
  if (!talks.length) return { kind: "none", text: /^[^\n]*?\.(?= |$)/.exec(lines.join("\n").trim())?.[0] ?? lines.join("\n").trim() };
  const of = /^The best \d+ of (\d+) messages/.exec(first), older = /^\((\d+) older not shown\)$/m.exec(result);
  return { kind: "found", talks, of: of ? Number(of[1]) : undefined, older: older ? Number(older[1]) : undefined, latest: /latest first/.test(first) || undefined, output: /^Nothing said/.test(first) || undefined };
}

function parts(body: string): ReadPart[] {
  return body.split(/\n\n(?=(?:Assistant|Error|Files changed): |Step: )/).flatMap((p, i): ReadPart[] => {
    const t = p.trim();
    if (!t) return [];
    if (i === 0) return [{ who: "you", text: t.replace(/^User: /, "") }];
    if (t.startsWith("Assistant: ")) return ended(t.slice(11));
    if (t.startsWith("Error: ")) return [{ who: "error", text: t.slice(7) }];
    if (t.startsWith("Files changed: ")) return ended(t).map((x) => ({ ...x, who: "end" }));
    const m = /^Step: ([\s\S]*?)(?:\n(Output|Error): ([\s\S]*))?$/.exec(t)!, ran = /^ran `([\s\S]*)`$/.exec(m[1]), failed = m[2] === "Error" || undefined;
    if (ran) return [{ who: "step", text: `$ ${ran[1]}`, output: m[3], failed }];
    // a tool's input is one line of JSON (cut when long: then as it is); an edit's "ok" says nothing its lines do not
    const [name, given] = m[1].split("\nInput: "), input = given === undefined ? {} : fields(given);
    return [{ who: "step", text: input ? name : m[1], input: input && Object.keys(input).length ? input : undefined, output: !failed && m[3] === "ok" ? undefined : m[3], failed }];
  });
}
function fields(json: string): Record<string, string> | null {
  try { const v = JSON.parse(json); return v && typeof v === "object" && !Array.isArray(v) ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, typeof x === "string" ? x : JSON.stringify(x)])) : null; } catch { return null; }
}
/** An answer, without the line that says how the turn ended ("It finished." says nothing the answer does not). */
function ended(t: string): ReadPart[] {
  const m = /\n(It finished\.|It was stopped by the user\.|It did not finish\.)$/.exec(t), said = (m ? t.slice(0, m.index) : t).trim();
  return [...(said ? [{ who: "agent" as const, text: said }] : []), ...(m && m[1] !== "It finished." ? [{ who: "end" as const, text: m[1] }] : [])];
}

/** How a search went, beside its row: "3 conversations", "nothing found"; `one`: it was in one, so its messages count. */
export function earlierCount(result: string, one = false): string | undefined {
  const l = looked(result);
  if (l.kind === "found" && one) { const n = l.of ?? l.talks.reduce((n, t) => n + t.messages.length, 0); return `${n} message${n === 1 ? "" : "s"}`; }
  if (l.kind === "found") { const n = l.talks.length + (l.older ?? 0); return `${n} conversation${n === 1 ? "" : "s"}`; }
  if (l.kind === "none") return "nothing found";
  return l.kind === "index" ? `${l.rows.length} message${l.rows.length === 1 ? "" : "s"}` : undefined;
}

/** The words of a search as the core matches them (src/recall.rs `words`: endings off, dates apart), to mark in what it
 * found; the short ones that mark every line are left out. */
export const searchedWords = (query: string) => [...new Set(query.toLowerCase().split(/\s+/).filter((w) => !/\d{4}-\d\d-\d\d/.test(w)).join(" ").split(/[^\p{L}\p{N}]+/u)
  .filter((w) => w.length > 2 && !/^(the|and|for|was|were|did|you|our|with|that|this|what|how)$/.test(w)).map((w) => { const s = /^[a-z0-9]+$/.test(w) ? w.replace(/(ing|ed|es|s)$/, "") : w; return s.length >= 4 ? s : w; }))];

/** Which of a conversation's messages is the one a search found: its number counts yours, and its words must be in it (a
 * conversation carried on from another one is numbered as a whole); -1 where none is. */
export function messageAt(messages: { role: string; text?: string }[], n: number, asked?: string): number {
  const flat = (t?: string) => (t ?? "").replace(/\s+/g, " ").trim(), want = flat(asked).replace(/^…|…$/g, "").trim();
  const mine = messages.flatMap((m, i) => (m.role === "user" ? [i] : [])), at = mine[n - 1];
  if (at !== undefined && (!want || flat(messages[at].text).includes(want))) return at;
  return want ? mine.find((i) => flat(messages[i].text).includes(want)) ?? -1 : -1;
}

/** A check: `npx tsx -e 'import("./src/lib/earlier.ts").then(m => m.demo())'`. */
export function demo() {
  const must = (got: unknown, want: unknown, what: string) => { if (JSON.stringify(got) !== JSON.stringify(want)) throw new Error(`${what}: ${JSON.stringify(got)}`); };
  const search = "The best 2 of 14 messages with these words. Read one in full with its conversation and message.\n[k3f9a] “why is (refund) rounding “off”?” (12 messages)\n  message 2, Dec 12, 09:05: …and the refund: why?\n    reply: Banker's rounding: refunds now use quantize.\n[ab2cd] “ship it” (1 message)\n  message 1, yesterday 14:02: ship it\n    did: npm run refund\n";
  must(looked(search), { kind: "found", talks: [
    { handle: "k3f9a", title: "why is (refund) rounding “off”?", count: 12, messages: [{ n: 2, when: "Dec 12, 09:05", asked: "…and the refund: why?", reply: "Banker's rounding: refunds now use quantize." }] },
    { handle: "ab2cd", title: "ship it", count: 1, messages: [{ n: 1, when: "yesterday 14:02", asked: "ship it", did: "npm run refund" }] }], of: 14 }, "a search");
  must(looked("2 conversations, latest first. Read one with…\n[k3f9a] “fix it” (today 14:20, 3 messages)\n  message 3 answered: Done.\n[ab2cd] “hm” (Dec 1 2025, 09:05, 1 message)\n  message 1 asked: hm\n(4 older not shown)\n"),
    { kind: "found", talks: [{ handle: "k3f9a", title: "fix it", when: "today 14:20", count: 3, messages: [{ n: 3, reply: "Done." }] }, { handle: "ab2cd", title: "hm", when: "Dec 1 2025, 09:05", count: 1, messages: [{ n: 1, asked: "hm" }] }], older: 4, latest: true }, "the latest");
  must(looked("Nothing said has these words, but a command's output does. Read one…\n[k3f9a] “run it” (today 14:20)\n  message 1, a step's output: seed=81731: bad\n"),
    { kind: "found", talks: [{ handle: "k3f9a", title: "run it", when: "today 14:20", messages: [{ n: 1, output: "seed=81731: bad" }] }], output: true }, "a step's output");
  must(looked("Nothing in 12 earlier conversations of this project has these words. Other words may, or leave query out for the latest conversations."), { kind: "none", text: "Nothing in 12 earlier conversations of this project has these words." }, "nothing");
  must(looked("3 messages; give `message` N for one in full.\n1. fix it (the login) (2 files changed, 1 command)\n2. thanks\n3. and (this)\n"),
    { kind: "index", rows: [{ n: 1, asked: "fix it (the login)", what: "2 files changed, 1 command" }, { n: 2, asked: "thanks" }, { n: 3, asked: "and (this)" }] }, "its messages");
  must(looked("Message 1 of 2\nUser: fix it\n\nplease\n\nAssistant: Looking.\n\nStep: ran `npm test`\nOutput: 1 failed\n\nfoo\n\nStep: Edit src/a.ts\nInput: {\"a\":1}\nError: no\n\nAssistant: Fixed.\n\nFiles changed: src/a.ts\nIt was stopped by the user.\n"), { kind: "message", n: 1, of: 2, parts: [
    { who: "you", text: "fix it\n\nplease" }, { who: "agent", text: "Looking." }, { who: "step", text: "$ npm test", output: "1 failed\n\nfoo" }, { who: "step", text: "Edit src/a.ts", input: { a: "1" }, output: "no", failed: true }, { who: "agent", text: "Fixed." }, { who: "end", text: "Files changed: src/a.ts" }, { who: "end", text: "It was stopped by the user." }] }, "a message");
  must([earlierSaid({ conversation: "[k3f9a]", message: 2 }, ["x", search]), earlierSaid({ conversation: "zzzzz" }, [search]), earlierSaid({ message: "3" }, []), earlierSaid({ query: " refunds " }, []), earlierSaid({}, []), earlierSaid(null, [])],
    [{ verb: READ, target: "“why is (refund) rounding “off”?”", detail: "message 2" }, { verb: READ, target: "" }, { verb: READ, target: "", detail: "message 3" }, { verb: SEARCHED, target: "refunds" }, { verb: LISTED, target: "" }, { verb: SEARCHED, target: "" }], "a call's words");
  must([earlierCount(search), earlierCount("Nothing in 1 earlier conversation of this project has these words."), earlierCount("Message 1 of 2\nUser: x"), earlierCount("5 conversations, latest first.\n[k3f9a] “x” (today 14:20, 1 message)\n  message 1 asked: x\n(4 older not shown)")], ["2 conversations", "nothing found", undefined, "5 conversations"], "how it went");
  // in one conversation, also one of another project
  const there = "(a conversation of another project, its files are in /Users/x/it (old))\n";
  must([earlierSaid({ conversation: "chat K3F9A", query: "seed" }, [search]), earlierSaid({ conversation: "k3f9a", query: "2026-12-20" }, []).verb, earlierSaid({ conversation: "k3f9a", query: "seed", message: 2 }, []).verb],
    [{ verb: IN_ONE, target: "seed" }, READ, READ], "a search in one");
  must([earlierCount(there + search, true), earlierCount(there + "1 message with these words. Read…\n[k3f9a] “x” (3 messages)\n  message 1, today 14:20: hm\n", true), earlierCount(there + "Nothing in this conversation has these words. Other words may.", true)], ["14 messages", "1 message", "nothing found"], "its count");
  must([looked(there + "Message 1 of 2\nUser: x"), looked(there + "Nothing in this conversation has these words. Other words may.")], [looked("Message 1 of 2\nUser: x"), { kind: "none", text: "Nothing in this conversation has these words." }], "one of another project");
  must(searchedWords("What was the refunds rounding 2026-12-20 bug, Größe"), ["refund", "round", "bug", "größe"], "the words marked");
  const talk = [{ role: "user", text: "fix  it" }, { role: "agent" }, { role: "user", text: "and the refund: why?" }];
  must([messageAt(talk, 2, "…the refund: why?"), messageAt(talk, 1, "…the refund: why?"), messageAt(talk, 9, "gone"), messageAt(talk, 1)], [2, 2, -1, 0], "the message it is");
  console.log("earlier ok");
}
