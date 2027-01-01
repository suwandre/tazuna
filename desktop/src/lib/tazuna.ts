// The bridge to tazuna's core (src-tauri/src/main.rs runs one `tazuna app-server` per open conversation, a "thread").
// Commands go to the thread on screen (`use`); views come from every thread, tagged. Outside the Tauri window (a plain
// browser preview) there is no core: the app shows its demo data instead.
import type { Computers } from "./computers";
import { farPageIs, type FarPage } from "./farpages";
import type { Asked } from "./onpage";
import type { Automations, Draft } from "./automations";
import type { Ears } from "./hearing";
import { savedPick, type StartPick } from "./startPick";
import type { Question } from "./asking";
import type { PhoneState } from "./phone";
import type { Synced, SyncState } from "./sync";
import { sized } from "./svg";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/** `earlier`: an earlier conversation of the project picked for the message (`@` or "Continue from…"): the core sends a
 * summary of it in front (core 0.3.0) */
export type SendDraft = { text: string; files?: string[]; earlier?: Earlier };
export type Earlier = { id: string; title: string };

/** The thread commands go to: the one on screen. */
let current = "";
const to = <T = unknown>(cmd: string, args: Record<string, unknown> = {}) => tell<T>(cmd, { tid: current, ...args });
/** The threads whose core is being started, until it is there. An op meant for one waits for it, as does its end: the shell
 * refused the op ("that conversation is not running") and nobody asked again, so on a busy computer a conversation stood
 * there without knowing who makes its pictures; an end that came that early left the core running. A message does not wait:
 * refused, it is back in the box. */
const starting = new Map<string, Promise<void>>();
const tell = <T = unknown>(cmd: string, args: Record<string, unknown> & { tid: string }): Promise<T> => {
  const there = cmd === "op" || cmd === "stop" ? starting.get(args.tid) : undefined;
  return there ? there.then(() => invoke<T>(cmd, args)) : invoke<T>(cmd, args);
};
const begun = (tid: string, up: Promise<unknown>) => {
  const there: Promise<void> = new Promise((go) => {
    // (what waited goes a moment later: first what the starter has to say, the conversation it resumes)
    const end = () => { if (starting.get(tid) === there) starting.delete(tid); setTimeout(go, 0); };
    up.then(end, end);
  });
  starting.set(tid, there);
};
export type Handed = { id: string | null; dir: string; home?: boolean; mode: string; model: string; effort: string; url: string | null; key_env: string | null };

/** A message from a thread's core, unwrapped: `type` says what it is (view, models, diff, settings, sessions). */
type Tagged<T> = { tid: string; msg: T & { type?: string } };
const on = <T,>(type: string, cb: (m: T, tid: string) => void) =>
  listen<Tagged<T>>("tazuna-view", (e) => { if (e.payload.msg.type === type) cb(e.payload.msg, e.payload.tid); });
/** An op whose core answers `moved` (a move, a project's change): resolves when it is done, throws with what went wrong. */
type Moved = { ok: boolean; error?: string | null; ids?: string[] | null; req?: number; undo?: number | null };
let asks = 0;
const done = async (msg: Record<string, unknown>) => (await answered("moved", msg)).ids ?? [];
/** An op's own answer of the kind `type`. */
const answered = async (type: string, msg: Record<string, unknown>, tid = current) => {
  const req = ++asks;
  let answer: (m: Moved) => void = () => {};
  const reply = new Promise<Moved>((res) => (answer = res));
  // listening before it is sent: a quick answer is not missed. Its own answer: of two asked at once, each took the first
  const off = await on<Moved>(type, (m, from) => { if (from === tid && m.req === req) answer(m); });
  try {
    await tell("op", { tid, msg: { ...msg, req } });
    const m = await reply;
    if (!m.ok) throw new Error(m.error ?? "not done");
    return m;
  } finally { off(); }
};
/** The newest `seq` applied per thread and kind of usage reply (usage_sources, accounts_credits: the core numbers each op's
 * replies); a thread's core started again counts from the start. */
const seqs = new Map<string, number>();
/** Whether a reply is to be applied: not one older than a reply already applied (two quick switches answered out of order
 * put back the first). Every listener of the same reply gets it (equal passes). */
export function newer(seen: Map<string, number>, key: string, seq: number | undefined) {
  if (seq == null) return true;
  if (seq < (seen.get(key) ?? -Infinity)) return false;
  seen.set(key, seq);
  return true;
}
/** A number for each usage request (Settings): its reply says it back as `req`, so the window knows which click a reply
 * answers. */
let usageReqs = 0;
export const usageReq = () => ++usageReqs;
const forgetSeqs = (tid: string) => { for (const k of [...seqs.keys()]) if (k.startsWith(`${tid}\n`)) seqs.delete(k); };
/** A usage reply's listener: replies older than one applied are dropped. */
const onSeq = <T extends { seq?: number },>(type: string, cb: (m: T, tid: string) => void) => on<T>(type, (m, tid) => { if (newer(seqs, `${tid}\n${type}`, m.seq)) cb(m, tid); });

export type ViewBlock =
  /** `queued`: a message the core holds while a reply (or its checks) runs, drawn at the end until it starts (core 0.1.228) */
  | { kind: "prompt"; text: string; queued?: boolean }
  /** an earlier conversation picked for the message before it (core 0.3.0, recap.rs): the summary that went in front of it,
   * whole, and its size at about 4 characters a token. `chats`: the ones the message names by their IDs, where it is for those */
  | { kind: "earlier"; id: string; title: string; text: string; tokens: number; chats?: { handle: string; id: string; title: string }[] | null }
  /** `check`: the reply's answer to the own loop's pass note, split off its words (newer cores): a quiet line in the fold */
  | { kind: "text"; text: string; live: boolean; check?: string }
  | { kind: "thinking"; tokens: number; live: boolean; text?: string }
  | { kind: "tool"; id: string; name: string; input: Record<string, unknown> | null; result?: string; error: boolean; declined?: boolean; secs?: number; running: boolean; stopped?: boolean;
      /** a command's tests, passed and failed, where its output sums them up (newer cores) */
      tests?: [number, number] | null;
      /** not allowed, and not by you; a command whose exit code a pipe hides (session.rs `no`, `unclear`) */
      refused?: boolean; unclear?: boolean;
      /** what a model for that job made here, while it does and after (lib/making.ts) */
      made?: import("./making").Made | null }
  | { kind: "done"; ok: boolean; secs: number; turns: number; cost: number; usage: Usage; stopped: boolean;
      /** the end of what the user had made at the box (`/image`): no reply */ made?: boolean;
      routed_chat?: boolean;
      /** a failed turn that waits for something of the user's: another key, signing in again, money on the account */
      need?: import("./types").Need;
      /** this reply's own share of the totals (core 0.1.183; before, only the totals); null: no amount can be told (a stopped
       * turn on a model without list prices in the core), and none is in the totals */
      run_cost?: number | null; run_usage?: Usage;
      /** when the reply ended, Unix ms (core 0.3.8) */
      ended_at?: number;
      /** `run_cost` is tazuna's estimate at list prices (nobody reported it: a stopped turn, a hard stop, a crash);
       * `uncounted`: tries the provider may have billed that are not in it (empty replies sent again, timed-out ones) */
      estimate?: boolean; uncounted?: number;
      /** what recordings listened to on the way cost, by who was paid (hear.rs): in `run_cost`, in none of the calls, paid on a plan too */ heard?: [who: string, cost: number, /** "see": a picture looked at, "make": something made, else a recording listened to */ what?: string][];
      /** what subagents on other models cost (team.rs), by who was paid, and whether on a plan: in `run_cost`, in none of the calls */ helped?: [string, number, boolean][];
      /** on a provider that names neither who answered nor the cost (SubRouter): the account's balance before and after, or
       * the cheapest price there */ basis?: "balance" | "at_least" | "rest_next";
      /** how this turn was paid, as it ran (a receipt takes nothing from the conversation's model of now): the model's id,
       * whether it ran on the Claude plan (not billed), who was paid, and the dollars per million input, cached input and
       * output tokens (a cache write's surcharge is not in them: each call's `cost` holds it). Absent from a core before
       * these and on turns saved before them; absent or null is not known, never false. `providers`: the turn's calls went
       * to more than one (the own loop changed route inside it), in order; `provider` and `price_m` are then null.
       * `sub_calls`: its subagents' model calls, which are in its cost and not among `calls`. */
      model?: string; plan?: boolean; provider?: string | null; price_m?: [number, number, number] | null; providers?: string[]; sub_calls?: number;
      /** it compacted the conversation (claude's /compact or its own mid-turn, the own loop's): some or all of its cost went
       * there (newer cores) */
      compaction?: boolean }
  /** `rejected`: the error of a send the core refused, its text sent back to the box (send_rejected; newer cores) */
  | { kind: "notice"; text: string; error: boolean; ended?: boolean; rejected?: boolean;
      /** a retry notice while the retry is on: the next try (epoch ms) and the tries so far (newer cores) */
      retry_at?: number; tries?: number;
      /** how many tries there are at most, where the core knows (claude says so) */ of?: number }
  /** tazuna's own check of a reply; `stopped` and `whole` (its last check after fix rounds: what all rounds came to): newer cores */
  | { kind: "verify"; cmd: string; ok?: boolean | null; secs: number; round?: number; timed_out?: boolean; cannot_run?: boolean; no_tests?: boolean; stopped?: boolean; output?: string;
      whole?: { fixes: number; cost: number | null; plan: boolean; secs: number; estimate: boolean; basis?: "balance" | "at_least" | null } };
