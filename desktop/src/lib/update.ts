// Updates of the app itself (src-tauri update_check, update_download, update_apply): looked for at start and hourly; a snackbar says
// when there is one and installs it on the user's word (Settings has the button too). Below, the same for the CLIs tazuna runs
// (Claude Code: cli_versions, cli_update), and a restart after one, since open conversations keep the CLI they started with.
import { getVersion } from "@tauri-apps/api/app";
import { invoke } from "@tauri-apps/api/core";
import { useSyncExternalStore } from "react";
import { inTauri } from "./tazuna";
import { dismissKey, toast } from "./toast";

export type UpdateState = { version?: string; notes?: string; installing?: boolean;
  /** while installing: the bytes downloaded and the whole (when the server says it), then "installing" */
  got?: number; total?: number | null; stage?: "downloading" | "waiting" | "installing" };
let state: UpdateState = {};
// the version a snackbar has said is out (said once, not at every hourly check)
let announced = "";
const listeners = new Set<() => void>();
const set = (s: UpdateState) => { state = s; listeners.forEach((l) => l()); };
/** Whether a reply runs in any conversation, or a commit's or a push's step (App sets it): an update installs once none does. */
let replying = () => false;
export const setReplying = (f: () => boolean) => { replying = f; };
/** The commands at work in terminals, and the question whether they may end (App sets both). */
let commands: { keys: () => string[]; ask: () => Promise<boolean> } = { keys: () => [], ask: async () => true };
export const setCommands = (c: typeof commands) => { commands = c; };
/** Before tazuna starts again. `ask`: your word where a command in a terminal would end with it, each asked about once (false:
 * not now). `wait`: for replies and git steps by itself (`waits` hears of it), then asks for a command started meanwhile. */
function beforeRestart() {
  const told = new Set<string>();
  const ask = async () => { const now = commands.keys(); if (now.every((k) => told.has(k))) return true; now.forEach((k) => told.add(k)); return commands.ask(); };
  const wait = async (waits: () => void) => { if (replying()) waits(); while (replying()) await new Promise((r) => setTimeout(r, 1000)); return ask(); };
  return { ask, wait };
}
/** An update that was put off: its snackbar again, for later. */
const later = () => { announced = ""; void checkUpdate(); };
export const useUpdate = () => useSyncExternalStore((l) => { listeners.add(l); return () => { listeners.delete(l); }; }, () => state);

/** Looks for a newer version; `told` says "up to date" for a while when there is none (a check the user asked for);
 * "inline" (the status bar's version) says it where it was asked, not in a dialog: the answer comes back. */
export async function checkUpdate(told: boolean | "inline" = false): Promise<"new" | "none" | "error" | undefined> {
  if (!inTauri || state.installing) return;
  const inline = told === "inline";
  try {
    const u = await invoke<{ version: string; notes?: string } | null>("update_check");
    if (u) set({ version: u.version, notes: u.notes });
    // the snackbar says it, and only it (the sidebar's row and Settings' line went in 0.1.60): a new version once, staying
    // until installed or closed; a check the user asked for also when there is none
    // asked for (Check for updates): the answer in the middle, over a dimmed window, until closed; found by the hourly
    // check: a snackbar at the bottom, which does not stop the work
    const now = told ? await getVersion().catch(() => "") : "";
    if (u && (told || announced !== u.version)) {
      announced = u.version;
      const notes = u.notes && u.notes !== `tazuna desktop ${u.version}` ? `${u.notes}\n\n` : "";
      // one at a time: two releases an hour apart stacked "0.1.109 is out" over "0.1.110 is out" (the user, 2026-11-23);
      // either button installed the newest (update_download looks again), but the older one read as installing it
      toast(`tazuna desktop ${u.version} is out`, { key: "update", kind: "info", sticky: true, modal: !!told, action: { label: "Install and restart", run: () => installUpdate() },
        detail: `${notes}You have ${now || "an older version"}. tazuna restarts once no reply is running.` });
    } else if (!u && told && !inline) toast("You're up to date", { kind: "ok", modal: true, detail: `tazuna desktop ${now} is the newest version.` });
    // asked for: the CLIs tazuna runs too, their registry now
    if (told === true) await checkClis(true);
    return u ? "new" : "none";
  } catch (e) {
    if (told) toast("Could not check for updates", { kind: "error", modal: !inline, detail: String(e) });
    else console.error(`update check: ${e}`);
    return "error";
  }
}

/** Downloads and checks the signature, waits while a reply runs, then installs and restarts (the conversations' cores
 * stop; they stay resumable). A restart in the middle of a reply stopped its work (the user, 2026-12-06). The download's
 * progress comes as "update-progress" events and shows at the bottom until the restart (Toaster): GitHub's release
 * storage served the 6 MB at 80-200 KB/s on 2026-11-18, and "Installing…" alone read as stuck for a minute. */
