// A receipt as a picture to share (review 55): what it says, in the slip's own words and figures (components/Receipt.tsx
// makes it), and the one that is open (components/ReceiptPicture.tsx draws it, loaded on the first one).
import { useSyncExternalStore } from "react";

/** A figure, with a fainter one after it ("48.2k", "94.1%"). */
export type Cell = string | [string, string];
export type Row = { /** its number */ n?: string; name: string;
  /** its name is the user's own words: on the picture only where they pick it, else its share of the dearest, as a bar */
  own?: boolean; part?: number; cells: Cell[]; /** several rows as one */ faint?: boolean };
export type Said = {
  /** "This answer cost", "This conversation cost" */ of: string; /** when it ended, Unix ms */ at?: number;
  /** what was asked for, in the user's words: on the picture only where they pick it */ asked?: string;
  /** the amount alone, or words where there is none ("Not billed"), and what stands before it ("about") */ amount: string; near?: string;
  /** under it, a line each */ said: string[];
  heads: string[]; rows: Row[]; total?: Row; /** each payer's part, where there are several */ sums: [string, string][];
  notes: string[];
  /** what the cache spared: in words, what it would have cost, and the part that was paid */ saved?: { said: string; bare: string; part: number };
};

let open: Said | null = null, back: HTMLElement | null = null;
const listeners = new Set<() => void>();
/** Opens the picture of `said`; null shuts it, and the keyboard goes back to what opened its slip, where that slip is shut
 * by now (the conversation's, over the message box): before the dialog's own turn, which knows only the message box. */
export function share(said: Said | null) {
  if (said) back = (document.activeElement as HTMLElement | null)?.closest<HTMLElement>("[data-opens-slip]")?.querySelector("button") ?? null;
  else { const to = back; setTimeout(() => { if (to?.isConnected && (!document.activeElement || document.activeElement === document.body)) to.focus({ preventScroll: true }); }); }
  open = said;
  listeners.forEach((l) => l());
}
export const useShared = () => useSyncExternalStore((l) => { listeners.add(l); return () => { listeners.delete(l); }; }, () => open);

/** What stands on the picture, for a screen reader: the user's words only where they are on it. */
export function aloud(s: Said, mine: boolean): string {
  const cells = (r: Row) => r.cells.flatMap((c, i) => { const v = typeof c === "string" ? c : c.join(" "); return v ? [`${s.heads[i + 1] ?? ""} ${v}`.trim()] : []; }).join(", ");
  const row = (r: Row) => [[r.n ? `${s.heads[0]} ${r.n}` : "", r.own && !mine ? "" : r.name].filter(Boolean).join(", "), cells(r)].filter(Boolean).join(": ");
  return [mine && s.asked ? `“${s.asked}”` : "", [s.of, s.near, s.amount].filter(Boolean).join(" "), ...s.said, ...s.rows.map(row), s.total ? row(s.total) : "",
    ...s.sums.map((p) => p.join(" ")), ...s.notes, s.saved ? `${s.saved.said}, ${s.saved.bare}` : ""].filter(Boolean).join(". ").replace(/\u00a0/g, " ");
}

/** The user's words for a picture: one paragraph, cut at a word where it is long. */
export function asWords(text: string, most = 220): string {
  const t = text.replace(/\s+/g, " ").trim();
  return t.length <= most ? t : `${t.slice(0, most).replace(/\s+\S*$/, "")}…`;
}

/** Of many rows the first and the last ones, those between as one (`sum` says them together). */
export function fewer<T>(rows: T[], most: number, sum: (between: T[]) => T): T[] {
  if (rows.length <= most) return rows;
  const head = Math.ceil((most - 1) / 2), tail = most - 1 - head;
  return [...rows.slice(0, head), sum(rows.slice(head, rows.length - tail)), ...rows.slice(rows.length - tail)];
}

export function demo() {
  const got = [asWords(" a\n b "), asWords("one two three four", 12), asWords("wordwordword", 5)].join("|");
  if (got !== "a b|one two…|wordw…") throw new Error(`picture words: ${got}`);
  const few = (n: number, most: number) => fewer(Array.from({ length: n }, (_, i) => `${i + 1}`), most, (b) => `(${b.length})`).join(" ");
  if (few(4, 5) !== "1 2 3 4" || few(5, 5) !== "1 2 3 4 5" || few(9, 5) !== "1 2 (5) 8 9" || few(9, 4) !== "1 2 (6) 9") throw new Error(`picture rows: ${few(9, 5)}, ${few(9, 4)}`);
  const s: Said = { of: "This conversation cost", near: "about", amount: "$2", asked: "Fix it", said: ["2 turns"], heads: ["Turn", "Calls", "Price"], rows: [{ n: "1", name: "Fix the retry", own: true, cells: ["3", ["$2", "all"]] }, { name: "2 more turns", cells: ["", "$0"] }], total: { name: "Total", cells: ["3", "$2"] }, sums: [["Paid to SubRouter", "$2"]], notes: ["A note"], saved: { said: "Saved $1", bare: "$3 without cache", part: 0.6 } };
  const said = [aloud(s, false), aloud(s, true)].join("|");
  if (said !== "This conversation cost about $2. 2 turns. Turn 1: Calls 3, Price $2 all. 2 more turns: Price $0. Total: Calls 3, Price $2. Paid to SubRouter $2. A note. Saved $1, $3 without cache|“Fix it”. This conversation cost about $2. 2 turns. Turn 1, Fix the retry: Calls 3, Price $2 all. 2 more turns: Price $0. Total: Calls 3, Price $2. Paid to SubRouter $2. A note. Saved $1, $3 without cache") throw new Error(`picture aloud: ${said}`);
  console.log("picture ok");
}
