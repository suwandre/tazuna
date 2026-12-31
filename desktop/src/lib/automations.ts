// Automations: a message that is sent by itself, on a schedule (the page: components/Automations.tsx). The core keeps them
// and runs them (src/automations.rs); here are their words: when one runs, what it may do, how its runs went.
import { clock as systemClock } from "./clock";

/** When it runs, in the computer's own time. `days`: 1 Monday to 7 Sunday. `reset`: once, when the Claude plan's 5 hours
 * start anew. */
export type When =
  | { kind: "once"; at: number } | { kind: "reset"; at?: number }
  | { kind: "hour" } | { kind: "day" | "weekday"; time: string }
  | { kind: "week"; days: number[]; time: string } | { kind: "month"; day: number; time: string };
/** What is asked before a run, without a model: new commits in the project since the last run, or a command that ends well.
 * null: every run goes. */
export type OnlyIf = { kind: "commits" } | { kind: "command"; command: string } | { kind: "decide"; command: string; question: string } | null;
/** What it may do with nobody there: read, work in a copy (a worktree), work in the folder itself, or also what auto asks
 * about. */
export type May = "read" | "copy" | "folder" | "all";
/** `quiet`: nothing to report. `skipped`: not run (`line` says why), so it cost nothing. `left_out`: the risky commands it
 * did not run. `late`: when it was due, for one made up afterwards. `dir`, `branch`: the copy it worked in, where one is left.
 * Times are Unix seconds. */
export type AutoRun = { id: string; at: number; how: "done" | "quiet" | "failed" | "skipped" | "running"; line: string; secs?: number; cost?: number; session?: string; left_out?: string[]; late?: number | null; unread?: boolean; dir?: string; branch?: string };
export type Automation = { id: string; name: string; prompt: string; dir: string | null;
  /** the conversation it goes on with; null: a new one each run */
  talk: { id: string; title: string } | null; when: When; only_if: OnlyIf; may: May; model: string; effort: string;
  /** where a provider's model runs, and by which key; neither for Claude's own */
  url?: string | null; key_env?: string | null; on: boolean;
  /** when it runs next, as the core has it; null: off, or over */
  next: number | null; runs: AutoRun[];
  /** this calendar month: its runs, those skipped and what they cost */
  month: { runs: number; skipped: number; cost: number; /** what its small model was asked, how often it said yes, and what that cost */ asked?: { n: number; yes: number; cost: number } } };
/** What one is made from: everything but its history. */
export type Draft = Pick<Automation, "name" | "prompt" | "dir" | "talk" | "when" | "only_if" | "may" | "model" | "effort" | "url" | "key_env">;
export type Automations = { list: Automation[];
  /** runs go on with tazuna closed (the system starts it at the minute); null: not asked yet */
  closed: boolean | null };

const DAYS = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
export const dayShort = (d: number) => DAYS[d - 1].slice(0, 3);
export const KINDS: [When["kind"], string, string][] = [
  ["once", "Once", "at a time you pick"], ["reset", "When my 5-hour limit resets", "once, as soon as your Claude plan is free again"],
  ["hour", "Every hour", "on the hour"], ["day", "Every day", ""], ["weekday", "Every weekday", "Monday to Friday"], ["week", "Every week", "on the days you pick"], ["month", "Every month", "on a day you pick"]];
export const kindWords = (k: When["kind"]) => (k === "reset" ? "Once, when my 5-hour limit resets" : KINDS.find(([x]) => x === k)![1]);
export const MAYS: [May, string, string][] = [
  ["read", "only reads", "Files, the web, tests and other commands that change nothing"],
  ["copy", "works in a copy", "A branch and folder of its own, for you to look at and merge"],
  ["folder", "edits the folder", "Next to your own unfinished changes"],
  ["all", "may do anything", "Risky commands too, such as a force push or deleting elsewhere"]];

