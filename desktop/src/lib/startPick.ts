// What new conversations of a kind (a chat, a project) start on: the model and effort last picked by hand.
import type { ModelChoice } from "./tazuna";

/** A saved pick: a model (`url` null: one of Claude's) and its effort, or an effort alone, for the model the core starts on. */
export type StartPick = { model?: string | null; url?: string | null; key_env?: string | null; effort?: string | null };
type On = Pick<ModelChoice, "model" | "url" | "key_env">;

/** Kept in the window, for each kind. */
const START_MODEL = "tazuna.start-model.";
export const savedPick = (kind: string): StartPick | null => { try { return JSON.parse(localStorage.getItem(START_MODEL + kind) ?? "null"); } catch { return null; } };
export const keepPick = (kind: string, p: StartPick) => localStorage.setItem(START_MODEL + kind, JSON.stringify(p));

/** A model picked: it and the effort it runs at from here. */
export const withModel = (c: On & Pick<ModelChoice, "effort">): StartPick => ({ model: c.model, url: c.url ?? null, key_env: c.key_env ?? null, effort: c.effort ?? null });

/** An effort picked on model `on`: it goes with the saved model when that is the one it was picked on, or stands alone on Claude
 * while no model is saved; on any other model it is that conversation's only. */
export const withEffort = (saved: StartPick | null, on: On, effort: string): StartPick | null =>
  saved?.model ? (saved.model === on.model && (saved.url ?? null) === (on.url ?? null) && (saved.key_env ?? null) === (on.key_env ?? null) ? { ...saved, effort } : saved)
    : on.url ? saved : { effort };

/** The pick a new conversation starts on: its kind's own (`mine`). With Claude signed out a Claude pick cannot run, so the
 * other kind's, where that is on a provider (review 12: the first project after a chat on another model started on Sonnet and
 * failed). */
export const startPick = (mine: StartPick | null, other: StartPick | null, claudeOut: boolean): StartPick | null =>
  !claudeOut || mine?.url ? mine : other?.url ? other : null;

/** A check: `npx tsx -e 'import("./src/lib/startPick.ts").then(m => m.demo())'`. */
export function demo() {
  const opus = { model: "claude-opus-5-6", url: null, key_env: null }, old = { model: "claude-opus-5-5" };
  const ds = { model: "deepseek-v4.1-flash", url: "https://api.deepseek.com", key_env: "DEEPSEEK_API_KEY" };
  const same = (what: string, got: unknown, want: unknown) => { if (JSON.stringify(got) !== JSON.stringify(want)) throw new Error(`${what}: ${JSON.stringify(got)}`); };
  const x = withModel({ ...opus, effort: "xhigh" });
  same("a Claude pick is kept with its effort", x, { ...opus, effort: "xhigh" });
  same("a model without levels", withModel(old), { model: "claude-opus-5-5", url: null, key_env: null, effort: null });
  same("its effort changed", withEffort(x, opus, "max"), { ...opus, effort: "max" });
  same("an effort on another model leaves the saved pick", [withEffort(x, old, "low"), withEffort(x, ds, "low")], [x, x]);
  same("the same id on a provider is another model", withEffort(x, { ...opus, url: "https://api.anthropic.com", key_env: "ANTHROPIC_API_KEY" }, "low"), x);
  same("an effort alone, twice", withEffort(withEffort(null, old, "high"), old, "xhigh"), { effort: "xhigh" });
  same("an effort on a provider's model nobody saved", withEffort(null, ds, "max"), null);
  same("signed in: its own kind's", [startPick(x, withModel(ds), false), startPick(null, withModel(ds), false)], [x, null]);
  same("signed out", [startPick(x, withModel(ds), true)?.model, startPick(withModel(ds), x, true)?.model, startPick(x, x, true), startPick({ effort: "xhigh" }, null, true)], [ds.model, ds.model, null, null]);
}
