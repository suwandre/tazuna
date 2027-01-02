// What is said about a page of the web, in the window and on the phone: a step's row, what is asked, what was picked. (What
// the window knows of the page itself, and what it asks of it: lib/browser.ts.)

export type Asked = { kind: "site" | "press" | "save" | "login"; host: string; /** several, asked about at once */ hosts?: string[] | null; why?: string | null; shot?: string | null };
/** A question about a page: its title, what stands under it, and what its buttons say. `inSight`: the page is on screen;
 * `far`: asked on the phone, the page is on the computer. */
export function pageAsks(p: Asked, what: string, inSight = false, far = false): { title: string; /** the sites, where the title does not name them */ sites?: string; note: string; yes: string; no: string; always?: string; alwaysNote?: string } {
  if (p.kind === "login") return { title: `Please sign in on ${p.host}`, note: `Do it yourself, ${far ? "in the Browser tab on your computer" : "on the page"}. tazuna does not see what you type, and goes on by itself once you are in.`, yes: "I’m in", no: "Go on without" };
  if (p.kind === "site" && p.hosts && p.hosts.length > 1) return { title: `Let tazuna work on these ${p.hosts.length} sites?`, sites: p.hosts.join(", "), note: "It reads, clicks and types there in the Browser tab, as you if you are signed in. Before it sends, buys or deletes something it asks again.", yes: "Allow", no: "Decline",
    always: "Always on these sites", alwaysNote: "Not asked again for any of them. Sites and sign-ins in the Browser tab takes it back" };
  if (p.kind === "site") return { title: `Let tazuna work on ${p.host}?`, note: "It reads, clicks and types there in the Browser tab, as you if you are signed in. Before it sends, buys or deletes something it asks again.", yes: "Allow", no: "Decline",
    always: "Always on this site", alwaysNote: "Not asked again for this site. Sites and sign-ins in the Browser tab takes it back" };
  if (p.kind === "save") return { title: "Save this into the project?", note: what.replace(/^./, (c) => c.toUpperCase()), yes: "Save", no: "Decline" };
  // (a point of a frame or a drawing: src/browse.rs, `blind`)
  if (/^the (frame|drawing)\b/.test(what)) return { title: `Press here, in ${what}?`, note: [p.why, inSight && "The place is marked on the page."].filter(Boolean).join(" "), yes: "Allow", no: "Decline",
    always: "All in there, for now", alwaysNote: `Every press in ${what} on ${p.host}, until this reply is done` };
  return { title: /^Enter in /.test(what) ? `Press ${what.replace(/^Enter in (.*)$/, "Enter in “$1”")} on ${p.host}?` : `Press “${what}” on ${p.host}?`, note: [p.why, inSight && "The place is marked on the page."].filter(Boolean).join(" "), yes: "Allow", no: "Decline",
    always: "All like this, for now", alwaysNote: `Every “${what}” like this one on ${p.host}, until this reply is done` };
}

/** An element picked on the page for the next message: what it is called, its tag, its size, and where it is. */
export type Picked = { id: string; name: string; tag: string; size: [number, number]; url: string };
/** As the message carries it to the model: a line of its own after the text. */
export const pickedLine = (p: Picked): string => `[picked on the page: ${p.tag} “${p.name.replace(/\s+/g, " ")}”, ${p.size[0]} × ${p.size[1]} px, on ${p.url.replace(/^https?:\/\//, "")}]`;
/** A message with what was picked for it. */
export const withPicks = (text: string, picks: Picked[]): string => (picks.length ? [text.trimEnd(), picks.map(pickedLine).join("\n")].filter(Boolean).join("\n\n") : text);
/** A message's text without those lines, and what they name. */
export function pickedOf(text: string): { text: string; picks: { tag: string; name: string; line: string }[] } {
  const picks: { tag: string; name: string; line: string }[] = []; let rest = text;
  for (let m; (m = rest.match(/(?:^|\n+)\[picked on the page: (\S+) “([^\n]*)”, [^\n\]]*\]\s*$/)); rest = rest.slice(0, m.index)) picks.unshift({ tag: m[1], name: m[2], line: m[0].trim().slice(1, -1) });
  return { text: rest, picks };
}