type Usage = { input: number; cache_write: number; cache_read: number; output: number };
export type View = {
  blocks: ViewBlock[]; model: string; effort: string; cwd: string; profile: string; mode: string; activity: string;
  model_restore?: { model: string; waiting: boolean } | null;
  /** the saved pick a conversation starts on was taken in: until then `model` and `effort` are the core's own start (newer cores) */
  restored?: boolean;
  /** `context_window` null: the model's window is not known (a local model), and no share of it is shown */
  cost: number; usage: Usage; turns: number; context: number; context_window?: number | null;
  /** the model's whole window where `context_window` is what of it a request may fill (the own loop: less the output the
   * provider counts against it), else absent */
  context_window_full?: number | null; tasks?: Task[]; subagents?: Sub[]; /** what the agent means to do, in its own words */ plan?: PlanItem[]; /** a `/build` that reads before it sets its plan */ planning?: boolean; /** its model sent a picture back: it takes none */ blind?: boolean; limits?: [number, number]; limits_at?: number | null; limits_reset?: number | null; balance?: number | null;
  /** what an untrusted folder's config would run (it runs lean until trusted) */
  untrusted?: string | null;
  /** the project's own checks that wait for the user's yes in a folder tazuna is new in (core 0.22.0 on) */
  unchecked?: string | null;
  /** the conversation's session: claude's id, or the own loop's ("own-...") (null before the first reply, and right after a
   * change of model or a first message's Retry until the new session has its id: never a new conversation then) */
  session_id?: string | null;
  /** every earlier session this conversation goes on from (a change of model, a Retry), oldest first */
  earlier_sessions?: string[];
  /** the oldest open permission question (text made safe by the core) */
  /** `risky`: the command is destructive (in every mode since 0.20.1, before that in auto alone), `risky_why` why (newer cores; the note says so
   * before them) */
  asking?: { id?: string; tool: string; what: string; note: string; once: boolean; queued: number; reviewing?: boolean; risky?: boolean; risky_why?: string; /** the agent that asks: "the agent “check the tests”" */ by?: string;
    /** Claude's own questions, answered with a choice for each (`answerWith`), and a plan to be read before it is approved */ questions?: Question[]; plan?: string;
    /** in the browser: whether the agent may use a site at all, or press something there that sends, buys or deletes (`shot`: a
     * picture of that place on the page) */ page?: Asked;
    /** no permission but something to know, with its own two answers: Firecrawl is about to be asked for the first time */
    notice?: { title: string; text: string; yes: string; no: string; /** what is to be made (making.ts) */ job?: string };
    /** before something dear is made (lib/making.ts) */ make?: import("./making").MakeAsk } | null;
  /** the turns that changed files: where their card goes (`at_block`, a done block) and what they changed */
  changes?: { turn: number; at_block: number; undone: boolean; can_undo: boolean; can_redo?: boolean; files: { path: string; added: number | null; removed: number | null; status: string; /** another conversation in the folder may have written it: Undo leaves it alone (newer cores) */ shared?: boolean; /** over 10 MB and not in git: no copy of it, `shared` too */ big?: boolean }[] }[];
  /** the messages "edit from here" can go back to: checkpoint and the message's block */
  edit_points?: { cp: number; block: number }[];
  /** each model call: the block it began at, its tokens (fresh: sent uncached or written into the cache), its cost at the
   * model's prices, its timing (null: in flight or not measured) */
  /** `model` (with `role`, e.g. "explorer", and `provider`, who was paid for it): the call's own model, sent together with a
   * `cost` fixed when the call began; without it `cost` is a rough figure, which the window does not show. `estimate`: the
   * cost is at list prices (claude's calls: its exact total comes with the result alone); else it is what the own loop
   * charged, and a turn's calls add up to its `run_cost` */
  /** `cost` null: not known (the provider reported no usage, or the call was cut off by a stop) */
  calls?: { block: number; fresh: number; cached: number; out: number; cost: number | null; first_ms: number | null; tps: number | null; total_ms: number | null;
    model?: string; role?: string | null; provider?: string | null; estimate?: boolean;
    /** it ran on a plan (at API prices, not billed; newer cores) */
    plan?: boolean; /** it read next to nothing back of what the step before had sent, and why (the own loop; newer cores) */ lost?: { why: string; idle_ms: number | null } }[];
  /** the model call in flight (null between calls and while it waits to be tried again; newer cores): when it began (its
   * answering try) and its first token came (epoch ms), its output so far as the core estimates it while it streams and the
   * pieces streamed, its input and the cached part (exact on Claude, else from the context), the input's cost and the
   * output's price per million at its prices (null: a rough figure, not shown), and its row in `calls`. Its exact numbers
   * come in `calls` at its end (lib/live.ts). */
  live?: { started: number; first: number | null; out: number; deltas: number; in: number; cached: number; in_cost: number | null; out_m: number | null; row: number } | null;
  /** Claude's cache (null on the own loop and before claude's first call; newer cores): the life claude wrote it with (5
   * minutes or an hour), until when it stays warm (epoch ms; a call in flight renews it), what the next message re-reads
   * once it is cold, in tokens and ≈ dollars at API prices (null: too small to mention, or no price for the model), whether
   * the plan pays (not an API key, Bedrock or a gateway), and whether claude takes /compact here (none in a plain chat or
   * the Lean profile: claude starts there with no commands) */
  cache?: { ttl_ms: number; warm_until: number; rebuild: number | null; rebuild_usd: number | null; plan: boolean } | null;
  /** the own loop's cache, which no provider gives a life (null on Claude, with a small context, while a call runs, where
   * cached input costs no less, and after a change of model or provider; newer cores): from when on it has probably expired
   * (epoch ms), what the next message re-reads then, and what that costs (null on a plan) */
  own_cache?: { cold_from: number; tokens: number; usd: number | null } | null;
  /** the session takes /compact: the own loop always (its engine compacts, 2026-11-27), Claude where its claude lists it
   * (none in a plain chat or the Lean profile) */
  compact?: boolean;
  /** a compaction runs (claude's or the own loop's summary call, by /compact or by itself): the Working row says so, and
   * since when (`compacting_since`, epoch ms; newer cores) for its time */
  compacting?: boolean; compacting_since?: number | null;
  /** the provider holds the call open with nothing out yet (the core's keep-alive note, "… no output yet (60 s)"; null
   * otherwise; newer cores): the Working row says so instead of "thinking" (review 16) */
  waiting?: string | null;
  /** since when the running reply has had no word (epoch ms), while no answer has begun (`live` null: Claude says a call only
   * once its answer starts) and nothing of its own runs, a command or a compaction; null otherwise (newer cores) */
  quiet_since?: number | null;
  /** your Stop went and the reply has not ended yet (newer cores): Stop and Send now say "Stopping…" */
  stopping?: boolean;
  /** it waits for the plan's next window (core pause.rs): the full one ("5-hour window", "week"), when it starts again (Unix
   * seconds) and that as the core says it. The step or the message it holds goes on then */
  paused?: { window: string; until: number; at: string } | null;
  /** the worktree claude keeps this session in (its refusals, EnterWorktree, its ~/.claude.json; newer cores): git and edits
   * outside it are refused until it leaves (ExitWorktree, keep) */
  worktree_isolated?: { path: string } | null;
  /** the folders added to this conversation (`/add-dir`, Add folder…; newer cores) */
  add_dirs?: string[];
};
/** `key`: where its key comes from ("logged in", "key in the environment", …), empty: no key */
export type Provider = { name: string; host: string; page: string; place: string; example: string; key: string; trusted: boolean;
  /** core 0.11 on: its key is one saved here, which can be removed; the other providers that use the same key */
  saved?: boolean; shares?: string[];
  /** the provider's terms in one line (core 0.1.196 on), empty: none; `warn`: they say the account may be at risk or the
   * provider may refuse tazuna */
  note: string; warn: boolean;
  /** a model server running on this machine (Ollama, LM Studio, llama.cpp, vLLM): it needs no key */
  local?: boolean;
  /** a sign-in instead of a key (core oauth.rs, 2026-11-22): "chatgpt", "copilot", "xai", "gemini", "antigravity", "devin", "windsurf"; empty or
   * absent: a key. `key` is "signed in" while signed in; one whose `warn` is set needs that warning confirmed before its
   * first sign-in */
  sign_in?: string;
  /** its warning was confirmed once (it stays through a sign-out) */
  confirmed?: boolean;
  /** signed in to ChatGPT with plan use declined at its consent page: no model until a sign-in allows it */
  plan_off?: boolean;
  /** what tazuna does not know about Mistral's keys (billed per token or by the Vibe plan, a key does not say): "pair", the
   * same key for both, used by neither until the user says which it is on one of the two rows (`key` asks); "old_vibe",
   * that key kept under Mistral Vibe once a new API key replaced it, unused until confirmed or removed */
  unsure?: "pair" | "old_vibe" | null;
  /** a line on what the key may be (MISTRAL_API_KEY in the environment may be a Vibe key) */
  hint?: string | null;
  /** a Gemini CLI account needs its Google Cloud project (its last sign-in said so): the one given so far ("" none) */
  needs_project?: string | null;
  /** Antseed: the gateway in use, its API's URL (this machine's, or one the user runs elsewhere); null or absent: not a
   * gateway's row (or an older core) */
  gateway?: string | null };
/** A sign-in's progress (`ok` null: still going; its text says what to do: a code to type, the browser tab) and then its
 * outcome. `first`: the first sign-in on the ChatGPT plan, whose welcome shows once. */
export type SignIn = { provider: string; ok?: boolean | null; text: string; first?: boolean };
/** Claude Code as the core finds it: its version (null: not installed) and whether it is signed in (`claude_login`; null
 * or absent: not known, a core before 0.1.198). */
export type ClaudeSetup = { claude: string | null; claude_login?: boolean | null };
/** Who does a role's part (core team.rs): the lead's own model ("same"), nobody ("off") or one of the user's, on its provider
 * (`url` null: Claude through its CLI); `effort` "": the lead's, or the model's start. */
export type TeamPick = { model: string; url?: string | null; key_env?: string | null; name?: string; via?: string; effort?: string };
/** When a role that builds no part runs: as the lead sees fit, once at the end of every build, or only where the user names it. */
export type TeamWhen = "helps" | "end" | "asked";
/** `best`: what tazuna suggests, `suggested`: that is what it has; `own`: a role of the user's own; `when`: for the reviewer and
 * those (absent: the reader and the worker, whose time the way of working gives; a core before it), the same for every lead. */