/** A kind changed to another keeps its time; new ones start at 9. */
export function whenOf(kind: When["kind"], was?: When, now = new Date()): When {
  const time = was && "time" in was ? was.time : was?.kind === "once" ? clock(new Date(was.at * 1000)) : "09:00";
  if (kind === "once") return { kind, at: Math.floor(at(new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1), time).getTime() / 1000) };
  if (kind === "week") return { kind, days: [((now.getDay() + 6) % 7) + 1], time };
  if (kind === "month") return { kind, day: 1, time };
  return kind === "reset" || kind === "hour" ? { kind } : { kind, time };
}
/** "09:00": what a time field holds. */
export const clock = (d: Date) => `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
const at = (d: Date, time: string) => { const [h, m] = time.split(":").map(Number); return new Date(d.getFullYear(), d.getMonth(), d.getDate(), h, m); };

/** The first time after `from` it is due, null when there is none it could name (over, or on a limit's reset). A day the
 * month does not have is its last one. */
export function nextOf(w: When, from = new Date()): Date | null {
  if (w.kind === "reset") return null;
  if (w.kind === "once") return w.at * 1000 > from.getTime() ? new Date(w.at * 1000) : null;
  if (w.kind === "hour") { const d = new Date(from); d.setHours(d.getHours() + 1, 0, 0, 0); return d; }
  if (w.kind === "week" && !w.days.length) return null;
  for (let i = 0; i < 63; i++) {
    const day = new Date(from.getFullYear(), from.getMonth(), from.getDate() + i), n = ((day.getDay() + 6) % 7) + 1, last = new Date(day.getFullYear(), day.getMonth() + 1, 0).getDate();
    if (w.kind === "weekday" ? n > 5 : w.kind === "week" ? !w.days.includes(n) : w.kind === "month" ? day.getDate() !== Math.min(w.day, last) : false) continue;
    const t = at(day, w.time);
    if (t > from) return t;
  }
  return null;
}

const ordinal = (n: number) => `${n}${n % 100 >= 11 && n % 100 <= 13 ? "th" : ["th", "st", "nd", "rd"][n % 10] ?? "th"}`;
export const monthDay = (n: number) => (n >= 31 ? "last day" : ordinal(n));
export const daysWords = (days: number[]) => [...days].sort((a, b) => a - b).map((d) => (days.length > 1 ? dayShort(d) : DAYS[d - 1])).join(", ");
/** A time as the window says it (lib/clock.ts: as this computer writes it). */
export const timeSaid = (d: Date) => systemClock(d);
const said = (time: string) => timeSaid(at(new Date(), time));
/** When it runs, in a row's few words: "Every weekday at 09:00". */
export function whenWords(w: When, now = new Date()): string {
  if (w.kind === "once") return `Once, ${soon(w.at, now)}`;
  if (w.kind === "week") return `Every ${daysWords(w.days)} at ${said(w.time)}`;
  if (w.kind === "month") return `On the ${monthDay(w.day)} of every month at ${said(w.time)}`;
  return "time" in w ? `${kindWords(w.kind)} at ${said(w.time)}` : kindWords(w.kind);
}
/** A moment by its day, near ones by name: "today 09:00", "tomorrow 09:00", "Mon 09:00", "Jan 4 09:00". */
export function soon(sec: number, now = new Date()): string {
  const d = new Date(sec * 1000), days = Math.round((new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime() - new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime()) / 864e5);
  const day = days === 0 ? "today" : days === 1 ? "tomorrow" : days === -1 ? "yesterday" : Math.abs(days) < 7 ? d.toLocaleDateString("en-US", { weekday: "short" }) : d.toLocaleDateString("en-US", { month: "short", day: "numeric" });
  return `${day} ${timeSaid(d)}`;
}

/** What a message sent later may do, from the mode its conversation is in: no more than runs there without a question. */
export const mayOf = (mode: string, dir: string | null): May => (!dir ? "read" : mode === "full" ? "all" : mode === "auto" ? "folder" : "read");

/** A name from the message until the user gives one: its first words. */
export const nameFrom = (prompt: string) => { const s = prompt.trim().split(/[\n.:;!?]/)[0].trim(); return s.length > 42 ? `${s.slice(0, 42).replace(/\s+\S*$/, "")}…` : s; };

/** Ways to begin, each a message and its sentence. */
export const STARTS: { name: string; about: string; prompt: string; when: When; only_if: OnlyIf; may: May }[] = [
  { name: "Morning brief", about: "What changed since yesterday", when: { kind: "weekday", time: "09:00" }, only_if: { kind: "commits" }, may: "read",
    prompt: "What changed in this project since yesterday? Group it by topic, say who did it, and name anything that looks risky or unfinished." },
  { name: "Nightly tests", about: "Finds what broke, with a fix to look at", when: { kind: "day", time: "02:00" }, only_if: { kind: "commits" }, may: "copy",
    prompt: "Run the whole test suite. If something fails, find out why and fix the cause, not the test." },
  { name: "Reviews waiting for me", about: "Open pull requests that need you", when: { kind: "weekday", time: "13:30" }, only_if: { kind: "command", command: "gh pr list --search review-requested:@me | grep -q ." }, may: "read",
    prompt: "Which pull requests wait for my review? For each: what it does, what to look at closely, and whether its checks pass." },
  { name: "Dependencies", about: "Updates worth having, once a week", when: { kind: "week", days: [1], time: "10:00" }, only_if: null, may: "copy",
    prompt: "Which dependencies have updates? Take the safe ones, run the tests, and list the others with what would break." },
];

export function demo() {
  const same = (got: unknown, want: unknown) => { if (JSON.stringify(got) !== JSON.stringify(want)) throw new Error(`${JSON.stringify(got)}, wanted ${JSON.stringify(want)}`); };
  const from = new Date(2026, 11, 24, 10, 0), next = (w: When, f = from) => { const d = nextOf(w, f); return d && `${d.getMonth() + 1}/${d.getDate()} ${clock(d)}`; };
  same(next({ kind: "day", time: "09:00" }), "12/25 09:00"); same(next({ kind: "day", time: "10:30" }), "12/24 10:30"); same(next({ kind: "day", time: "10:00" }), "12/25 10:00");
  same(next({ kind: "weekday", time: "09:00" }, new Date(2026, 11, 25, 10)), "12/28 09:00"); // Friday, then Monday
  same(next({ kind: "week", days: [1, 4], time: "09:00" }), "12/28 09:00"); same(next({ kind: "week", days: [], time: "09:00" }), null);
  same(next({ kind: "month", day: 31, time: "09:00" }, new Date(2027, 0, 31, 10)), "2/28 09:00"); same(next({ kind: "month", day: 1, time: "09:00" }), "1/1 09:00");
  same(next({ kind: "hour" }), "12/24 11:00"); same(next({ kind: "hour" }, new Date(2026, 11, 24, 23, 59)), "12/25 00:00");
  same(next({ kind: "once", at: from.getTime() / 1000 - 60 }), null); same(next({ kind: "reset" }), null);
  same(whenOf("week", { kind: "day", time: "07:15" }, from), { kind: "week", days: [4], time: "07:15" });
  same([1, 2, 3, 11, 12, 22, 31].map(monthDay), ["1st", "2nd", "3rd", "11th", "12th", "22nd", "last day"]);
  same(daysWords([4, 1]), "Mon, Thu"); same(daysWords([3]), "Wednesday");
  same(nameFrom("Which pull requests wait for my review? For each…"), "Which pull requests wait for my review"); same(nameFrom("Which dependencies have updates that we should take this week"), "Which dependencies have updates that we…");
  same(soon(new Date(2026, 11, 25, 9).getTime() / 1000, from).startsWith("tomorrow "), true); same(soon(new Date(2026, 11, 28, 9).getTime() / 1000, from).startsWith("Mon "), true);
  console.log("automations ok");
}
