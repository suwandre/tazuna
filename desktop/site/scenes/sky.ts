// Automations: the sentence that makes one, as in the app, in front of the sky at that hour. Each of its words can be changed; until somebody does, it
// goes through three that people make.
import { $, calm, inSight, make, say, wait } from "../shared.ts";

const WORDS = {
  task: ["Tell me what changed", "Run the tests and fix what fails", "Write the release notes"],
  day: ["weekday", "night", "Friday"],
  hour: ["09:00", "02:00", "16:00"],
  only: ["if something came in", "whatever happened"],
}, SKY = ["dawn", "dark", "dusk"], DAYS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
type Key = keyof typeof WORDS;
/** What came of each on a day; "" where nothing had come in. */
const CAME = [["11 commits, one looks risky", "4 commits, all in the docs", "", "7 commits by two people", "3 commits, one unfinished", "", ""], ["412 pass", "1 failed, fixed on a branch", "", "412 pass", "412 pass", "", ""], ["2 things are new", "3 things are new", "", "5 things are new", "A draft, nine changes", "", ""]];
const ON = [(d: number) => d < 5, () => true, (d: number) => d === 4];

export function sky() {
  const at: Record<Key, number> = { task: 0, day: 0, hour: 0, only: 0 }, stage = $(".sky"), wish = $(".wish"), week = $(".week"); let mine = false;
  const word = (k: Key) => { const b = make("button") as HTMLButtonElement; b.type = "button"; b.append(make("span", "", WORDS[k][0])); b.addEventListener("click", () => { mine = true; at[k] = (at[k] + 1) % WORDS[k].length; if (k === "day") at.hour = at.day; show(); }); return b; }, all: Record<Key, HTMLButtonElement> = { task: word("task"), day: word("day"), hour: word("hour"), only: word("only") };
  /** A mark never stands alone at the start of a line. */
  const with1 = (b: HTMLElement, mark: string) => { const s = make("span", "holds"); s.append(b, mark); return s; }; wish.replaceChildren(all.task, " every ", all.day, " at ", with1(all.hour, ","), " ", with1(all.only, "."));
  const days = DAYS.map((d) => { const l = make("li"); l.append(make("b", "", d), make("i"), make("span")); week.append(l); return l; });
  const show = () => {
    for (const k of Object.keys(all) as Key[]) { say($("span", all[k]), WORDS[k][at[k]]); all[k].ariaLabel = `${WORDS[k][at[k]]}, change it`; } stage.dataset.sky = SKY[at.hour];
    days.forEach((l, d) => { const runs = ON[at.day](d), came = CAME[at.task][d]; l.dataset.ran = !runs ? "off" : came || at.only ? "ran" : "left"; say($("span", l), !runs ? "" : came || (at.only ? "Nothing new" : "Nothing came in, left out")); });
  };
  show(); if (calm.matches) return;
  void (async () => { for (;;) { await wait(7000); if (mine) return; if (!inSight(stage) || stage.matches(":hover, :focus-within")) continue; const n = (at.day + 1) % 3; at.task = at.day = at.hour = n; show(); } })();
}
