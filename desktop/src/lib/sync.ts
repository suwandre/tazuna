// Settings > Sync and the usage page: what the core (src/sync.rs) says about the user's other computers.
import type { Run } from "./usage";

export type SyncComputer = { id: string; name: string; system: string; version: string; /** when it was linked, sent last and was unlinked (milliseconds) */ made: number; seen: number | null; gone: number | null;
  /** this one */ here: boolean; /** the last 30 days: covered by plans, paid, replies */ plan: number; paid: number; runs: number };
export type SyncState = {
  on: boolean; /** "app.tazuna.fyi" */ site: string;
  /** while it is being linked: what the web app has to hear, and once a browser came, the number both show */
  code?: { code: string; link: string } | null; asks?: { number: string; name: string; /** said here already */ same?: boolean } | null;
  /** the server takes no new accounts yet */ closed?: boolean;
  /** why it is linked no more; what went wrong just now */
  ended?: string; error?: string;
  page?: string; computers?: SyncComputer[]; /** when it was sent last (seconds; 0: never) */ sent?: number; trouble?: string | null;
};

/** [the hour's start (seconds), model, provider, on a plan, cost, input, cache write, cache read, output, replies] (src/sync/sums.rs) */
export type HourRow = [number, string, string | null, boolean, number, number, number, number, number, number];
/** The other computers in the usage page's answer; null where nothing is linked. */
export type Synced = { here: string | null; others: { id: string; name: string; gone: boolean; seen: number | null; rows: HourRow[] }[] };

/** Another computer's hours as the usage page counts runs: each stands for as many. */
export const hoursOf = (rows: HourRow[]): Run[] => rows.map(([ts, model, provider, plan, cost, i, w, r, , n]) =>
  ({ ts, hour: true, n, day: "", model: model || "(default)", plan, cost, read: i + w + r, cached: r, provider }));

/** "just now", "4 minutes ago", "3 hours ago", "2 days ago". */
export function agoSaid(ms: number, now = Date.now()): string {
  const min = Math.max(0, Math.floor((now - ms) / 60_000)), many = (n: number, what: string) => `${n} ${what}${n === 1 ? "" : "s"} ago`;
  return min < 1 ? "just now" : min < 60 ? many(min, "minute") : min < 1440 ? many(Math.floor(min / 60), "hour") : many(Math.floor(min / 1440), "day");
}
