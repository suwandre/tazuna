// The memory: everything that was said and done in a project, as one wall of words, newest at the foot. A question sends a light up through it, and it
// stays on the exact line.
import { $, $$, calm, make, onSight, wait } from "../shared.ts";

type Word = "u" | "c" | "o"; /** what was asked, a command, what came out of it */
const DAYS: [string, [Word, string, number?][]][] = [
  ["October 28", [["u", "Set up the gateway with Fastify, tests next to the code"], ["c", "npm create fastify@latest"], ["o", "added 214 packages in 6s"], ["u", "Use plain errors, no classes"], ["c", "git commit -m \"Gateway: first routes\""]]],
  ["November 5", [["c", "npm test"], ["o", "31 passed"], ["u", "Why does the login redirect twice?"], ["c", "grep -rn redirect src/auth"], ["o", "src/auth/callback.js:41"], ["u", "Fix it and keep the query string"]]],
  ["November 12", [["c", "docker compose stats"], ["o", "redis 212 MB"], ["u", "We have forty jobs a day. Drop Redis, Postgres can do that", 2], ["c", "npm uninstall ioredis"], ["o", "removed 9 packages"]]],
  ["November 19", [["u", "Add a rate limit per key, 100 a minute"], ["c", "npm test -- limit"], ["o", "7 passed"], ["u", "Make the default 60 and write it into the docs"], ["c", "git push origin feat/limits"]]],
  ["December 3", [["o", "TypeError: cannot read properties of undefined (reading 'id')"], ["u", "That one is back, find out since when"], ["c", "git bisect start HEAD v1.8.0"], ["o", "4f1c2ab is the first bad commit"]]],
  ["December 11", [["u", "Invoices need the tax number on page one"], ["c", "node scripts/invoice.js 20411"], ["o", "wrote out/20411.pdf"], ["u", "A little smaller, and right-aligned"], ["c", "npm test -- invoice"], ["o", "12 passed"]]],
  ["December 17", [["u", "Move the nightly export to 03:00"], ["c", "crontab -l"], ["o", "0 1 * * * /srv/export.sh"], ["u", "And send me a line when it fails"], ["c", "git commit -m \"Export: at three, and says when it fails\""]]],
  ["Monday", [["o", "worker exited with code 137"], ["u", "The worker is gone again, bring it back"], ["c", "docker compose up -d --force-recreate worker", 1], ["o", "worker started"], ["u", "Give it 512 MB from now on"]]],
  ["Tuesday", [["u", "Refunds are off by a cent on some orders"], ["c", "grep -rn roundCents src"], ["o", "src/refunds.js:28"], ["u", "Round once, on the sum"], ["c", "npm test -- refunds"], ["o", "9 passed"]]],
  ["Yesterday", [["o", "401 after 15 minutes"], ["u", "Uploads over 200 MB stop halfway. Renew the token before each part", 0], ["c", "npm test -- upload"], ["o", "18 passed"], ["u", "Good, ship it"]]],
  ["Today", [["u", "The retry test fails on CI but passes here"], ["c", "npm test -- retry"], ["o", "1 failed"], ["u", "Do the same for store credit"], ["c", "git push"]]],
];
const ASK: { ask: string; when: string; says: string; line: string }[] = [
  { ask: "Do you remember when we fixed the upload?", when: "Yesterday, 14:02", says: "Yes. The token expired halfway, so you had it renewed before each part.", line: "npm test -- upload, 18 passed" },
  { ask: "How did we get the worker back?", when: "Monday, 23:41", says: "It ran out of memory. You had it made anew, and gave it 512 MB.", line: "docker compose up -d --force-recreate worker" },
  { ask: "Why did we drop Redis?", when: "November 12, 10:20", says: "For forty jobs a day it was too much. You said Postgres can do that.", line: "npm uninstall ioredis, removed 9 packages" },
];

export function recall() {
  const past = $(".past"), wall = $(".wall", past), light = $(".beam-of", past), found = $(".found", past), picks = $(".pickone"), spots: HTMLElement[] = [];
  const rows = DAYS.map(([day, words], k) => { const p = make("p"), line = make("span", "strip"), sight = make("span", "sight"); sight.append(line); p.append(make("b", "", day), sight); const put = (w: [Word, string, number?][], real: boolean) => w.forEach(([kind, text, spot]) => { const s = make("span", kind, text); if (real && spot !== undefined) spots[spot] = s; line.append(s); }); put(words, true); put(DAYS[(k * 4 + 5) % DAYS.length][1].slice(0, 4), false); return p; }); wall.append(...rows);
  let run = 0; const buttons = ASK.map(({ ask }, i) => { const b = make("button", "", ask) as HTMLButtonElement; b.type = "button"; b.addEventListener("click", () => void find(i)); return b; }); picks.append(...buttons);
  const find = async (i: number) => {
    const me = ++run, spot = spots[i], row = spot.closest("p")!, line = $(".strip", row), { when, says, line: did } = ASK[i]; buttons.forEach((b, k) => b.setAttribute("aria-pressed", String(k === i)));
    found.classList.remove("here"); $$(".hit, .hit-row", wall).forEach((e) => e.classList.remove("hit", "hit-row")); wall.classList.add("searched");
    // (the line moves along until its words stand where there is room for them)
    const room = wall.clientWidth, want = Math.max(line.parentElement!.offsetLeft, Math.min(room * 0.34, room * 0.8 - spot.offsetWidth)); line.style.transform = `translateX(${Math.min(0, want - spot.offsetLeft).toFixed(0)}px)`;
    const y = row.offsetTop + row.offsetHeight / 2; if (!calm.matches) { light.classList.remove("goes-up"); light.style.setProperty("--to", `${y}px`); light.style.setProperty("--from", `${wall.clientHeight}px`); void light.offsetWidth; light.classList.add("goes-up"); await wait(850); if (me !== run) return; }
    row.classList.add("hit-row"); spot.classList.add("hit"); const below = y < wall.clientHeight * 0.55; found.style.top = below ? `${y + 26}px` : ""; found.style.bottom = below ? "" : `${wall.clientHeight - y + 26}px`; found.style.left = `${Math.max(12, want - 8)}px`; found.replaceChildren(make("p", "on-day", when), make("p", "", says), make("code", "", did)); await wait(calm.matches ? 0 : 200); if (me === run) found.classList.add("here");
  };
  onSight(past, () => void find(0));
}