export async function installUpdate() {
  const may = beforeRestart();
  if (!(await may.ask())) return later();
  set({ ...state, installing: true, stage: "downloading", got: 0, total: null });
  const { listen } = await import("@tauri-apps/api/event");
  const off = await listen<{ got?: number; total?: number | null; installing?: boolean }>("update-progress", (e) =>
    set({ ...state, ...(e.payload.installing ? { stage: "installing" } : { got: e.payload.got, total: e.payload.total }) }));
  try {
    await invoke("update_download");
    if (await may.wait(() => set({ ...state, stage: "waiting" }))) await invoke("update_apply");
    else { set({ ...state, installing: false, stage: undefined }); later(); }
  }
  catch (e) { set({ ...state, installing: false, stage: undefined }); toast(`The update failed: ${e}`, { kind: "error" }); }
  finally { off(); }
}

/** "2.1 of 6.0 MB" */
export const progressText = (s: UpdateState) => {
  const mb = (n: number) => (n / 1e6).toFixed(1);
  return s.stage === "installing" ? "Installing… tazuna restarts by itself"
    : s.stage === "waiting" ? "Update ready: tazuna restarts once the work here is done"
    : `Downloading${s.version ? ` ${s.version}` : ""}: ${mb(s.got ?? 0)}${s.total ? ` of ${mb(s.total)}` : ""} MB`;
};

export function watchUpdates() {
  if (!inTauri) return () => {};
  const first = setTimeout(() => { checkUpdate(); checkClis(); }, 5000);
  // hourly (12-hourly until 0.1.55: a fix waited half a day to arrive); one small request to GitHub each time. The CLIs' registry
  // is asked once a day (the core keeps its answer); the hourly look sees an update made outside tazuna
  const every = setInterval(() => { checkUpdate(); checkClis(); }, 3600 * 1000);
  return () => { clearTimeout(first); clearInterval(every); };
}

/** A CLI tazuna runs, as `tazuna clis` says it (versions.rs). */
type Cli = { name: string; bin: string; installed: string; newest: string | null; behind: boolean; command: string };
// the releases a snackbar has said are out ("claude@2.1.355"), each once
const saidClis = new Set<string>();

/** Looks for newer releases of the CLIs tazuna runs (Claude Code: Opus and Sonnet 5.6 came with one, 2026-12-21, and the
 * model picker lists what the installed claude lists). `told`: the user asked (Check for updates), so the registry is asked
 * now and the answer comes in the middle, as the app's own. */
export async function checkClis(told = false) {
  if (!inTauri) return;
  try {
    const clis = (await invoke<Cli[] | null>("cli_versions", { fresh: told })) ?? [];
    for (const c of clis.filter((c) => c.behind && (told || !saidClis.has(`${c.bin}@${c.newest}`)))) {
      saidClis.add(`${c.bin}@${c.newest}`);
      toast(`${c.name} ${c.newest} is out`, { key: `cli-${c.bin}`, kind: "info", sticky: true, modal: told, action: { label: `Update ${c.name}`, run: () => updateCli(c) },
        detail: `You have ${c.installed}. tazuna runs \`${c.command}\` for you. Conversations already open keep the ${c.name} they started with until tazuna restarts.` });
    }
  } catch (e) {
    if (told) toast("Could not check Claude Code for updates", { kind: "error", modal: true, detail: String(e) });
    else console.error(`cli check: ${e}`);
  }
}

/** Runs the CLI's own update (`claude update`: ~300 MB for the native build, so a minute or more), then says how it went. The
 * open conversations' cores still run the old one: a restart (once no reply runs) starts them on the new one. */
export async function updateCli(c: Cli) {
  const key = `cli-${c.bin}`;
  toast(`Updating ${c.name}…`, { key, kind: "info", sticky: true });
  try {
    const r = await invoke<{ ok: boolean; before?: string; after?: string; output?: string; models_changed?: boolean }>("cli_update", { bin: c.bin });
    if (!r.ok) throw new Error(`${r.output || "it said nothing"}\n\nRunning \`${c.command}\` in a terminal shows more.`);
    if (r.after && r.after === r.before) {
      toast(`${c.name} is up to date`, { key, kind: "ok", modal: true, detail: r.output || `${c.name} ${r.after} is the newest version.` });
      return;
    }
    toast(`${c.name} updated to ${r.after ?? c.newest}`, { key, kind: "ok", modal: true, action: { label: "Restart tazuna", run: () => restartWhenIdle() },
      detail: `${r.models_changed ? "Its models are in the model picker now. " : ""}Conversations already open still run ${r.before ?? c.installed} until tazuna restarts; they come back after it.` });
  } catch (e) {
    toast(`Could not update ${c.name}`, { key, kind: "error", modal: true, detail: e instanceof Error ? e.message : String(e) });
  }
}

/** tazuna started again once no reply runs (a restart in the middle of one stopped its work; the user, 2026-12-06): every
 * conversation's core stops and comes back with the CLI as installed now. */
export async function restartWhenIdle() {
  const may = beforeRestart();
  if (!(await may.ask()) || !(await may.wait(() => toast("tazuna restarts once the work here is done", { key: "restart", kind: "info", sticky: true })))) return dismissKey("restart");
  await invoke("relaunch").catch((e) => toast(`Could not restart: ${e}`, { kind: "error" }));
}