export type TeamRole = TeamPick & { id: string; title: string; does: string; suggested: boolean; own: boolean; best: TeamPick; when?: TeamWhen };
/** `most`: how many work at once; the roles where Claude leads and where another model does. */
export type Team = { auto: boolean; most: number; claude: TeamRole[]; other: TeamRole[] };
export type Settings = { providers: Provider[]; data_any: boolean; route: boolean; version: string;
  /** dollars of paid API spend allowed per 24 hours (null: no cap), and what was spent */
  spend_cap?: number | null; spent_24h?: number;
  /** Claude's auto-compact threshold, a percent (null: Claude's default; absent: a core before it) */
  autocompact?: number | null;
  /** reasoning as text where a provider drops the reasoning field (auto: the core finds where; absent: a core before it) */
  reasoning_as_text?: "auto" | "off" | "on";
  /** whether the agent may look up a project's earlier conversations (core 0.13.0 on) */
  recall?: boolean;
  /** a model that listens for those that cannot hear (absent: a core before it) */
  ears?: Ears | null;
  /** the models for single jobs: pictures, voices, finding by meaning (lib/making.ts) */
  jobs?: import("./making").Jobs | null;
  /** whether a paused Claude conversation's cache is kept warm (absent: a core before it) */
  keep_warm?: boolean;
  /** whether Firecrawl reads the pages tazuna cannot (absent: a core before it) */
  firecrawl?: boolean;
  /** whether Claude's conversations pause at 99% of the plan and go on after the reset (absent: a core before it) */
  pause_at_limit?: boolean;
  /** the helpers of a big job: whether every conversation has them, and which model does which part (absent: a core before it) */
  team?: Team;
  /** core 0.11 on: why the last setting sent was not kept (said once); why keys.json cannot be read; the model in use is not
   * one the data policy lets see the code, so nothing is sent */
  unsaved?: string | null; keys_error?: string | null; model_blocked?: boolean };
/** MCP servers for every model (the core's mcp.json): on for this conversation or not, the list, a refusal to show */
export type Mcp = { on: boolean; claude: boolean; servers: { name: string; target: string }[]; note: string };
/** a server's check: progress (a login link) without `ok`, then the outcome */
export type McpStatus = { name: string; ok?: boolean; text: string };
export type GalleryItem = { file: string; id: string; kind: "panel" | "plugin"; title: string; about: string; author: string };
export type Hook = { cwd: string; after_turn: string | null; note: string };
export type WorktreeMade = { /** the branch it starts from, sent back with the answer about its script */ from?: string | null; far?: string | null; ask_setup?: boolean; script?: string; id?: string; setup_skipped?: string; error?: string; path?: string; branch?: string; port?: number; copied?: string[]; setup?: { ok: boolean; tail: string } | null };
/** `path`: the one file asked for (a step's line numbers), `prefix`: the project's folder in the repository ("pkg/"; the
 * diff's paths are the repository's), both for a turn (newer cores) */
export type Review = { scope: string; turn?: number | null; base?: string | null; text: string; path?: string | null; prefix?: string | null;
  /** core 0.11 on: what there is to say of each file of `text`, in its order (none: an older core); the one file asked for
   * alone; why there is nothing to compare; how many files past the most it lists */
  files?: ReviewFacts[]; file?: string | null; error?: string | null; more?: number;
  /** of the uncommitted changes, what a commit sends back so that it takes these and no others (lib/commit.ts), and how many
   * files have something staged */ marks?: { all: string; staged: string }; staged?: number };
/** `left_out`: too big for the whole review, so counts and size alone; `staged` and `pieces` (each piece's): 2 all of it is in the
 * next commit, 1 a part or an earlier version; `sides`: a binary's size before and after, and whether that side is text. */
export type ReviewFacts = { path: string; from?: string; left_out?: number; added?: number; removed?: number; submodule?: boolean; conflict?: boolean;
  staged?: 1 | 2; pieces?: (0 | 1 | 2)[]; sides?: [[number, boolean] | null, [number, boolean] | null] };
/** What the review asks of one file: `head` git's lines before its first piece and `piece` the piece as shown (none: the whole
 * file), so the core can tell that it is still the same. */
export type ReviewAct = { do: "stage" | "unstage" | "revert"; path: string; from?: string; head: string; piece?: string };
export type Diff = { turn: number; path: string; text: string };
/** A conversation ⌘K found: its latest message with the words (`n`, from 1; `asked`, how its question begins), none when only
 * its name has them. */
export type SearchHit = { /** found by what it means, not by its words */ near?: boolean; id: string; dir: string; title: string; named?: boolean; snippet: string; at: number; n?: number | null; asked?: string | null };
export type SessionRow = { id: string; first: string; last_at: number; messages: number;
  /** its latest run's model (core 0.1.178 on; empty for an older core) */
  model?: string;
  /** `first` is a name the user gave it (core 0.1.189 on): shown as it is */
  named?: boolean;
  /** the project of its folder it is filed in (core 0.4.20 on) */
  project?: string | null;
  /** kept at the top of the list since then (core 0.11.0 on) */
  pinned?: number | null;
  /** what the agent's `earlier` tool calls it (core 0.13.0 on): a conversation it found is opened by it; null: on another computer */
  handle?: string | null };
/** `removed`: the conversations taken off the lists, asked for with `removed` (core 0.2.0 on), for the Removed group;
 * `projects`: each folder's projects (core 0.4.20 on); `folder`: its one real path; `pinned`: the pinned ones in their order,
 * of any folder (`dir`; both core 0.11.0 on) */
export type Sessions = { dirs: { dir: string; folder?: string; list: SessionRow[]; projects?: string[]; counts?: Record<string, number> }[]; pinned?: (SessionRow & { dir: string })[]; removed?: boolean };

/** A row of the catalog. One that can be picked (`why_not` null) has every field; one that cannot is compact (core 0.1.196
 * on, ~3000 rows): its model, provider, price and why_not, its label and bench only when they say something, and `no_key`
 * when its provider has no key yet. */
export type ModelChoice = {
  model: string; provider: string; price: string; why_not: string | null;
  label?: string; place?: string; url?: string | null; key_env?: string | null; efforts?: string[]; effort?: string | null; bench?: string; current?: boolean;
  no_key?: boolean; model_server?: boolean;
  /** false: it takes no pictures, by its provider's list or since it refused one */ sees?: boolean;
  /** The model in use's Antseed sellers (core app_models, its row only): each pinned by its `model` id on the same key. */
  sellers?: Seller[]; seller?: string | null; seller_model?: string | null;
};
/** An Antseed seller as its gateway reports it: trust 0-100, success 0-1, median first token (ms). Its tokens a second: `SellerFacts`. */
export type Seller = { model: string; name: string; price: string; /** $ per M: input, cached, output */ prices?: [number, number | null, number]; trust: number | null; success: number | null; first_token_ms: number | null; health: string; context_window?: number | null };
/** What the gateway expects of an answer of 400 tokens at a seller, by the id that pins it: Antseed's score (`costs`, its "$/answer") and what
 * that is made of (`waits`; `first_ms`: as the gateway measured it; `own`: when its own calls there last worked and failed; `whole`: the tokens a second of
 * the user's own `calls` there of 150 tokens and more in seven days, over the whole call). */
export type SellerCosts = { costs: Record<string, number>; waits: Record<string, { price: number | null; seconds: number; success: number | null; first_ms?: number | null; own?: { worked: number | null; failed: number | null } | null; whole?: { tps: number; calls: number } | null }> };
/** What Antseed's public explorer says of a model's sellers (core `antseed::facts`), by the id that pins each: whether auditors found the model it
 * names ("tokens": only its count of tokens is off), the audit that is from (test answers `wrong` of `asked`, and how many the real model gets wrong
 * at most), the share of input its cache served over seven days and the calls that is from (null: too little to tell), and what an agent's call
 * costs there per M of input (`guess`: at the other sellers' usual cache rate; `pending`: its rate is still being asked for). `audited`: whether
 * anybody checks this model at all; `rates`: while they are asked for, how many sellers of how many have answered; `live`: how much each is used is
 * known (`more`: at least so much); `gone`: the explorer answered nothing, what there is is from earlier. */
export type SellerFacts = { audited: boolean | null; rates?: [number, number] | null; live?: number | null; more?: boolean | null; gone?: boolean; sellers: Record<string, { check: "same" | "diff" | "tokens" | null; audit?: { state: string | null; asked: number | null; wrong: number | null; usual: number | null; at: number | null } | null; cached: number | null; calls: number | null; per_m: number | null; guess: boolean; pending?: boolean; days?: number | null; reported?: number | null;
  /** its tokens a second over the whole call, worked out from its report, and what it `claims`, the wait left out; `copied`: it reports the very same for so many models, which nobody measured */
  speed?: { tps: number; claims: number } | null; copied?: number | null;
  /** its free calls: `calls` in `ms` for whoever comes (null: `stakers` only), `each` buyer's and one `ip`'s limit, and the ANTS that staked for a year give so many instead (null: no limit) */
  free?: { calls: number | null; each: number | null; ip: number | null; ms: number; stakers: boolean; tiers: [number, number | null][] } | null;
  /** its calls of this model in the last hour and 24 (`free` of them), the latest settled; its buyers, for all models */
  live?: { h1: number; h24: number; free: number; last: number | null; buyers: number | null; since: number | null } | null;
  /** what Antseed's trust score is made of, in points; of its audited models, how many are the `right` one */
  trust?: { score: number | null; stake: number | null; use: number | null; identity: number | null; kind: string | null; free: number | null; checks?: number | null; right?: number | null; wrong?: number | null; wash: boolean } | null }> };
export type ModelServer = { name: string; url: string; count: number; has_key: boolean; efforts?: string[] };
export type ModelServerResult = { req: number; ok: boolean; text: string };
export type Accounts = {
  plan: { label: string; used: number; resets: string }[] | null; plan_notes: string[];
  credits: { provider: string; left: string | null; page: string }[];
  /** the providers the user does not track (core usage sources, review 14): nothing of theirs on the status bar or the usage page */
  untracked?: string[];
  omniroute: { provider: string; name: string; plan: string | null; status: string; windows: { group: string; window: string; used: number | null; resets: string | null; unlimited: boolean | null }[] }[];
};
/** How a provider's usage can be read (core usage_sources, review 14): its documented API, the API once the key has a
 * permission, an admin key, its CLI, its console in a sign-in window of tazuna's (experimental), tazuna's own count against
 * an allowance, or not at all; `steps` what it takes in words, `ready` whether it works now, `why` what is missing. */