/** What an agent did on a page in one call, each in the order done. */
export type Does = "open" | "read" | "click" | "type" | "key" | "scroll" | "look" | "listen" | "size" | "back" | "wait" | "login" | "design" | "save";
export type Action = { do: Does; on?: string | number; text?: string; enter?: boolean };
type Input = Record<string, unknown> | null | undefined;
export const isBrowser = (name: string) => /^(mcp__\w+?__)?browser$/.test(name);
/** (one action without its list, or its name alone, as some models write it: src/browse.rs takes both) */
export const actionsOf = (input: Input): Action[] => { const d = input?.do; return Array.isArray(d) ? (d as Action[]) : d && typeof d === "object" ? [d as Action] : typeof d === "string" ? [input as unknown as Action] : []; };

/** The lines of a step's result that say what was done, one for each ("2. clicked “Save”"; src/browse.rs `said_lines`): where
 * they stand, -1 for what was not done. Between them is what the page said. */
const DONE = /^(\d+)\. (opened |read the page|read its design|clicked |typed |chose |pressed |scrolled|looked|listened|it is |went back|waited|the user signed in|saved |(open|read|click|type|key|scroll|look|listen|size|back|wait|login|design|save|\(no action\)): )/;
const doneAt = (lines: string[], n: number): number[] => { let from = 0; return Array.from({ length: n }, (_, i) => { const at = n === 1 ? 0 : lines.findIndex((l, j) => j >= from && l.match(DONE)?.[1] === String(i + 1)); if (at >= 0) from = at + 1; return at; }); };
/** What the page said of each thing done, "" for what was not. */
export function saidOf(result: string | null | undefined, n: number): string[] {
  const lines = (result ?? "").split("\n");
  return doneAt(lines, n).map((at, i) => (at < 0 ? "" : n === 1 ? lines[at] : lines[at].slice(`${i + 1}. `.length)));
}
/** Why one was not done, as the page or tazuna said it ("click: something lies over it"); null: it was. */
export const whyNot = (a: Action, said: string): string | null => (said.startsWith(`${a.do}: `) ? said.slice(a.do.length + 2) : null);
/** The sites a step opened, by name. */
export const openedIn = (input: Input, result?: string | null): string[] => { const all = actionsOf(input); if (!all.some((a) => a.do === "open")) return []; const said = saidOf(result, all.length); return all.flatMap((a, i) => (a.do === "open" && said[i].match(/^opened (?:www\.)?([^\s/?#,;]+)/)?.[1]) || []); };
const quoted = (s: string) => s.match(/“(.*?)”(?=$|[;,]| in | into | on | at | and )/)?.[1] ?? "", numberOnly = (on: Action["on"]) => on == null || /^\W?\d+\W?$/.test(String(on));
/** What it was done to, by its name: said by the page once it is done. A number of the page's means nothing to anybody else. */
export function targetOf(a: Action, said = ""): string {
  switch (a.do) {
    case "open": return String(a.on ?? a.text ?? "").replace(/^https?:\/\//, "").replace(/\/$/, "");
    case "click": return quoted(said) || (numberOnly(a.on) ? "" : String(a.on));
    case "type": return a.text ?? "";
    case "key": case "size": case "wait": return a.text ?? "";
    case "scroll": return a.text ? `to ${a.text}` : "";
    case "read": return a.on === "all" ? (a.text ? `to its end, for “${a.text}”` : "to its end") : a.on === "more" ? "" : !numberOnly(a.on) ? `for “${a.on}”` : a.text ? `for “${a.text}”` : "";
    case "look": case "design": return numberOnly(a.on) ? (a.text ? `of “${a.text}”` : "") : `of “${a.on}”`;
    case "listen": return said.replace(/^listened for ([\d.]+ s), (?:nothing was played|(\d+ sounds?) w(?:as|ere) played).*$/, (_, secs, n) => (n ? `${n} in ${secs}` : `nothing was played in ${secs}`));
    case "login": return said.match(/on (\S+)$/)?.[1] ?? "";
    case "save": return said.replace(/^saved /, "") || (a.text ? `into ${a.text}` : "");
    default: return "";
  }
}
/** Where words were typed. */
export const intoOf = (a: Action, said = ""): string => (a.do === "type" ? said.match(/ into “(.*?)”/)?.[1] ?? said.match(/ in “(.*?)”/)?.[1] ?? "" : "");

const ONE: Record<Does, string> = { open: "Opened", read: "Read the page", click: "Clicked", type: "Typed", key: "Pressed", scroll: "Scrolled", look: "Looked at the page", listen: "Listened to the page:", size: "Resized the page to", back: "Went back", wait: "Waited for the page", login: "You signed in on", design: "Read the page’s design", save: "Saved" };
/** What was tried and did not work. */
export const NOT: Record<Does, string> = { open: "Could not open", read: "Could not read the page", click: "Could not click", type: "Could not type", key: "Could not press", scroll: "Could not scroll", look: "Could not look at the page", listen: "Could not listen to the page", size: "Could not resize the page to", back: "Could not go back", wait: "Waited in vain", login: "Not signed in", design: "Could not read the page’s design", save: "Could not save" };
/** A step on a page as its row says it. One thing done says itself; several say what they were for, and how many they were. */
export function browsedSaid(input: Input, result?: string | null): { verb: string; target: string; detail?: string } {
  const all = actionsOf(input), one = all[0], what = typeof input?.for === "string" ? input.for : "", said = saidOf(result, all.length);
  const off = said.findIndex((s, i) => !!s && whyNot(all[i], s) != null), done = said.filter((s, i) => !!s && whyNot(all[i], s) == null).length;
  if (all.length > 1) return { verb: "On the page:", target: what || all.map((a, i) => (said[i] && whyNot(a, said[i]) != null ? "" : targetOf(a, said[i]))).filter(Boolean).slice(0, 4).join(", "), detail: off < 0 ? `${all.length} actions` : `${done} of ${all.length} actions` };
  if (!one) return { verb: "Used the browser", target: "" };
  return { verb: (off < 0 ? ONE : NOT)[one.do] ?? "Used the browser", target: targetOf(one, said[0]) || (one.do === "click" ? what : "") };
}
export const BROWSED_NOW: Record<string, string> = { Opened: "Opening", "Read the page": "Reading the page", Clicked: "Clicking", Typed: "Typing", Pressed: "Pressing", Scrolled: "Scrolling", "Looked at the page": "Looking at the page", "Listened to the page:": "Listening to the page", "Resized the page to": "Resizing the page to", "Went back": "Going back", "Waited for the page": "Waiting for the page", "You signed in on": "Waiting for you to sign in", "Read the page’s design": "Reading the page’s design", Saved: "Saving", "On the page:": "On the page:", "Used the browser": "Using the browser" };
export const BROWSED_WAIT: Record<string, string> = { Opened: "Open", "Read the page": "Read the page", Clicked: "Click", Typed: "Type", Pressed: "Press", Scrolled: "Scroll", "Looked at the page": "Look at the page", "Listened to the page:": "Listen to the page", "Resized the page to": "Resize the page to", "Went back": "Go back", "Waited for the page": "Wait for the page", "You signed in on": "Sign in on", "Read the page’s design": "Read the page’s design", Saved: "Save", "On the page:": "On the page:", "Used the browser": "Use the browser" };

/** A step's result in its parts: what was done (`saidOf`), the page as the model read it, the pictures it took. How a page
 * works, told to the model with the first one, is nothing to read for anybody else. */
export function browsedParts(result: string, n: number): { text: string; pictures: string[] } {
  const pictures: string[] = [], lines = result.replace(/\n\nHow this page works[.:] [\s\S]*$/, "").split("\n").filter((l) => { const p = l.match(/^picture: (.+)$/); if (p) pictures.push(p[1]); return !p; });
  const own = new Set(doneAt(lines, n)), rest = lines.map((l, i) => (own.has(i) ? null : l)).filter((l) => l == null || !l.startsWith("(not done after that: "));
  // (each reading by itself, an empty line between two)
  return { text: rest.reduce<string>((t, l, i) => (l == null ? t : `${t}${t && rest[i - 1] == null ? "\n" : ""}${l}\n`), "").trim(), pictures };
}

/** A check: `npx tsx -e 'import("./src/lib/onpage.ts").then(m => m.demo())'`. */
export function demo() {
  const eq = (got: unknown, want: unknown, what: string) => { if (JSON.stringify(got) !== JSON.stringify(want)) throw new Error(`onpage: ${what}: ${JSON.stringify(got)}`); };
  const guide = "\n\nHow this page works: N is a number in [ ].", two = `1. clicked “Next”\n2. read the page\nB | localhost/b\nchanged:\n2. a list on the page\n3. clicked “Next”\n4. read the page\nB | localhost/b\nPage 2\npicture: /tmp/p.png${guide}`;
  eq(saidOf(two, 4), ["clicked “Next”", "read the page", "clicked “Next”", "read the page"], "what was done, between what the page said");
  eq(browsedParts(two, 4), { text: "B | localhost/b\nchanged:\n2. a list on the page\n\nB | localhost/b\nPage 2", pictures: ["/tmp/p.png"] }, "each reading by itself, no guide");
  const bad = "1. opened a.example\n2. click: that number is not on the page any more: read it again\n(not done after that: look)\nA | a.example\n# A";
  eq([saidOf(bad, 3), browsedParts(bad, 3).text], [["opened a.example", "click: that number is not on the page any more: read it again", ""], "A | a.example\n# A"], "one that failed, one not done");
  eq([saidOf(`opened a.example\nA | a.example\n# A${guide}`, 1), browsedParts(`opened a.example\nA | a.example\n# A${guide}`, 1).text, browsedParts("click: no", 1).text], [["opened a.example"], "A | a.example\n# A", ""], "a single one");
  eq([targetOf({ do: "listen" }, "listened for 3.2 s, 4 sounds were played"), targetOf({ do: "listen" }, "listened for 8 s, 1 sound was played; the user had the page for a while and gave it back"), targetOf({ do: "listen", text: "20" }, "listened for 20 s, nothing was played"), targetOf({ do: "listen" }), saidOf("1. listened for 3 s, 1 sound was played\n2. clicked “A”\n0.2 s, press on “A”: s1", 2)[1]], ["4 sounds in 3.2 s", "1 sound in 8 s", "nothing was played in 20 s", "", "clicked “A”"], "what was heard");
  eq([targetOf({ do: "read", on: "all", text: "#design" }), targetOf({ do: "read", on: "all" }), targetOf({ do: "read" }), targetOf({ do: "look", text: "Night one" }), targetOf({ do: "look", on: 3 }), targetOf({ do: "click", on: 3 }, "clicked “Save”")], ["to its end, for “#design”", "to its end", "", "of “Night one”", "", "Save"], "by its name");
  eq([browsedSaid({ do: { do: "click", on: "Buy" } }, "click: something lies over it"), browsedSaid({ do: [{ do: "open", on: "a.example" }, { do: "click", on: 12 }, { do: "look" }] }, bad).detail, whyNot({ do: "click" }, "clicked “Buy”")], [{ verb: "Could not click", target: "Buy" }, "1 of 3 actions", null], "one that did not work");
  const tour = { do: ["a.example", "gone.example", "c.example"].flatMap((on): Action[] => [{ do: "open", on }, { do: "look" }]) }, went = "1. opened a.example\n2. looked\n3. open: gone.example could not be reached.\n(not done after that: look)\n5. opened c.example\n6. looked";
  eq([browsedSaid(tour, went), openedIn(tour, went), browsedParts(went, 6).text], [{ verb: "On the page:", target: "a.example, c.example", detail: "4 of 6 actions" }, ["a.example", "c.example"], ""], "a site that did not open, and on to the next");
  const many = pageAsks({ kind: "site", host: "a.example", hosts: ["a.example", "b.example"] }, ""), lone = pageAsks({ kind: "site", host: "a.example", hosts: ["a.example"] }, "");
  eq([many.title, many.sites, many.always, lone.title, lone.sites], ["Let tazuna work on these 2 sites?", "a.example, b.example", "Always on these sites", "Let tazuna work on a.example?", undefined], "several sites in one question");
  eq([browsedSaid({ do: [{ do: "open", on: "https://a.example/" }] }, "opened a.example"), browsedSaid({ for: "the order", do: [{ do: "click", on: 1 }, { do: "read" }] }, "1. clicked “Buy”\n2. read the page")], [{ verb: "Opened", target: "a.example" }, { verb: "On the page:", target: "the order", detail: "2 actions" }], "its row");
}
