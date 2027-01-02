// The page's storage, as this window left it. Another copy of tazuna started beside this one writes to the same file, and from
// then on WebKit refuses every write of this window, for as long as it runs, without an error: it takes them back a moment
// later. What was typed was gone after a look at another chat, and a message long sent stood in every new one (2026-12-31).
// So what this window wrote counts while it runs, and what did not get to the disk is kept in a file of tazuna's own
// (~/.config/tazuna/desktop/unsaved.json) and put back at the next start. Every localStorage call of the page goes through here.
import { invoke } from "@tauri-apps/api/core";

const disk = localStorage, { getItem, setItem, removeItem, clear } = Storage.prototype;
/** What this window wrote, by key; null: taken out. */
const mine = new Map<string, string | null>();
/** Something is in the file. */
let held = false, soon: ReturnType<typeof setTimeout> | undefined, late: ReturnType<typeof setTimeout> | undefined;

/** What the disk does not have goes to the file; an empty file once it has it all. */
const check = () => {
  soon = undefined;
  const left = [...mine].filter(([k, v]) => getItem.call(disk, k) !== v);
  if (!left.length && !held) return;
  held = left.length > 0;
  invoke("keep_unsaved", { left: held ? Object.fromEntries(left) : null }).catch(() => {});
};
// (a refusal is a moment away, and seconds on a busy disk: looked at twice. Once it is known, at once: the app may be quit)
const wrote = (k: string, v: string | null) => {
  mine.set(k, v);
  soon ??= setTimeout(check, held ? 100 : 1000);
  clearTimeout(late); late = setTimeout(check, 6000);
};

/** Before the window is drawn: what the last one could not save. */
export async function restored() {
  const p = Storage.prototype;
  p.getItem = function (k) { const v = this === disk ? mine.get(`${k}`) : undefined; return v === undefined ? getItem.call(this, k) : v; };
  p.removeItem = function (k) { if (this === disk) wrote(`${k}`, null); removeItem.call(this, k); };
  // (over its size it throws, as ever: the words are here all the same)
  p.setItem = function (k, v) { if (this === disk) wrote(`${k}`, `${v}`); setItem.call(this, k, v); };
  p.clear = function () { if (this === disk) for (const k of new Set([...Object.keys(disk), ...mine.keys()])) wrote(k, null); clear.call(this); };
  const left = await Promise.race([invoke<Record<string, string | null> | null>("unsaved"), new Promise<null>((r) => setTimeout(r, 1500, null))]).catch(() => null);
  if (!left || typeof left !== "object") return;
  held = true;
  for (const [k, v] of Object.entries(left)) { if (v == null) localStorage.removeItem(k); else try { localStorage.setItem(k, v); } catch { /* it stays in the file */ } }
}