export type UsageMethod = { id: "api" | "api_scope" | "admin_key" | "cli" | "console" | "local" | "none"; steps: string; link: string; ready: boolean; why: string | null;
  /** the CLI's: what to run now, and the method to use in its place where it does not show the plan (core 0.1.233) */
  commands?: string[]; instead?: UsageMethod["id"] };
/** What a provider allows per period, for tazuna's own count: `reset` the day it starts again (a month's day 1-31, past the
 * month's end its last day; a week's 0 Sunday to 6 Saturday; a day's 0 or null, at midnight). */
export type Allowance = { amount: number; unit: "tokens" | "usd" | "requests"; period: "day" | "week" | "month"; reset: number | null };
/** A provider's ways to read its usage, and the user's choice: tracked or not, and how. */
export type UsageSource = { provider: string; has_key: boolean; methods: UsageMethod[]; track: { on: boolean; method: string }; allowance: Allowance | null };
/** What the console reader's first visit found (main.rs console_learned): the usage page's path, its usage-like fields and
 * lines of text (digits masked); and whether its window's store (the sign-in) is there. */
export type Learned = { page: string | null; fields: number; lines?: number; at: number | null; store?: boolean };
export type Models = { choices: ModelChoice[]; rebuild: string | null;
  /** each provider's terms in one line, once (`Provider.note` and `warn`), shown on its group in the picker */
  cautions?: Record<string, { note: string; warn: boolean }>;
  catalogs?: Catalog[];
  servers?: ModelServer[] };
/** A provider's model list: "ready" with a copy to show, read `at` (seconds); `refreshing` while a newer one is on its way,
 * `failed` why the last try to renew it did not work (all three core 0.11.0 on). */
export type Catalog = { provider: string; state: "loading" | "ready" | "unavailable"; at?: number | null; refreshing?: boolean; failed?: string | null };
/** A step of the agent's plan; `by`: the helper (a Sub's id) at it; `secs`: how long a done one took. */
export type PlanItem = { text: string; status: "todo" | "doing" | "done" | "dropped"; by?: string | null; secs?: number | null };
/** A background task of claude's (a subagent, a command), as the core's view lists them: `calls` are the calls that
 * started and continued it (a step's id), `secs` how long it took once ended. */
export type Task = { id: string; kind: string; agent: string; description: string; status: string; running: boolean; doing: string; tokens: number; tools: number; calls: string[]; secs: number | null };
/** One step a subagent reported: seconds from its start, the tool, claude's words ("Reading src/a.ts"). */
export type SubStep = [number, string, string];
/** One of claude's subagents in the conversation as the view lists it (core subagents.rs, desktop/mockups/v15.html): its
 * calls (the Agent call, then each that continued it), its type, whether it runs in the background, its state (`by_you`:
 * stopped by your Stop; `stopping`: your Stop went and no end came yet), when it started and ended (Unix ms), the seconds it
 * worked, the blocks there were when it started and ended (its batch, and where claude went on), its newest step and their
 * count, its whole context in tokens, its tool calls, its result's first line; from its transcript on disk its model and its
 * model calls' tokens and cost at list prices (null: none read yet, or a model without a price in the core). */
export type Sub = { id: string; calls: string[]; title: string; type: string; background: boolean; status: "running" | "done" | "failed" | "stopped"; by_you: boolean;
  stopping?: boolean; started_at: number; ended_at: number | null; secs: number | null; block: number; ended_block: number | null; step: SubStep | null;
  steps_n: number; tokens: number; tools: number; first: string; model: string | null;
  usage: { calls: number; in: number; cached: number; out: number; cost: number | null } | null };
/** A subagent whole, for its detail (the "sub" op's answer, kept by App): every step, its prompt and its result. */
export type SubFull = Sub & { steps: SubStep[]; prompt: string; result: string };
/** A "sub" answer into what the window has of it: the steps from `steps_from` on appended to those it has (the core sends
 * only those), the rest as it says now; null where the steps do not join (ask again from 0). */
export function mergeSub(had: SubFull | undefined, got: Sub & { steps: SubStep[]; steps_from: number; prompt: string; result: string }): SubFull | null {
  const { steps_from: from, ...rest } = got;
  const old = had?.steps ?? [];
  if (from > old.length) return null;
  return { ...rest, steps: old.slice(0, from).concat(got.steps) };
}
/** An "agent" view (a subagent's sheet) into the one the window has: its blocks from `from` on are new (the core sends only
 * those), a view without `from` is whole. */
export const mergeAgent = (had: View | undefined, got: View & { from?: number }): View | null =>
  got.from == null ? got : had && got.from <= had.blocks.length ? { ...got, blocks: had.blocks.slice(0, got.from).concat(got.blocks) } : null;

/** A turn's diff of one file and the project's folder in the repository ("" at its root). */
export type TurnFile = { text: string; prefix: string };
// what core.turnDiff asked, newest last (64 at most): `done` once answered, null where nothing came
const turnDiffs = new Map<string, Promise<TurnFile | null> & { done?: TurnFile | null }>();
/** A thread's turns are not what they were (closed, undone, rewound, run again, another conversation in it): asked anew. */
const forgetDiffs = (tid: string) => { for (const k of [...turnDiffs.keys()]) if (k.startsWith(`${tid}\n`)) turnDiffs.delete(k); };

// what each thread's core has sent, whole (onView). A closed one's goes: 40 conversations opened after each other held 60 MB,
// and one opened again counted twice (2026-12-28)
const held = { blocks: new Map<string, ViewBlock[]>(), calls: new Map<string, NonNullable<View["calls"]>>(), subs: new Map<string, Sub[]>() };
const forgetView = (tid: string) => { held.blocks.delete(tid); held.calls.delete(tid); held.subs.delete(tid); };

/** A file of the conversation on another computer, over there: its media type and its bytes, one a letter. */
async function fromFar(path: string): Promise<[string, string]> {
  const tid = current, parts: string[] = [];
  type Part = { of: number; type: string; when: number; at: number; data: string };
  let head: Part | null = null;
  for (let at = 0; !head || at < head.of;) {
    const p = ((await answered("pic", { op: "pic", path, at }, tid)) as unknown as { part: Part }).part;
    if (head && p.when !== head.when || p.at <= at) throw new Error("it changed meanwhile");
    head ??= p;
    parts.push(atob(p.data));
    at = p.at;
  }
  return [head.type, parts.join("")];
}

