// The window's one clock, as this computer writes the time. The web view goes by the language alone: an English Mac in a
// country with 24 hours read "9:39pm" here under a menu bar of 21:39, and "9:00 AM" on the automations (review 55). The shell
// asks the system; its answer is kept for the first words of the next start.
const KEPT = "tazuna.clock24";
const kept = () => { try { return localStorage.getItem(KEPT); } catch { return null; } };
let day24 = kept() ? kept() === "1" : !new Intl.DateTimeFormat(undefined, { hour: "numeric" }).resolvedOptions().hour12;

/** The day has 24 hours here (not am and pm). */
export const hours24 = () => day24;

/** A time of day: "9:39pm", "2pm"; "21:39", "14:00" where the day has 24 hours. */
export function clock(d: Date, long = day24): string {
  const h = d.getHours(), m = String(d.getMinutes()).padStart(2, "0");
  return long ? `${String(h).padStart(2, "0")}:${m}` : `${h % 12 || 12}${m === "00" ? "" : `:${m}`}${h < 12 ? "am" : "pm"}`;
}

/** Takes the system's own way from the shell; true where the window wrote it another way until now. */
export function clockIs(long: boolean | null | undefined): boolean {
  if (long == null) return false;
  try { localStorage.setItem(KEPT, long ? "1" : "0"); } catch { /* no storage: asked again at the next start */ }
  const other = long !== day24;
  day24 = long;
  return other;
}

export function demo() {
  const at = (h: number, m: number) => new Date(2026, 11, 25, h, m), got = [clock(at(21, 39), false), clock(at(14, 0), false), clock(at(0, 5), false), clock(at(12, 0), false), clock(at(21, 39), true), clock(at(9, 0), true), clock(at(0, 5), true)].join(" ");
  if (got !== "9:39pm 2pm 12:05am 12pm 21:39 09:00 00:05") throw new Error(`clock: ${got}`);
  const was = hours24();
  if (clockIs(null) || clockIs(was) || !clockIs(!was) || hours24() === was || !clockIs(was)) throw new Error("the system's way");
  console.log("clock ok");
}