export const core = {
  /** Commands from now on go to thread `tid`. */
  use: (tid: string) => { current = tid; },
  /** the conversation on screen, for what may be taken back after another one came up (Undo) */
  now: () => current,
  /** Starts thread `tid`'s core; resolves to the folder it runs in. */
  start: (tid: string, cwd?: string, profile?: string, savedModel?: StartPick | null) => {
    forgetSeqs(tid);
    const up = invoke<string>("start", { tid, cwd, profile, savedModel }); begun(tid, up);
    return up.then((dir) => {
      // (each core says how the user's other computers stand, now and as that changes: the one that did may close)
      void core.opIn(tid, { op: "computers", do: "look" }).catch(() => {});
      return dir;
    });
  },
  /** Ends thread `tid`'s core. */
  stop: (tid: string) => (forgetView(tid), forgetDiffs(tid), forgetSeqs(tid), tell("stop", { tid })),
  /** Resumes a conversation in thread `tid` (right after its start, before it is the current one). */
  /** `mode`: the permission mode its page here says ("" with none of it on screen): the core goes on in the one it was left
   * in, in full only where that page still said so (continuity.rs `mode_left`) */
  resumeIn: (tid: string, id: string, mode = "") => (forgetDiffs(tid), tell("op", { tid, msg: { op: "resume", id, mode } })),
  /** A message to thread `tid` whether or not it is on screen (creator mode's first message). */
  sendIn: (tid: string, text: string, agent = true) => invoke("send", { tid, text, agent }),
  modeIn: (tid: string, mode: string) => tell("op", { tid, msg: { op: "mode", mode } }),
  /** any of the window's ops to thread `tid` (the side chat's) */
  opIn: (tid: string, msg: Record<string, unknown>) => tell("op", { tid, msg }),
  interruptIn: (tid: string) => invoke("interrupt", { tid, clickedW: Date.now() }),
  /** a conversation's model changed, its last message asked again (on screen or not) */
  setModelIn: (tid: string, c: ModelChoice, effort?: string) => tell("op", { tid, msg: { op: "model", model: c.model, url: c.url, key_env: c.key_env, effort } }),
  retryIn: (tid: string) => (forgetDiffs(tid), tell("op", { tid, msg: { op: "retry" } })),
  /** creator mode: writes inside this folder (a panel's or plugin's own) need no question; the core checks the real path */
  allowRootIn: (tid: string, path: string) => tell("op", { tid, msg: { op: "allow_root", path } }),
  setMode: (mode: string) => to("op", { msg: { op: "mode", mode } }),
  /** `id`: the question it is for. A phone may have answered it a moment ago, and another be open by now */
  answer: (allow: boolean, always = false, id?: string) => to("op", { msg: { op: "answer", allow, always, id } }),
  answerWith: (answers: string[], id?: string) => to("op", { msg: { op: "answer", answers, id } }),
  /** Settings > Phone (lib/phone.ts): `do` look, leave, pair, pair_stop, allow, remove, may, way, closed, awake; how it stands
   * comes back as `phone`, and again whenever it changes while the page is open */
  phone: (msg: Record<string, unknown>) => to("op", { msg: { op: "phone", ...msg } }),
  onPhone: (cb: (p: PhoneState & { error?: string }) => void) => on<PhoneState & { error?: string }>("phone", cb),
  /** Settings > Sync (lib/sync.ts): `do` look, link, stop, send, unlink; how it stands comes back as `sync`, and each step of linking */
  sync: (msg: { do: string }) => to("op", { msg: { op: "sync", ...msg } }),
  onSync: (cb: (s: SyncState) => void) => on<SyncState>("sync", cb),
  /** the user's other computers and their conversations (lib/computers.ts): `do` look, ask, ours (what one may do here) */
  computers: (msg: { do: string; id?: string; may?: string; ask?: number; yes?: boolean; on?: boolean }) => to("op", { msg: { op: "computers", ...msg } }),
  /** a conversation there gets another name, or goes off its list (`hidden: false`: is listed again); throws with why not */
  renameFar: (pc: string, id: string, title: string) => done({ op: "computers", do: "rename", id: pc, c: id, title }),
  hideFar: (pc: string, id: string, hidden = true) => done({ op: "computers", do: "hide", id: pc, c: id, hidden }),
  /** a page of another computer's, by an address of its own on this one (src/phone/tunnel.rs): a file there, or a server */
  farPage: async (pc: string, what: { dir: string; file: string } | { server: string; path: string }) => {
    const r = (await answered("far_page", { op: "computers", do: "page", id: pc, ...what })) as unknown as { page: FarPage; url: string };
    farPageIs(r.page);
    return r.url;
  },
  /** what runs on it and answers a browser */
  farServers: async (pc: string) => ((await answered("far_servers", { op: "computers", do: "servers", id: pc })) as unknown as { servers: { port: number; what: string }[] }).servers,
  /** whether a file that page was made of has changed there since it was loaded */
  farChanged: async (page: FarPage) => !!((await answered("far_changed", { op: "computers", do: "changed", id: page.pc, origin: page.origin })) as unknown as { yes: boolean }).yes,
  onComputers: (cb: (c: Computers) => void) => on<Computers>("computers", cb),
  /** what new conversations start on here, for those a phone starts */
  phoneStart: () => void to("op", { msg: { op: "phone", do: "start", pick: savedPick("project") ?? savedPick("chat") } }).catch(() => {}),
  diff: (turn: number, path: string) => to("op", { msg: { op: "diff", turn, path } }),
  undo: (turn: number) => (forgetDiffs(current), to("op", { msg: { op: "undo", turn } })),
  /** takes the latest undo back while nothing was sent since (newer cores) */
  redo: (turn: number) => (forgetDiffs(current), to("op", { msg: { op: "redo", turn } })),
  /** the conversation back to before checkpoint `cp` (and with `files`, what tazuna changed since) */
  rewind: (cp: number, files: boolean) => (forgetDiffs(current), to("op", { msg: { op: "rewind", cp, files } })),
  /** a diff to review: "uncommitted", "branch", or one "turn"; `file` (and the name it had): that one alone, all of it */
  review: (scope: string, turn?: number, file?: string, from?: string) => to("op", { msg: { op: "review", scope, turn, file, from } }),
  /** A piece or a file staged, unstaged, reverted or put back (core 0.11 on): a revert's Undo, or it throws with why not. The
   * Undo goes to the thread that reverted, whichever is on screen by then (each core counts its reverts from 1). */
  act: async (act: ReviewAct) => {
    const tid = current, id = (await answered("piece", { op: "piece", ...act }, tid)).undo ?? null;
    return id === null ? null : () => answered("piece", { op: "piece", do: "restore", undo: id }, tid);
  },
  /** the same for an older core: the patch itself, reverted in the work tree or staged, its outcome a note in the chat */
  piece: (patch: string, stage: boolean) => to("op", { msg: { op: "piece", patch, stage } }),
  /** the reviews of the thread on screen as this is called (best of several asks for its lanes' in theirs) */
  onReview: (cb: (r: Review) => void) => { const tid = current; return on<Review>("review", (r, from) => { if (from === tid) cb(r); }); },
  onDiff: (cb: (d: Diff) => void) => on<Diff>("diff", cb),
  /** One file's diff in a turn, for a step's line numbers: the review's op with `path` (from the project's folder), its
   * answer from this thread alone (the `diff` op would open App's dialog, and say a gone snapshot as an error); null where
   * none came (outside the app, no answer in 15 s: asked again on the next unfold). Asked once per thread, turn (`key`: its
   * card as the view has it) and path; `done` once answered. */
  turnDiff: (turn: number, key: string, path: string) => {
    const tid = current, id = `${tid}\n${key}\n${path}`, had = turnDiffs.get(id);
    if (had) { turnDiffs.delete(id); turnDiffs.set(id, had); return had; }
    const got: Promise<TurnFile | null> & { done?: TurnFile | null } = new Promise<TurnFile | null>((resolve) => {
      if (!inTauri) return resolve(null);
      // a core before `path` answers with every file and no path: that has this one too
      const off = on<Review>("review", (r, from) => { if (from === tid && r.scope === "turn" && r.turn === turn && !r.file && (r.path ?? path) === path) end({ text: r.text, prefix: r.prefix ?? "" }); });
      const end = (f: TurnFile | null) => {
        clearTimeout(late); off.then((u) => u(), () => {});
        if (!f && turnDiffs.get(id) === got) turnDiffs.delete(id);
        resolve((got.done = f));
      };
      const late = setTimeout(() => end(null), 15_000);
      off.then(() => tell("op", { tid, msg: { op: "review", scope: "turn", turn, path } })).catch(() => end(null));
    });
    turnDiffs.set(id, got);
    if (turnDiffs.size > 64) turnDiffs.delete(turnDiffs.keys().next().value!);
    return got;
  },
  settings: () => to("op", { msg: { op: "settings" } }),
  /** `url`: Antseed's gateway as typed on its row (empty: this machine's); the core saves it when it changed */
  login: (provider: string, key: string, url?: string) => to("op", { msg: { op: "login", provider, key, ...(url != null ? { url } : {}) } }),
  /** a sign-in (the core opens the browser and waits for it); `confirm`: the user confirmed the provider's warning */
  signIn: (provider: string, confirm = false, project?: string) => to("op", { msg: { op: "login", provider, confirm, ...(project != null ? { project } : {}) } }),
  /** a saved key taken out, with its host's place on the trusted list; Mistral Vibe's kept from before (unsure "old_vibe") too */
  removeKey: (provider: string) => to("op", { msg: { op: "login", provider, remove: true } }),
  signOut: (provider: string) => to("op", { msg: { op: "login", provider, sign_out: true } }),
  /** ChatGPT with another account: the session revoked, a new registration */
  signInOther: (provider: string) => to("op", { msg: { op: "login", provider, other_account: true } }),
  /** Devin's `devin auth login` under way: stopped (the sign-in's outcome says so) */
  signInCancel: (provider: string) => to("op", { msg: { op: "login", provider, cancel: true } }),
  onSignIn: (cb: (s: SignIn) => void) => on<SignIn>("signin", cb),
  setData: (policy: "trusted" | "any", confirm = false) => to("op", { msg: { op: "data", policy, confirm } }),
  setRoute: (on: boolean) => to("op", { msg: { op: "route", on } }),
  /** another folder for this conversation (claude's --add-dir; the core refuses the home folder, / and system folders), or
   * one taken off (`remove`) */
  addDir: (path: string, remove = false) => to("op", { msg: { op: "add_dir", path, remove } }),
  /** a new worktree of this project (src/worktree.rs); runSetup: the user's answer about .tazuna/setup.sh (null: ask);
   * from: the branch it starts from (none: the one the folder is on; `far`: only that remote has it) */
  worktreeNew: (runSetup: boolean | null, id?: string, from?: { name: string; far?: string | null } | null) => to("op", { msg: { op: "worktree_new", run_setup: runSetup, id, from: from?.name, far: from?.far } }),
  /** one of tazuna's worktrees removed (its branch stays); force: with uncommitted changes */
  worktreeRemove: (path: string, force = false) => to("op", { msg: { op: "worktree_remove", path, force } }),
  onWorktree: (cb: (w: WorktreeMade, tid: string) => void) => on<WorktreeMade>("worktree", cb),
  onWorktreeRemoved: (cb: (w: { path: string; error?: string }, tid: string) => void) => on<{ path: string; error?: string }>("worktree_removed", cb),
  /** /create for behaviour (src/create.rs): a command, skill or tool made in thread `tid`'s fresh conversation; enable or
   * discard what it made */
  createIn: (tid: string, ask: string) => tell("op", { tid, msg: { op: "create", ask } }),
  createDoneIn: (tid: string, enable: boolean) => tell("op", { tid, msg: { op: enable ? "create_enable" : "create_discard" } }),
  onCreation: (cb: (c: { state: string; dir?: string }, tid: string) => void) => on<{ state: string; dir?: string }>("creation", cb),
  /** the pull request of thread `tid`'s branch (gh) */
  prIn: (tid: string) => tell("op", { tid, msg: { op: "pr" } }),
  onPr: (cb: (p: import("./pr").Pr, tid: string) => void) => on<import("./pr").Pr>("pr", cb),
  /** A commit's, push's or pull request's steps in the thread on screen as this is called (lib/commit.ts), whichever is on
   * screen by the time one is done. Its answer comes as it is, a refusal too; `said` hears what git or a hook prints. A core
   * that went away meanwhile answers nothing more: said as such. */
  gitHere: () => {
    const tid = current;
    return async (msg: import("./commit").GitAsk, said?: (line: string) => void): Promise<import("./commit").GitReply> => {
      type Reply = import("./commit").GitReply & { req: number };
      const req = ++asks;
      let answer: (r: import("./commit").GitReply) => void = () => {};
      const reply = new Promise<import("./commit").GitReply>((res) => (answer = res));
      const offs = await Promise.all([on<Reply>("git", (r, from) => { if (from === tid && r.req === req) answer(r); }),
        on<{ req: number; line: string }>("git_said", (r, from) => { if (from === tid && r.req === req) said?.(r.line); }),
        listen<string>("tazuna-exit", (e) => { if (e.payload === tid) answer({ ok: false, why: "gone", error: "tazuna's core for this conversation stopped. Look at the changes again before you go on." }); })]);
      try {
        await tell("op", { tid, msg: { op: "git", ...msg, req } });
        return await reply;
      } catch (e) { return { ok: false, error: String(e) }; } finally { offs.forEach((off) => off()); }
    };
  },
  /** stops the step under way: its own answer says so */
  gitStop: () => to("op", { msg: { op: "git", do: "stop" } }),
  /** the cap on paid API spend per 24 hours (null: none) */
  setSpendCap: (value: number | null) => to("op", { msg: { op: "spend_cap", value } }),
  /** Claude's auto-compact threshold, a percent (null: Claude's default); taken as each claude process starts */
  setAutocompact: (value: number | null) => to("op", { msg: { op: "autocompact", value } }),
  /** a paused Claude conversation's cache kept warm: every open conversation follows it */
  setKeepWarm: (on: boolean) => to("op", { msg: { op: "keep_warm", on } }),
  /** Firecrawl for the pages tazuna cannot read: taken at the next page */
  setFirecrawl: (on: boolean) => to("op", { msg: { op: "firecrawl", on } }),
  /** Pause Claude at 99% of the plan, and the paused conversation on screen going on now all the same (until that window ends) */
  /** One change of the helpers' settings (SubagentSettings.tsx `TeamChange`). */
  setTeam: (change: object) => to("op", { msg: { op: "team", ...change } }),
  setPauseAtLimit: (on: boolean) => to("op", { msg: { op: "pause_at_limit", on } }),
  goOn: () => to("op", { msg: { op: "go_on" } }),
  /** reasoning as text where a provider drops it: auto (the default), off or on; taken as each own-loop engine starts */
  setRecall: (on: boolean) => to("op", { msg: { op: "recall", on } }),
  /** who listens: played a test sound first (the answer is the next settings) */
  pickEars: (id: string) => to("op", { msg: { op: "ears", pick: id } }),
  setEars: (on: boolean) => to("op", { msg: { op: "ears", on } }),
  /** what is picked for each job: asked as a conversation opens (`onJobs`), and in each settings answer */
  askJobs: () => to("op", { msg: { op: "jobs", ask: true } }),
  pickJob: (job: string, pick: string | null) => to("op", { msg: { op: "jobs", job, pick } }),
  askFrom: (dollars: number | null) => to("op", { msg: { op: "jobs", ask_from: dollars } }),
  /** the files made so far, all of them (what was put in a project stays there) */
  clearMade: () => to("op", { msg: { op: "jobs", clear: true } }),
  /** something a model made (`id`: its step): used, changed, made again, stopped, its question answered; `new` from the box */
  make: (what: "use" | "back" | "change" | "more" | "stop" | "answer" | "new" | "save" | "names", id: string | null, more: Record<string, unknown> = {}) => to("op", { msg: { op: "make", do: what, id, ...more } }),
  /** a made or a watched film, where the page may play it from */
  filmUrl: (path: string) => invoke<string>("film_url", { path }),
  setReasoningAsText: (value: "auto" | "off" | "on") => to("op", { msg: { op: "reasoning_as_text", value } }),
  /** MCP servers (src/mcpc.rs), as the terminal's /mcp: list, on or off, add (a URL, or a command and its arguments), remove,
   * check (login: log in again first) */
  mcp: () => to("op", { msg: { op: "mcp" } }),
  mcpOn: (on: boolean) => to("op", { msg: { op: "mcp_on", on } }),
  mcpAdd: (name: string, target: string) => to("op", { msg: { op: "mcp_add", name, target } }),
  mcpRemove: (name: string) => to("op", { msg: { op: "mcp_remove", name } }),
  /** the server last removed in conversation `tid`, back in its place with its login */
  mcpRestoreIn: (tid: string) => tell("op", { tid, msg: { op: "mcp_restore" } }),
  mcpCheck: (name: string, login = false) => to("op", { msg: { op: "mcp_check", name, login } }),
  onMcp: (cb: (m: Mcp) => void) => on<Mcp>("mcp", cb),
  onMcpStatus: (cb: (m: McpStatus) => void) => on<McpStatus>("mcp_status", cb),
  /** this folder's command after each turn that changed files (src/hooks.rs): set with a string (empty: none), asked without */
  hook: (afterTurn?: string) => to("op", { msg: { op: "hook", after_turn: afterTurn } }),
  onHook: (cb: (h: Hook) => void) => on<Hook>("hook", cb),
  /** the plugin gallery (gallery/ in tazuna's repository): its list; one entry's shared file */
  gallery: () => to("op", { msg: { op: "gallery" } }),
  galleryGet: (file: string) => to("op", { msg: { op: "gallery_get", file } }),
  onGallery: (cb: (g: { items?: GalleryItem[]; error?: string }) => void) => on<{ items?: GalleryItem[]; error?: string }>("gallery", cb),
  onGalleryItem: (cb: (g: { file?: string; text?: string; error?: string }) => void) => on<{ file?: string; text?: string; error?: string }>("gallery_item", cb),
  /** the first run's checks: the claude CLI's version (null: not installed) and whether it is signed in */
  setup: () => to("op", { msg: { op: "setup" } }),
  onSetup: (cb: (s: ClaudeSetup) => void) => on<ClaudeSetup>("setup", cb),
  /** the last failed turn again, without a second message of yours: its error is replaced by the new reply (core C11) */
  retry: () => (forgetDiffs(current), to("op", { msg: { op: "retry" } })),
  openKeyPage: (url: string) => invoke("open_key_page", { url }),
  /** a system notification */
  notify: async (title: string, body: string) => {
    // the system asks once whether tazuna may notify; until then nothing would show
    const granted = await invoke<boolean | null>("plugin:notification|is_permission_granted").catch(() => null);
    if (granted === false) await invoke("plugin:notification|request_permission").catch(() => {});
    return invoke("notify", { title, body });
  },
  /** a link in an answer, in the browser (http and https only) */
  openLink: (url: string) => invoke("open_link", { url }),
  /** a page, PDF or picture an answer links to, in the app the system opens it with: by its absolute path, or in the project */
  openLocal: (path: string, cwd?: string | null, extraDirs?: string[]) => invoke("open_local", { path, cwd: cwd ?? undefined, extraDirs }),
  /** a project's folder in the file manager ("files"), a terminal or an editor; without an app, the ids of those here */
  openIn: (path?: string, app?: string) => invoke<string[]>("open_in", { path, app }),
  /** open this conversation in the user's terminal CLI (`tazuna --resume <id>`; review 24, S6) in its mode; one that has
   * sent nothing yet as a new one there, on the model picked for it */
  openCli: (path?: string | null, sessionId?: string | null, start?: { mode?: string; model?: string; effort?: string; url?: string | null; key_env?: string | null }) =>
    invoke("open_cli", { path: path ?? undefined, sessionId: sessionId ?? undefined, start }),
  /** a conversation the terminal's /desktop handed over just now (once): its id (null: a new one on that model), its folder */
  handed: () => invoke<Handed | null>("handed"),
  /** read-only UTF-8 text file preview inside `cwd` or `extraDirs` (`Add folder…`) for Quick File Peek (review 24 S1 + review 25 D3) */
  /** the recording a step had listened to, as it was then (the file may have changed since): kept by what was told of it */
  heardData: (told: string) => invoke<ArrayBuffer>("heard_data", { told }),
  /** how long a recording is, in seconds */
  soundSecs: (path: string, cwd?: string) => invoke<number>("sound_secs", { path, cwd }),
  /** what was said into the microphone, a WAV, as text (src-tauri dictate) */
  dictate: (wav: Uint8Array) => invoke<string>("dictate", wav),
  soundData: (path: string, cwd?: string, extraDirs?: string[]) => invoke<ArrayBuffer>("sound_data", { path, cwd, extraDirs }),
  readFile: (path: string, cwd?: string, extraDirs?: string[]) => invoke<{ path: string; abs: string; text: string; lines: number }>("read_file", { path, cwd, extraDirs }),
  /** open a project file directly at `line` in an installed editor (review 25, D3) */
  openFile: (path: string, line: number | undefined, app: string, cwd?: string, extraDirs?: string[]) => invoke("open_file", { path, line, app, cwd, extraDirs }),
  /** core-reported active session context: real loaded instruction files, token estimates, MCP & hook (review 25, S1) */
  contextInfo: () => to("op", { msg: { op: "context_info" } }),
  onContextInfo: (cb: (c: { cwd: string; instructions: { label: string; tokens: number }[]; instructions_tokens: number; mcp_on: boolean; mcp_servers: string[]; mcp_tokens: number; hook: string | null }, tid: string) => void) =>
    on<{ cwd: string; instructions: { label: string; tokens: number }[]; instructions_tokens: number; mcp_on: boolean; mcp_servers: string[]; mcp_tokens: number; hook: string | null }>("context_info", cb),
  /** full-text search across saved conversations in `dirs` (review 24, S3) */
  searchSessions: (dirs: string[], query: string) => to("op", { msg: { op: "search_sessions", dirs, query } }),
  /** (`pc`: another computer's answer, each comes by itself) */
  onSessionSearch: (cb: (r: { query: string; hits: SearchHit[]; pc?: string }) => void) => on<{ query: string; hits: SearchHit[]; pc?: string }>("session_search", cb),
  /** chats of any folder of this computer by their IDs (lib/chats.tsx); `found` lacks the IDs no chat has */
  chats: (ids: string[]) => to("op", { msg: { op: "chats", ids } }),
  onChats: (cb: (r: { ids: string[]; found: (SessionRow & { dir: string })[] }) => void) => on<{ ids: string[]; found: (SessionRow & { dir: string })[] }>("chats", cb),
  /** the branch checked out in a folder's repository (null outside one, or on a detached HEAD): the header's chip */
  gitBranch: (path: string) => invoke<string | null>("git_branch", { path }),
  onSettings: (cb: (s: Settings) => void) => on<Settings>("settings", cb),
  onJobs: (cb: (j: import("./making").Jobs) => void) => on<{ jobs: import("./making").Jobs }>("jobs", (m) => cb(m.jobs)),
  rename: (id: string, title: string) => to("op", { msg: { op: "rename", id, title } }),
  hide: (id: string) => to("op", { msg: { op: "hide", id } }),
  /** a removed conversation listed again (Undo after Remove, Put back in the Removed group) */
  unhide: (id: string) => to("op", { msg: { op: "hide", id, hidden: false } }),
  /** conversations moved to another folder (`from` the one they are listed in) and filed in one of its projects, or in none */
  move: (ids: string[], from: string, dest: string, project: string | null) => done({ op: "move", ids, from, to: dest, project }),
  /** one kept at the top of the list, or no longer (`dir`: the folder it is listed in) */
  pin: (id: string, dir: string, pinned: boolean) => done({ op: "pin", id, dir, pinned }),
  /** a folder's project made, renamed (`dest` its new name), deleted (its conversations stay) or moved (`dest` a folder); the
   * ids of the conversations it held */
  project: (action: "add" | "rename" | "delete" | "move", dir: string, name: string, dest = "") => done({ op: "project", action, dir, name, to: dest }),
  /** the folders' conversations; `removed`: the ones taken off the lists instead (the answer says `removed` too) */
  /** `full`: the places whose whole history the sidebar shows (the rest come with their newest 30). */
  sessions: (dirs: string[], removed?: boolean, full: string[] = []) => to("op", { msg: { op: "sessions", dirs, ...(removed && { removed }), ...(full.length && { full }) } }),
  resume: (id: string) => (forgetDiffs(current), to("op", { msg: { op: "resume", id } })),
  onSessions: (cb: (s: Sessions) => void) => on<Sessions>("sessions", cb),
  /** the run log since `since` (seconds; 0 the whole log), the last 90 days without one, for the usage page (src/lib/usage.ts
   * reads the rows); the reply says its `since` back */
  usage: (since?: number) => to("op", { msg: { op: "usage", since } }),
  /** (`none`: nothing ever ran here) */
  onUsage: (cb: (u: { rows: import("./usage").Row[]; since?: number; none?: boolean; sync?: Synced | null }) => void) => on<{ rows: import("./usage").Row[]; since?: number; none?: boolean; sync?: Synced | null }>("usage", cb),
  /** the other computers' newest, a moment after `usage` where those were a while old */
  onUsageSync: (cb: (s: Synced | null) => void) => on<{ sync: Synced | null }>("usage_sync", (m) => cb(m.sync)),
  /** what each account has left (src/accounts.rs): Claude's plan from claude's own /usage (no model call), the providers'
   * credits, OmniRoute's connected accounts; takes a few seconds */
  accounts: () => to("op", { msg: { op: "accounts" } }),
  /** every provider's ways to read its usage and the user's choice (answered as `usage_sources`); tracking one, or its
   * allowance, answers with them again and a new accounts reading */
  /** `req`: the window's own number for the request (usageReq), said back on its reply; `provider`: its Check again (that
   * provider read now, and Qwen's CLI asked only for Qwen) */
  usageSources: (req?: number, provider?: string) => to("op", { msg: { op: "usage_sources", req, provider } }),
  usageTrack: (provider: string, on: boolean, method: string, req?: number) => to("op", { msg: { op: "usage_track", provider, on, method, req } }),
  usageAllowance: (provider: string, allowance: Allowance | null, req?: number) => to("op", { msg: { op: "usage_allowance", provider, allowance, req } }),
  /** every reply, with its request's number: `s` null where it is older than one applied (its request is answered all the
   * same: the newer reply was read after it was saved) */
  onUsageSources: (cb: (s: UsageSource[] | null, error?: string, req?: number) => void) =>
    on<{ providers: UsageSource[]; error?: string; seq?: number; req?: number }>("usage_sources", (m, tid) => cb(newer(seqs, `${tid}\nusage_sources`, m.seq) ? m.providers : null, m.error, m.req)),
  /** the credits again after a change of tracking or allowance (no full reading): merged into the reading held */
  onAccountsCredits: (cb: (a: Pick<Accounts, "credits" | "untracked">) => void) =>
    onSeq<Pick<Accounts, "credits" | "untracked"> & { seq?: number }>("accounts_credits", (m) => cb({ credits: m.credits, untracked: m.untracked })),
  /** the console reader (main.rs): the provider's console in a sign-in window (`learn`: its first visit, shapes only), its
   * sign-in forgotten, a reading in a hidden window ("read", "signed_out" or "skipped"), what the first visit found */
  consoleOpen: (provider: string, learn: boolean) => invoke("console_open", { provider, learn }),
  consoleForget: (provider: string) => invoke("console_forget", { provider }),
  consoleRefresh: (provider: string) => invoke<string>("console_refresh", { provider }),
  consoleLearned: (provider: string) => invoke<Learned | null>("console_learned", { provider }),
  /** a console window closed (Done, its own close, a reading's end) */
  onConsoleClosed: (cb: (provider: string) => void) => listen<string>("console-closed", (e) => cb(e.payload)),
  /** a subagent's own conversation, by the call that started it (the step's id): answered as an `agent` line */
  agentIn: (tid: string, call: string) => tell("op", { tid, msg: { op: "agent", call } }),
  onAgent: (cb: (a: { call: string; view: View & { from?: number } }, tid: string) => void) => on<{ call: string; view: View & { from?: number } }>("agent", cb),
  /** a subagent the window shows whole (its detail): its transcript read on, its steps from `from` on */
  subIn: (tid: string, id: string, from: number) => tell("op", { tid, msg: { op: "sub", id, from } }),
  onSub: (cb: (m: { id: string; sub: Sub & { steps: SubStep[]; steps_from: number; prompt: string; result: string } }, tid: string) => void) =>
    on<{ id: string; sub: Sub & { steps: SubStep[]; steps_from: number; prompt: string; result: string } }>("sub", cb),
  /** stops one background task; the reply and the other tasks go on */
  taskStopIn: (tid: string, task: string) => tell("op", { tid, msg: { op: "task_stop", task } }),
  onAccounts: (cb: (a: Accounts) => void) => on<Accounts>("accounts", cb),
  /** the plan alone, a second or so before the rest of an accounts reading (the credits and OmniRoute ask other servers) */
  onAccountsPlan: (cb: (a: Pick<Accounts, "plan" | "plan_notes">) => void) => on<Pick<Accounts, "plan" | "plan_notes">>("accounts_plan", cb),
  send: (text: string, agent = false) => to("send", { text, agent }),
  sendDraft: (tid: string, text: string, draft: SendDraft, agent = false) => invoke("send", { tid, text, draft, agent }),
  onSendRejected: (cb: (m: SendDraft, tid: string) => void) => on<SendDraft>("send_rejected", cb),
  /** what the terminal had not sent in a conversation resumed here, for its box (newer cores) */
  onUnsent: (cb: (m: { text: string }, tid: string) => void) => on<{ text: string }>("unsent", cb),
  /** The earlier conversation asked for (`resumeIn`) has been read, or is not there: the next view has it, or says why (core
   * 0.17.0 on). */
  onResumed: (cb: (tid: string) => void) => on<{ id: string }>("resumed", (_, tid) => cb(tid)),
  trust: () => to("trust"),
  /** a smaller yes than `trust`: tazuna may run this project's own checks by itself */
  allowChecks: () => to("op", { msg: { op: "allow_checks" } }),
  /** the automations (lib/automations.ts): the list, answered as `automations` and sent again whenever one changes or runs;
   * saved (with no id a new one: the answer has its id), switched, run now, a run stopped, one taken off and put back, a
   * run's result read, and whether they run with tazuna closed */
  automations: () => to("op", { msg: { op: "automations" } }),
  onAutomations: (cb: (a: Automations) => void) => on<Automations>("automations", cb),
  automationSave: (id: string | null, a: Draft, on: boolean) => done({ op: "automation_save", id, ...a, on }),
  automationOn: (id: string, on: boolean) => done({ op: "automation_on", id, on }),
  automationRun: (id: string) => done({ op: "automation_run", id }),
  automationStop: (id: string, run: string) => done({ op: "automation_stop", id, run }),
  automationRemove: (id: string, removed = true) => done({ op: "automation_remove", id, removed }),
  automationRead: (id: string, run: string) => done({ op: "automation_read", id, run }),
  automationsClosed: (on: boolean) => done({ op: "automations_closed", on }),
  pickFolder: () => invoke<string | null>("pick_folder"),
  /** the quick-chat shortcut from anywhere ("Alt+Space"; empty: none); fails, with the one before still on, when it is no
   * shortcut or another app holds it */
  hotkey: (keys: string) => invoke("hotkey", { keys }),
  /** whether this computer writes the time with 24 hours (null: not known; lib/clock.ts) */
  clock24: () => invoke<boolean | null>("clock24"),
  pickFiles: () => invoke<string[]>("pick_files"),
  /** what `/` and `@` complete to here: the conversation's commands with what each does, and the project's files */
  complete: () => to("op", { msg: { op: "complete" } }),
  onComplete: (cb: (c: { commands: [string, string][]; files: string[] }, tid: string) => void) => on<{ commands: [string, string][]; files: string[] }>("complete", cb),
  /** an image file as a data URL (the page may not read files): `cwd` for a path an answer gives from its folder */
  imageData: (path: string, cwd?: string) => invoke<string>("image_data", { path, cwd }).then(sized),
  /** the same for a conversation on another computer, over there: in pieces (src/far.rs) */
  farImage: async (path: string) => { const [type, data] = await fromFar(path); return sized(`data:${type};base64,${btoa(data)}`); },
  /** a sound on a card of such a conversation */
  farSound: async (path: string) => Uint8Array.from((await fromFar(path))[1], (c) => c.charCodeAt(0)).buffer as ArrayBuffer,
  /** a picture on the web as a data URL, on the user's click alone (Pictures.tsx) */
  webImage: (url: string) => invoke<string>("web_image", { url }).then(sized),
  /** a pasted image's bytes saved as a file (src-tauri paste_image): its path, for the message */
  pasteImage: async (f: File) => invoke<string>("paste_image", new Uint8Array(await f.arrayBuffer()),
    { headers: { "x-ext": (f.type.split("/")[1] ?? "png").replace("jpeg", "jpg") } }),
  pasteClipboardImage: () => invoke<string | null>("paste_clipboard_image"),
  /** a picture the window drew, on the clipboard: by the shell on a Mac and Linux, by the page itself on Windows and in a
   * browser */
  copyPicture: async (png: Blob) => {
    if (inTauri && !navigator.userAgent.includes("Windows")) await invoke("copy_picture", new Uint8Array(await png.arrayBuffer()));
    else await navigator.clipboard.write([new ClipboardItem({ "image/png": png })]);
  },
  /** the same as a file, where the user picks; null when they picked nowhere */
  savePicture: async (png: Blob, name: string) => {
    if (inTauri) return invoke<string | null>("save_picture", new Uint8Array(await png.arrayBuffer()), { headers: { "x-name": name } });
    const a = Object.assign(document.createElement("a"), { href: URL.createObjectURL(png), download: name });
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 10_000);
    return name;
  },
  /** the files copied in the system's file manager, by path, in its order (a paste hands the page their contents alone) */
  copiedFiles: () => invoke<string[]>("copied_files"),
  /** files dropped on the window (and native drag enter/over/leave state for the drop overlay; review 25, D4). Anything
   * dragged comes through here on a Mac, a selected sentence too, with no paths: not a hover, and dropped, no files */
  onDrop: (cb: (paths: string[]) => void, onHover?: (over: boolean) => void) => import("@tauri-apps/api/webview").then(({ getCurrentWebview }) =>
    getCurrentWebview().onDragDropEvent((e) => {
      if (e.payload.type === "enter") onHover?.(e.payload.paths.length > 0);
      else if (e.payload.type === "leave") onHover?.(false);
      else if (e.payload.type === "drop") { onHover?.(false); cb(e.payload.paths); }
    })),
  interrupt: () => to("interrupt", { clickedW: Date.now() }),
  newChat: () => (forgetDiffs(current), to("new_chat")),
  setProfile: (name: string) => to("set_profile", { name }),
  models: () => to("op", { msg: { op: "models" } }),
  /** Antseed route preview for this menu only, keyed by the seller's full model id. An older core may never reply. */
  sellerCosts: (model: string, url: string) => {
    const tid = current, req = ++asks;
    return new Promise<SellerCosts | null>((resolve) => {
      if (!inTauri) return resolve(null);
      const off = on<{ req: number; costs: SellerCosts["costs"] | null; waits?: SellerCosts["waits"] | null }>("seller_costs", (m, from) => {
        if (from === tid && m.req === req) end(m.costs && { costs: m.costs, waits: m.waits ?? {} });
      });
      const end = (costs: SellerCosts | null) => { clearTimeout(late); off.then((u) => u(), () => {}); resolve(costs); };
      const late = setTimeout(() => end(null), 60_000); // (a gateway elsewhere: up to 13 s seen)
      off.then(() => tell("op", { tid, msg: { op: "seller_costs", model, url, req } })).catch(() => end(null));
    });
  },
  /** Told in steps, as they come: what was kept, the checks, how much each is used, the cache rates (null: none to be had, `error` why). Returns the stop; an older core never replies. */
  sellerFacts: (model: string, url: string, say: (facts: SellerFacts | null, done: boolean, error?: string) => void) => {
    const tid = current, req = ++asks;
    if (!inTauri) { say(null, true); return () => {}; }
    const off = on<{ req: number; facts: SellerFacts | null; done: boolean; error?: string }>("seller_facts", (m, from) => {
      if (from === tid && m.req === req) { say(m.facts, m.done, m.error); if (m.done) end(); }
    });
    const end = () => { clearTimeout(late); off.then((u) => u(), () => {}); };
    const late = setTimeout(() => { say(null, true); end(); }, 60_000);
    off.then(() => tell("op", { tid, msg: { op: "seller_facts", model, url, req } })).catch(() => { say(null, true); end(); });
    return end;
  },
  /** one provider's model list again, or every one (free requests: the providers' lists alone) */
  refreshModelList: (provider?: string) => to("op", { msg: { op: "refresh_model_list", ...(provider ? { provider } : {}) } }),
  saveModelServer: (tid: string, req: number, server: { name: string; url: string; key?: string; model?: string; efforts?: string[] }) =>
    tell("op", { tid, msg: { op: "model_server", req, ...server } }),
  removeModelServer: (tid: string, req: number, url: string) => tell("op", { tid, msg: { op: "model_server", req, url, remove: true } }),
  onModelServer: (cb: (m: ModelServerResult, tid: string) => void) => on<ModelServerResult>("model_server", cb),
  setModel: (c: ModelChoice, effort?: string) => to("op", { msg: { op: "model", model: c.model, url: c.url, key_env: c.key_env, effort } }),
  setEffort: (effort: string) => to("op", { msg: { op: "effort", effort } }),
  onModels: (cb: (m: Models, tid: string) => void) => on<Models>("models", cb),
  /** how the model lists stand while they are renewed; the rows follow with the last one */
  onModelLists: (cb: (m: { catalogs: Catalog[] }, tid: string) => void) => on<{ catalogs: Catalog[] }>("model_lists", cb),
  /** a menu bar item (macOS): new-chat, open-folder, palette, shortcuts, theme and the rest (main.rs `menu`) */
  onMenu: (cb: (id: string) => void) => listen<string>("menu", (e) => cb(e.payload)),
  /** something runs in the window, or nothing does any more: while something does, the shell asks before it closes */
  busy: (on: boolean) => invoke("busy", { on }),
  /** the window is to close (its button, ⌘Q, Quit in the Dock) while something runs: what happens is the page's to say, by
   * `leave` (`close`: it may go) */
  onLeaving: (cb: () => void) => listen<number>("leaving", () => cb()),
  leave: (close: boolean) => invoke("leave", { close }),
  onExit: (cb: (tid: string) => void) => listen<string>("tazuna-exit", (e) => cb(e.payload)),
  /** Each thread's session as its core sends it: a view carries the blocks from `from` on (the ones that changed), merged
   * here with that thread's blocks from before. */
  onView: (cb: (v: View, tid: string) => void) => {
    const { blocks, calls, subs } = held;
    return on<View & { from?: number; calls_from?: number; subagents_from?: number }>("view", (p, tid) => {
      const old = blocks.get(tid) ?? [], from = p.from ?? 0, oldCalls = calls.get(tid) ?? [], callsFrom = p.calls_from ?? 0;
      const mergedSubs = mergeList(subs.get(tid) ?? [], p.subagents ?? [], p.subagents_from ?? 0);
      if (from > old.length || callsFrom > oldCalls.length || !mergedSubs) { tell("op", { tid, msg: { op: "full" } }).catch(() => {}); return; } // (one just closed may still have sent this)
      const merged = old.slice(0, from).concat(p.blocks), mergedCalls = oldCalls.slice(0, callsFrom).concat(p.calls ?? []);
      blocks.set(tid, merged);
      calls.set(tid, mergedCalls);
      subs.set(tid, mergedSubs);
      cb({ ...p, blocks: merged, calls: mergedCalls, subagents: mergedSubs }, tid);
    });
  },
};

/** A list the core sends as what changed: its items from `from` on after those kept; null where they do not join. */
export const mergeList = <T,>(had: T[], got: T[], from: number): T[] | null => (from > had.length ? null : had.slice(0, from).concat(got));

/** A path as the core reads it in a message: quoted when it has a space (src/live.rs words). */
export const quotePath = (p: string) => (/\s/.test(p) ? `"${p}"` : p);
/** A message as the box sends it: its text, then its attachments' paths (quoted when they hold a space; the core sends
 * images as images). App compares a refused send's prompt with it. */
export const composed = (d: SendDraft) => [d.text.trim(), (d.files ?? []).map(quotePath).join(" ")].filter(Boolean).join(" ");

/** The quick-chat shortcut from anywhere, as Settings saved it (empty: none). */
export const HOTKEY = "tazuna.hotkey";
export const defaultHotkey = typeof navigator !== "undefined" && navigator.userAgent.includes("Mac") ? "Alt+Space" : "Ctrl+Alt+Space";

/** On macOS in the app the menu bar owns the shortcuts (its items send `menu`); elsewhere the window's key handlers do. */
export const menuKeys = inTauri && navigator.userAgent.includes("Mac");

/** A check: newer() drops a reply older than one applied, per key, and lets every listener of the same reply through. */
export function demoSeq() {
  const seen = new Map<string, number>();
  const got = [newer(seen, "a", 2), newer(seen, "a", 2), newer(seen, "a", 1), newer(seen, "a", 3), newer(seen, "b", 1), newer(seen, "a", undefined)].join();
  if (got !== "true,true,false,true,true,true") throw new Error(`newer: ${got}`);
  // the subagents' list (`subagents_from`), a subagent's steps (`steps_from`) and its sheet (`from`) go as what changed
  const sub = (id: string, n: number) => ({ id, steps_n: n }) as unknown as Sub;
  const list = mergeList([sub("a", 1), sub("b", 1)], [sub("b", 2), sub("c", 0)], 1);
  if (list?.map((x) => `${x.id}${x.steps_n}`).join() !== "a1,b2,c0" || mergeList([sub("a", 1)], [], 3) !== null) throw new Error(`list: ${JSON.stringify(list)}`);
  const full = (steps: SubStep[], from: number) => ({ ...sub("a", steps.length + from), steps, steps_from: from, prompt: "p", result: "" });
  const one = mergeSub(undefined, full([[1, "Read", "Reading a"]], 0))!, two = mergeSub(one, full([[2, "Grep", "Searching"]], 1))!;
  if (two.steps.length !== 2 || two.steps[1][1] !== "Grep" || mergeSub(one, full([], 5)) !== null) throw new Error(`steps: ${JSON.stringify(two)}`);
  const view = (n: number) => ({ blocks: Array.from({ length: n }, (_, i) => ({ kind: "prompt", text: String(i) })) }) as unknown as View;
  const sheet = mergeAgent(view(3), { ...view(1), from: 2 });
  if (sheet?.blocks.length !== 3 || mergeAgent(view(1), { ...view(1), from: 4 }) !== null || mergeAgent(view(3), view(1))?.blocks.length !== 1) throw new Error("sheet");
  console.log("seq ok");
}
