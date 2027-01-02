import type { Sub } from "./tazuna";
// What the window shows. Today filled from demo data; next from tazuna's app server (the same events the CLI renders).
export type Thread = { id: string; title: string; project?: string; running?: boolean;
  /** the project of its folder it is filed in (core 0.4.20 on; `project` is the folder's path) */
  group?: string;
  /** where it ran (a project's name, or "chat") and when it last did (seconds since 1970): the row's second line */
  place?: string; at?: number;
  /** the model it ran on (no longer on the row since desktop 0.1.94: in the conversation and the palette) */
  model?: string;
  /** its first message in full, where the title is shortened from it: the row's tooltip */
  full?: string;
  /** words of yours that never went wait in its box (the window closed or crashed with them), until it is opened */
  unsent?: boolean;
  /** how a reply here ended while you were elsewhere, until it is opened */
  news?: "new" | "failed" | "checks";
  /** how many messages it holds (the saved list's count) */
  messages?: number;
  /** what tells it from a row with the same title (the model, else its length), said on its second line (review 16) */
  twin?: string;
  /** its computer's name, where conversations of several stand together; `shut`: that one is offline and this is not kept here */
  pc?: string; shut?: boolean;
  /** kept at the top of the list since then (milliseconds) */
  pinned?: number;
  /** its ID, to name it in a message (lib/chats.tsx); null: it is on another computer, and cannot be read from here */
  handle?: string | null };
export type Project = { name: string; path?: string;
  /** before its name in a list of folders: what tells it from another of that name, or the folder it is in (lib/folders.ts) */
  before?: string; open: boolean; pending?: number; threads: Thread[];
  /** the folder's projects, in the order they were made, an empty one too (core 0.4.20 on) */
  groups?: string[] };
/** One step before the answer: a tool call (with what it was given and what came back), a stretch of thinking, or what
 * the model said between steps (`said`: its `text`, a quiet line in the fold; only prose after the last step is the answer). */
export type ToolStep = {
  verb: string; target: string; detail?: string; secs: number; ok: boolean; running?: boolean;
  /** when a running one began, Unix ms (newer cores) */
  since?: number;
  /** cut off when its reply was stopped: it has no result */
  stopped?: boolean;
  /** you said no to it: neither done nor failed (its result is the sentence written for the model, not shown) */
  declined?: boolean;
  /** (with `declined`) not you: tazuna's reviewer, or an automation's rights; its result says why */
  refused?: boolean;
  /** nothing tells how a command went: a pipe hides its exit code, and its output has no count and no last word */
  unclear?: boolean;
  /** still open while a question to you is: it has not started (it read "Running … 3.0 s" while the card asked) */
  waiting?: boolean;
  /** still open while its conversation waits until the plan has room again: it has not started either */
  paused?: boolean;
  /** the call's id: a subagent's own conversation is asked for by it */
  id?: string;
  kind?: "tool" | "thinking" | "said"; name?: string; input?: Record<string, unknown> | null; result?: string; text?: string;
  /** the conversation's folder (its view's cwd): the step's paths and commands are shown from it */
  cwd?: string;
  /** what its turn changed (its change card), once the turn is over: an edit's lines are numbered from the turn's diff
   * (a done edit's alone: not one that failed, was declined or stopped) */
  change?: Change;
  /** an edit's pieces that get no numbers: replace_all's, or rewritten later in the turn (lib/steps.ts `rewritten`) */
  unsure?: boolean[];
  /** the subagent an Agent call started (core subagents.rs): its row in the fold, or "Started … in the background" */
  sub?: Sub;
  /** a command's tests, passed and failed, where its output sums them up (newer cores) */
  tests?: [number, number] | null;
  /** the short thought that led to it, shown in its details (lib/steps.ts `listed`) */
  why?: string;
};
export type ChangedFile = { path: string; added: number | null; removed: number | null; status: string;
  /** another conversation at work in the folder may have written it: on the card, and Undo leaves it alone */ shared?: boolean;
  /** over 10 MB and not in git: there is no copy of it, and Undo leaves it alone (`shared` is said too) */ big?: boolean };
/** What one turn changed (the core's git snapshots before and after it). */
export type Change = { turn: number; files: ChangedFile[]; undone: boolean; canUndo: boolean;
  /** undone, and Redo takes it back now (the newest undo, nothing sent since; newer cores) */
  canRedo?: boolean;
  /** the turn as its card is (where, what it lists): its diff is kept under it for a step's line numbers */
  key?: string };
/** tazuna's own check of a reply (its tests, a type check). `none`: it gave no result, and why (`why`). */
export type Checked = { cmd: string; state: "running" | "passed" | "failed" | "stopped" | "none"; why?: string; secs: number;
  /** the end of a failure's output */ output?: string;
  /** it failed and went back to the model: the reply under it is the fix */ sentBack?: boolean;
  /** the last check after fix rounds: how many, and what all of the replies came to */
  whole?: { fixes: number; cost: number | null; plan: boolean; secs: number; estimate?: boolean; basis?: Meta["basis"] } };
/** One model call of a reply: what it called (tool verbs, or empty for the answer alone), its tokens, timing and cost. */
/** `model`, `role`: the call's own, where the core sends them; only then is `cost` the call's price as charged (else an
 * estimate at the conversation's prices of now: not shown). `cost` null: not known (no usage reported, or cut off by a stop) */
export type Call = { tools: string; fresh: number; cached: number; out: number; cost: number | null; firstMs: number | null; tps: number | null; totalMs: number | null;
  model?: string; role?: string | null; /** `cost` is at list prices, not as charged */ estimate?: boolean; /** it found next to nothing in the provider's cache, and why (Receipt.tsx `lostSaid`) */ lost?: Lost };
/** Why a call read next to nothing from the cache: the step before was too long ago (`pause`), ran on another model or went
 * to another provider, or none of these (`gone`); and how long after it the call began. */
export type Lost = { why: "pause" | "model" | "provider" | "gone"; idleMs: number | null };
/** How one turn was paid, as the core says it ran: on the Claude plan (not billed), or to a provider, at `perM` dollars per
 * million input, cached input and output tokens (a cache write's surcharge not in them). `providers`: a turn whose calls
 * went to more than one, in order (then no `provider` and no `perM`). Where the core does not say, there is no Billing at
 * all, and a receipt shows its total alone; a `plan` it does not send is not known, never "not on the plan". */
export type Billing = { plan?: boolean; provider?: string; perM?: [number, number, number]; providers?: string[] };
/** Who a turn paid, in words: "SubRouter", "SubRouter and OpenRouter"; undefined on the plan, where that is not known, and
 * where nobody is named. */
export const paidTo = (b?: Billing) => (b?.plan !== false ? undefined : b.provider ?? (b.providers?.length ? new Intl.ListFormat("en").format(b.providers) : undefined));
export function demoBilling() {
  // a `plan` the core did not send is not known: nobody is named as paid (absent was read as "not on the plan")
  const got = [paidTo({ plan: false, provider: "Anthropic API" }), paidTo({ provider: "SubRouter" }), paidTo({ plan: true, provider: "x" }), paidTo(undefined), paidTo({ plan: false })];
  if (got.join("|") !== "Anthropic API||||") throw new Error(`billing: ${JSON.stringify(got)}`);
  console.log("billing ok");
}
/** `in`: all of the reply's input tokens, the cached ones included, `cached` those read from the cache; `out`: its output
 * tokens (the receipt's line); `subCalls`: its subagents' model calls, in `cost` but not in `calls`. `cost` null: no amount
 * can be told; `estimate`: it is tazuna's at list prices (nobody reported one); `uncounted`: tries the provider may have
 * billed that are not in it; `unknownCalls`: calls whose cost is not known, not in it either */
export type Meta = { /** when the reply ended, Unix ms */ endedAt?: number; cost: number | null; tokens: number; in?: number; cached?: number; out?: number; cachedPct?: number; secs: number; calls?: Call[]; billing?: Billing; subCalls?: number;
  estimate?: boolean; uncounted?: number; unknownCalls?: number;
  /** what recordings listened to on the way cost, by who was paid: in `cost`, in none of `calls`, and paid on a plan too */ heard?: [who: string, cost: number, /** "see": a picture looked at, "make": something made, else a recording listened to */ what?: string][];
  /** what subagents on other models cost (`/build`), by who was paid, and whether that is a plan (not billed): as `heard` */ helped?: [string, number, boolean][];
  /** on a provider that names neither who answered nor the cost: what the balance went down by, or its cheapest price (`rest_next`: the rest is in the next turn's) */ basis?: "balance" | "at_least" | "rest_next";
  /** the turn compacted the conversation: all it did ("only": a /compact), or beside its other work ("also": claude's or
   * the own loop's own compaction mid-turn). Its receipt says what the cost went into */
  compaction?: "only" | "also" };
/** A share as a whole percent that never rounds up to all of it: 99.6% of the input cached is "99%", only all of it "100%". */
export const pct = (part: number, whole: number) => (part >= whole ? 100 : Math.min(99, Math.round((100 * part) / whole)));
/** The cache's share to a tenth of a percent (the user, 2026-11-26: the receipt, the usage bar and the sidebar said "99%"
 * for anything from 98.5 to 99.9): "99.8%", only all of it "100%", never rounded up to it ("99.9%" at most short of all). */
export const pct1 = (part: number, whole: number) => (part >= whole ? 100 : Math.min(99.9, Math.round((1000 * part) / whole) / 10));
/** A share as written: always one decimal ("86.0", beside "85.3" a bare "86" read as never changed), only none and all whole ("0", "100"). */
/** A text from claude, or from the core before 0.3.7 (a recording), with its " · " joins as commas ("Claude · subscription"
 * is "Claude, subscription"; the core says it without them since): the terminal's way, not the window's (the user, 2026-11-27: middle dots read as AI slop). A part that ends a sentence starts
 * the next one: "risk. On your plan", never "risk., on your plan" (core ui commas, the user, 2026-12-01). */
export const unDot = (s: string) => s.replace(/([.!?]?)\s+·\s+(.?)/g, (_, end: string, next: string) => (end ? `${end} ${next.toUpperCase()}` : `, ${next}`));
export const pctText = (n: number) => (n <= 0 ? "0" : n >= 100 ? "100" : n.toFixed(1));
/** The middle value (of two, their mean); null for none. */
export const median = (xs: number[]) => { const s = [...xs].sort((a, b) => a - b), m = s.length >> 1; return !s.length ? null : s.length % 2 ? s[m] : (s[m - 1] + s[m]) / 2; };
/** Output tokens a second while writing, over several calls: their output over their time after the first token (each
 * call's `tps` is its own), the calls without a speed left out; null where none has one. The receipt's total and the work
 * panel's Stats say it the same (the user, 2026-11-25: "219 t/s"). */
export const writing = (calls: { out: number; tps: number | null }[]) => {
  const w = calls.filter((c) => c.tps && c.out), secs = w.reduce((a, c) => a + c.out / c.tps!, 0);
  return secs ? w.reduce((a, c) => a + c.out, 0) / secs : null;
};
export type Message =
  | { role: "user"; text: string; queued?: boolean; edit?: { cp: number; block: number };
      /** the earlier conversation's summary that went in front of it (`@`, "Continue from…"): its card */
      earlier?: { title: string; text: string; tokens: number };
      /** the summaries of the chats it names by their IDs, which went in front of it too (lib/chats.tsx) */
      named?: { chats: string[]; text: string; tokens: number };
      /** waiting in the window behind the reply (App's queue): "Send now" can stop the reply and send it at once */
      held?: boolean;
      /** the queue does not go on by itself, and why ("the last reply failed") */
      hold?: string }
  | { role: "agent"; prose: string[]; tools?: ToolStep[]; change?: Change; checked?: Checked; meta?: Meta; routedChat?: boolean; ask?: string;
      /** what models for single jobs made on the way: each a card over the answer (lib/making.ts) */
      made?: { id: string; m: import("./making").Made }[];
      /** a plain chat's answer: "Send to agent" beside Copy */
      chat?: boolean;
      /** the agent answered in the chat's place: why ("needed to look something up"; empty when you sent it there) */
      handedOff?: string;
      /** a reply that ended without its answer: the provider's error in words (and as it came), or stopped by you */
      failure?: Failure;
      /** errors the reply met and went on past, as the core wrote them */
      notes?: string[];
      /** a call being tried again while the reply runs, as the core says it ("…: 2 tries failed, trying again (HTTP 429…)");
       * `retryAt` (epoch ms) and `tries` where the core sends them (old cores send neither: no countdown) */
      retrying?: string; retryAt?: number; tries?: number; of?: number;
      /** what the core says about the conversation itself, not an error: a saved one whose model cannot run here now, the
       * own loop's auto-compaction gone off for the conversation */
      info?: string[];
      /** its turn went on under a "Context compacted" divider, or under a message claude took in on the way: this part is done,
       * its steps go on in the block below */
      cut?: boolean;
      /** the subagents it started in the background: a card under the answer, which outlives the fold (mockups/v15.html, E) */
      subs?: Sub[] }
  /** what the core says between turns: a model switch that went on in a new session ("continued on X"), a quiet divider */
  | { role: "notice"; text: string };
/** `text` is the error's message alone ("[404]: … not found."), `raw` the notice as the core wrote it; both empty for a
 * reply you stopped without an error */
export type Failure = { text: string; raw: string; stopped: boolean; /** the message it answered, for Retry */ ask: string;
  /** stopped by you while a call was being tried again */
  retrying?: boolean;
  /** cut off with no error said: tazuna or its agent ended in the middle of it */
  cut?: boolean;
  /** what would set it right, and whose model it was (not known: a server of the user's own, Claude) */
  need?: Need; provider?: string; /** the model that was asked */ model?: string };
export type Need = "key" | "sign_in" | "claude" | "balance";
export type Usage = { contextPct: number; contextUsed: string; contextMax: string;
  /** the model's whole window where the share is of less (`contextMax` usable: the own loop's input room), else empty */
  contextFull?: string; plan5h: number | null; plan5hReset: string; planWeek: number | null;
  threadCost: number; threadTurns: number; cachedPct: number; saved: number; today: number; todayTurns: number; todaySeries: number[];
  /** SubRouter's balance in dollars, where a key is set */
  balance?: number | null };
export type Session = { model: string; effort: string; mode: string; branch: string; changed: number; lastCost: number; /** its model sent a picture back: it takes none */ blind?: boolean };

// how a maker writes its own name; a short word in UPPER is an acronym (a quantisation, "vision-language")
const BRAND: Record<string, string> = { deepseek: "DeepSeek", gpt: "GPT", glm: "GLM", qwen: "Qwen", gemini: "Gemini", gemma: "Gemma", grok: "Grok",
  mistral: "Mistral", codestral: "Codestral", devstral: "Devstral", ernie: "ERNIE", nemotron: "Nemotron", kimi: "Kimi", llama: "Llama", muse: "Muse",
  minimax: "MiniMax", phi: "Phi", olmo: "OLMo", hermes: "Hermes", sonar: "Sonar", zai: "Z.ai", swe: "SWE", mimo: "MiMo" };
const UPPER = new Set(["oss", "ud", "vl", "hc", "it", "xxs", "xs", "moe", "r1", "v3"]);
const HYPHENED = new Set(["GPT", "GLM"]);

/** A model's name as people say it, from its id: "claude-opus-5-5" is "Opus 5.5", "deepseek-v4.1-flash-1017-fast"
 * "DeepSeek V4.1 Flash 1017 Fast", "gpt-6.1-sol" "GPT-6.1 Sol", "agy/gemini-4-hydrogen-high" "Gemini 4 Hydrogen",
 * "ernie-5.5-flash-preview:free" "ERNIE 5.5 Flash Preview (free)". The terminal has the same rule (src/ui/mod.rs
 * pretty_model); until desktop 0.1.78 every model but Claude's showed its id (design review 6). */
/** A model's name where its price stands beside it: "GLM-5.3", not "GLM-5.3 (free)" and "free" (review 55). */
export const besidePrice = (id?: string | null) => modelLabel(id).replace(/ \(free\)$/i, "");
export function modelLabel(id?: string | null): string {
  if (!id) return "";
  // a pinned Antseed seller's id carries its peer ("<40 hex>@deepseek-v4.1-flash"): the seller pill names it
  let m = id.trim().split(/\s/)[0].replace(/^[0-9a-f]{40}@/i, "");
  // an OpenRouter alias ("~anthropic/claude-opus-latest"): the family, and that it follows the latest ("Claude Opus (latest)")
  const alias = m.match(/^~[\w.-]+\/(.+?)(-latest)?$/);
  if (alias) return `${modelLabel(alias[1])}${alias[2] ? " (latest)" : ""}`;
  const c = m.match(/^(?:claude-)?(opus|sonnet|haiku|fable)-(\d+)(?:[-.](\d+))?/i);
  // a thinking variant (Antigravity's "claude-opus-4-6-thinking"), context size (-1m, -500k; review 25, P3), and
  // level/speed variants (Devin's "claude-opus-5-5-low-fast", "claude-sonnet-4-6-1m")
  const tail = c ? m.slice(c[0].length).toLowerCase().split(/[-_]/) : [];
  const ctxTags = tail.filter((w) => /^(1m|2m|500k|200k)$/.test(w)).map((w) => w.toUpperCase());
  const levels = tail.filter((w) => /^(minimal|low|medium|high|xhigh|max|fast|lightning|priority)$/.test(w))
    .map((w) => (w === "xhigh" ? "XHigh" : `${w[0].toUpperCase()}${w.slice(1)}`));
  if (c) return `${c[1][0].toUpperCase()}${c[1].slice(1).toLowerCase()} ${c[2]}${c[3] ? `.${c[3]}` : ""}${/-thinking(?:-|$)/i.test(m) ? " thinking" : ""}${ctxTags.length ? ` ${ctxTags.join(" ")}` : ""}${levels.length ? ` ${levels.join(" ")}` : ""}`;
  const route = m.includes("/") ? m.split("/")[0] : "";
  m = m.replace(/^[\w.-]+\//, "");
  const free = m.endsWith(":free");
  m = m.replace(/:free$/, "");
  // OmniRoute's ids carry the level the effort already says
  if (route === "agy") m = m.replace(/-(low|medium|high|xhigh|max)$/, "");
  const t = m.split("-").filter(Boolean), out: string[] = [];
  for (let i = 0; i < t.length; i++) {
    let w = t[i];
    // a version split in two ("v4-1", "5-5", "qwen3-8") is one: "V4.1", "5.5", "Qwen3.8"
    if (/(^v?\d+(\.\d+)?$|[a-z]\d+$)/i.test(w) && /^\d$/.test(t[i + 1] ?? "") && !w.includes(".")) { w = `${w}.${t[i + 1]}`; i++; }
    const lower = w.toLowerCase(), brand = Object.keys(BRAND).find((b) => lower === b || (lower.startsWith(b) && /^\d/.test(lower.slice(b.length))));
    let word = brand ? BRAND[brand] + w.slice(brand.length) : lower === "xhigh" ? "XHigh" : UPPER.has(lower) || /^[a-z]{0,3}\d[a-z0-9_]*$/i.test(w) && /[a-z]/i.test(w) && w.length <= 8 ? w.toUpperCase()
      : /^v\d/i.test(w) ? `V${w.slice(1)}` : w[0].toUpperCase() + w.slice(1);
    if (out.length && HYPHENED.has(out[out.length - 1]) && /^\d/.test(word)) { out[out.length - 1] += `-${word}`; continue; }
    out.push(word);
  }
  return out.join(" ") + (free ? " (free)" : "");
}

/** The cases of modelLabel, in one place for both apps: `npx tsx -e 'import("./src/lib/types.ts").then(m => m.demoModels())'`. */
export const MODEL_NAMES: [string, string][] = [
  ["claude-sonnet-4-6-1m", "Sonnet 4.6 1M"], ["claude-sonnet-4-6-thinking-1m", "Sonnet 4.6 thinking 1M"], ["gemini-4-neon-xhigh", "Gemini 4 Neon XHigh"],
  ["swe-2-1-medium", "SWE 2.1 Medium"], ["mimo-v2.6-flash:free", "MiMo V2.6 Flash (free)"], ["claude-opus-5-5-low-fast", "Opus 5.5 Low Fast"], ["claude-opus-5-5-xhigh", "Opus 5.5 XHigh"], ["claude-opus-5-5-medium", "Opus 5.5 Medium"], ["claude-opus-4-5-20251101", "Opus 4.5"],
  ["claude-opus-5-5", "Opus 5.5"], ["claude-haiku-4-5-20251001", "Haiku 4.5"], ["haiku", "Haiku"], ["claude-opus-4-6-thinking", "Opus 4.6 thinking"],
  ["claude-opus-4.6", "Opus 4.6"],
  ["deepseek-v4.1-flash-1017-fast", "DeepSeek V4.1 Flash 1017 Fast"], ["deepseek-v4-1-flash-1017", "DeepSeek V4.1 Flash 1017"],
  ["gpt-6.1-sol", "GPT-6.1 Sol"], ["gpt-5", "GPT-5"], ["gpt-oss-120b", "GPT OSS 120B"], ["glm-5.3-flash-ultrafast", "GLM-5.3 Flash Ultrafast"], ["mistral-small-2603", "Mistral Small 2603"],
  ["codestral-2508", "Codestral 2508"], ["grok-4.7", "Grok 4.7"], ["agy/gemini-4-hydrogen-high", "Gemini 4 Hydrogen"], ["muse-ember", "Muse Ember"],
  ["baidu/ernie-5.5-flash-preview:free", "ERNIE 5.5 Flash Preview (free)"], ["ernie-5-5-flash-preview", "ERNIE 5.5 Flash Preview"],
  ["nemotron-3.5-super-vl", "Nemotron 3.5 Super VL"], ["qwen3.8-flash-next-unsloth-ud-iq3_xxs", "Qwen3.8 Flash Next Unsloth UD IQ3_XXS"],
  ["qwen3-8-omni-flash", "Qwen3.8 Omni Flash"], ["gemma-3-4b-it", "Gemma 3 4B IT"], ["codestral-2508 off 0.3,0.03,0.9", "Codestral 2508"], ["zai-glm-5.3", "Z.ai GLM-5.3"],
  ["~anthropic/claude-opus-latest", "Claude Opus (latest)"], ["~openai/gpt-latest", "GPT (latest)"],
];
export function demoTitles() {
  const got = [titleFrom("github.com/acme/app/pull/1476 good to approve now?"), titleFrom("https://acme.atlassian.net/browse/T-1214\nwhat is this about?"), titleFrom("acme.atlassian.net/T-1214"), titleFrom("/image a kite"), titleFrom("/image")];
  if (got.join("|") !== "app PR #1476 good to approve now?|Jira T-1214: what is this about?|Jira T-1214|a kite|/image") throw new Error(`titles: ${got.join("|")}`);
  const short: [string, string][] = [
    ["can you please check my laptop and see if i can save some storage somehow? e.g. caches", "Check my laptop and see if i can save some storage somehow?"],
    ["The retry test fails on CI but passes locally. Can you find out why and fix it?", "The retry test fails on CI but passes locally"],
    ["what is your model name", "What is your model name"], ["hey, could you fix the login page", "Fix the login page"],
    ["Bump the TLS library to the latest minor", "Bump the TLS library to the latest minor"], ["test", "Test"],
    ["Refactor the session store so that every write goes through one queue and the reads never block on a disk flush", "Refactor the session store so that every write goes through…"],
    ["change the greeting in main.rs to hello, tazuna and add a notes file", "Change the greeting in main.rs to hello, tazuna and add a notes file"],
    ["Change the greeting in main.rs to hello, tazuna and add a notes file listing every command we ran today", "Change the greeting in main.rs to hello, tazuna and add a…"],
    [`Change the greeting in main.rs to hello, tazuna and add a ${"x".repeat(80)}`, "Change the greeting in main.rs to hello, tazuna and add a…"],
  ];
  for (const [from, want] of short) if (shortTitle(from) !== want) throw new Error(`shortTitle(${from}): ${shortTitle(from)}, wanted ${want}`);
  if (shortTitle("my lowercase name", true) !== "my lowercase name") throw new Error("a given name stays");
  console.log("titles ok");
}

export function demoModels() {
  const bad = MODEL_NAMES.filter(([id, want]) => modelLabel(id) !== want).map(([id, want]) => `${id}: ${modelLabel(id)} (wanted ${want})`);
  if (bad.length) throw new Error(bad.join("\n"));
  console.log("model names ok");
}

/** Whether a model row is what was typed, by what the row shows (`shown`: its name as drawn, its label, its id, its place,
 * its provider): every word typed is in it, in any case and order, where "-", "_", "/" and ":" read as a space too. The whole
 * text as one substring found nothing for "deepseek v4.1" in "deepseek-v4.1-flash-1017" rows (2026-11-21). The terminal's
 * /model has the same rule (src/main.rs, model_matches). */
export function matchesWords(typed: string, shown: string): boolean {
  const hay = shown.toLowerCase(), both = `${hay} ${hay.replace(/[-_/:]/g, " ")}`;
  return typed.toLowerCase().split(/\s+/).filter(Boolean).every((w) => both.includes(w));
}
export function demoSearch() {
  const row = `${modelLabel("deepseek-v4.1-flash-1017")} deepseek-v4.1-flash-1017 deepseek-v4.1-flash-1017 SubRouter (kriora) SubRouter`;
  const yes = ["", "deepseek v4.1", "DeepSeek V4.1", "deepseek-v4.1", "flash deepseek", "v4.1 1017", "  v4.1   flash ", "subrouter flash"], no = ["deepseek v4.2", "pro deepseek", "openrouter"];
  const bad = [...yes.filter((q) => !matchesWords(q, row)), ...no.filter((q) => matchesWords(q, row)).map((q) => `${q} (matched)`)];
  if (bad.length) throw new Error(`search: ${bad.join(", ")}`);
  console.log("search ok");
}

/** A link as a few words: a GitHub pull request is "app PR #1521", an issue "repo issue #12", a repo
 * "owner/repo", a Claude artifact "Claude artifact", anything else its host and last path part. */
export function linkName(u: string): string {
  try {
    const url = new URL(u), p = url.pathname.split("/").filter(Boolean), host = url.hostname.replace(/^www\./, "");
    if (host === "github.com" && p.length >= 4 && (p[2] === "pull" || p[2] === "issues")) return `${p[1]} ${p[2] === "pull" ? "PR" : "issue"} #${p[3]}`;
    if (host === "github.com" && p.length >= 2) return `${p[0]}/${p[1]}`;
    if (/(^|\.)claude\.ai$/.test(host) && p[0] === "artifact") return "Claude artifact";
    if (host.endsWith(".atlassian.net")) { const k = u.match(/\b([A-Z][A-Z0-9]*-\d+)\b/); if (k) return `Jira ${k[1]}`; }
    if (!p.length) return host;
    const last = decodeURIComponent(p[p.length - 1]);
    return `${host}/${last.length > 40 ? `${last.slice(0, 39)}…` : last}`;
  } catch { return u; }
}

/** A conversation's name from its first message: its first line with each link said in words, and when that line was only
 * a link, the next line after it ("app PR #1485: good to approve?"). Until desktop 0.1.77 the first line as
 * typed, so a list of pasted links read "https://github.com/acme/a…" eight times (design review 5). */
/** An image file, by its name. */
export const IMAGE_FILE = /\.(png|jpe?g|gif|webp|svg|bmp|avif)$/i;
/** A recording, by its name. */
export const SOUND_FILE = /\.(m4a|mp3|wav|aac|ogg|oga|opus|flac|aiff?|caf|amr|weba)$/i;

/** The files the box attached to a message, as the message carries them: paths after its text (quoted where they hold a
 * space, src/components/Composer.tsx quotePath) or `@path` (the terminal's ctrl-v). Trailing images and recordings, and trailing quoted
 * paths, come off the text; a plain path someone typed at the end ("look at /etc/hosts") stays in it. */
export function attachments(text: string): { text: string; files: string[] } {
  const files: string[] = [];
  let rest = text.trimEnd();
  const tail = /(?:^|\s)(?:"((?:[A-Za-z]:\\|\/|~\/)[^"\n]+)"|@?((?:[A-Za-z]:\\|\/|~\/)\S+))$/;
  for (let m = rest.match(tail); m && (m[1] || IMAGE_FILE.test(m[2]) || SOUND_FILE.test(m[2])); m = rest.match(tail)) {
    files.unshift(m[1] ?? m[2]);
    rest = rest.slice(0, m.index).trimEnd();
  }
  return { text: rest, files };
}

/** A check of `attachments`: `node` on the two functions (types.ts has no imports a plain run needs). */
export function attachmentsDemo() {
  const eq = (a: unknown, b: unknown) => { if (JSON.stringify(a) !== JSON.stringify(b)) throw new Error(`${JSON.stringify(a)} != ${JSON.stringify(b)}`); };
  eq(attachments('is this intended? "/Users/me/Desktop/Screenshot 2026-11-24 at 11.26.34.png"'),
    { text: "is this intended?", files: ["/Users/me/Desktop/Screenshot 2026-11-24 at 11.26.34.png"] });
  eq(attachments("two /tmp/a.png /tmp/b.jpg"), { text: "two", files: ["/tmp/a.png", "/tmp/b.jpg"] });
  eq(attachments("what is wrong in @/tmp/paste-1.png"), { text: "what is wrong in", files: ["/tmp/paste-1.png"] });
  eq(attachments("look at /etc/hosts"), { text: "look at /etc/hosts", files: [] });
  eq(attachments('notes "/Users/me/My Notes/plan.md"'), { text: "notes", files: ["/Users/me/My Notes/plan.md"] });
  eq(attachments("make this a list /tmp/call.m4a"), { text: "make this a list", files: ["/tmp/call.m4a"] });
  eq(attachments("/tmp/only.png"), { text: "", files: ["/tmp/only.png"] });
  return "ok";
}

/** What tazuna told the model with a message ("[tazuna: ...]" before it, one or more), and the message as it was written. */
export function notesOf(text: string): { notes: string[]; text: string } {
  const notes: string[] = [];
  for (let m; (m = /^\[tazuna: ([\s\S]*?)\]\n\n/.exec(text)); text = text.slice(m[0].length)) notes.push(m[1]);
  return { notes, text };
}

export function titleFrom(text?: string | null): string {
  // the files a message carries are not its title: their paths come off, an image alone is named by its file
  const { text: words, files } = attachments(text ?? "");
  text = words || (files[0] ? files[0].slice(Math.max(files[0].lastIndexOf("/"), files[0].lastIndexOf("\\")) + 1) : text);
  const lines = notesOf(text ?? "").text.replace(/^\/image\s+(?=\S)/, "").split("\n").map((l) => l.trim()).filter(Boolean);
  if (!lines.length) return "";
  // a link pasted without its scheme ("github.com/acme/app/pull/1476") reads as one too (design review 7)
  const said = (l: string) => l.replace(/(?:https?:\/\/|\b(?=(?:www\.)?[a-z0-9-]+(?:\.[a-z0-9-]+)*\.(?:com|net|org|io|ai|dev|de)\/))[^\s<>()]+/gi,
    (u) => linkName((/^https?:/i.test(u) ? u : `https://${u}`).replace(/[.,;:!?)]+$/, ""))).replace(/\s+/g, " ").trim();
  const onlyLink = /^(https?:\/\/)?[a-z0-9.-]+\.[a-z]{2,}\/\S+$/i.test(lines[0]);
  return onlyLink && lines[1] ? `${said(lines[0])}: ${said(lines[1])}` : said(lines[0]);
}

/** A conversation's title from its first message, made short by rules on this machine (no model call): the name from
 * `titleFrom`, without a polite opening ("can you please …", "hey, …"), its first sentence, at most ~60 characters cut at a
 * word, with a capital. The sidebar listed eight rows of "what is your model name" and full sentences cut at the edge
 * (design review 9, variant A of mockups/v6.html). A name the user gave is shown as it is (`named`). */
export function shortTitle(text?: string | null, named = false, max = 60): string {
  const t = titleFrom(text);
  if (named || !t) return t;
  const filler = /^(?:(?:hey|hi|hello|ok(?:ay)?|so|quick question|please|pls)\b[,:!]?\s+|(?:can|could|would|will) (?:you|u)\s+(?:please\s+)?|i (?:want|need|'d like|would like) you to\s+|help me\s+(?=\w+)(?!out\b))/i;
  let s = t;
  for (let i = 0; i < 4 && filler.test(s); i++) s = s.replace(filler, "");
  // the first sentence: up to ". ", "? " or "! " (the question mark stays, a full stop goes)
  s = s.split(/(?<=[.?!])\s+/)[0].replace(/\.$/, "").trim() || t;
  // cut at a word past 60 characters; a short rest stays, so the title is the whole first sentence ("…and add a… — notes
  // file" said it in two halves, design review 14): 24 characters, or 4 words in 32, and 84 in all at most (one long word
  // let a 145-character title through)
  // (`max` Infinity: the whole first sentence, for the header, which has the room and cuts with an ellipsis of its own)
  const cut = s.slice(0, max).replace(/\s+\S*$/, ""), rest = s.slice(cut.length).trim();
  const short = (rest.length <= 24 || (rest.split(/\s+/).length <= 4 && rest.length <= 32)) && s.length <= 84;
  if (s.length > max && !short) s = `${cut}…`;
  return s.charAt(0).toUpperCase() + s.slice(1);
}

/** Dollars where room is short (the receipt line, the status bar, the line under the composer, Stats, the start page's
 * ledger, a slip's sums): $0 for nothing, "<$0.001" under a tenth of a cent, four decimals under a cent, three under a
 * dollar, then cents; zeros past the cents go ($0.005, $0.50). Until design review 14 two significant digits below a tenth
 * of a cent: "this chat $0.000060". A slip's own cells and tooltips keep the exact figure (`usdExact`). */
/** Thousands grouped from $1,000 up ("$1,234.46", design review 14: "$1234.46" read as one long number). */
const big = (n: number) => `$${n.toLocaleString("en-US", { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`;
// the thousands are told from the rounded figure: $999.995 is "$1,000.00", never "$1000.00"
export const usd = (n: number) => {
  if (n <= 0) return "$0";
  if (n < 0.001) return "<$0.001";
  const t = n.toFixed(n < 0.01 ? 4 : n < 1 ? 3 : 2);
  return Number(t) >= 1000 ? big(Number(t)) : `$${t.replace(/(\.\d\d\d*?)0+$/, "$1")}`;
};
/** Dollars as they are: as `usd` says them, and below a tenth of a cent with two significant digits ($0.000019), so a cheap
 * call does not read as free; $0 for nothing. (It rounded to cents from ten cents up: a receipt's total was "$0.17" over a
 * "$0.175", review 55.) */
export const usdExact = (n: number) => (n > 0 && n < 0.001 ? `$${n.toPrecision(2)}` : usd(n));
/** Names in a sentence: "a", "a and b", "a, b and c". */
export const andList = (l: string[]) => l.join(", ").replace(/, ([^,]*)$/, " and $1");
/** Seconds to a tenth ("2.4 s"), "<0.1 s" under a tenth: a step, a call's time to first token, never "0.0 s". */
export const tenths = (s: number) => (s < 0.1 ? "<0.1 s" : `${s.toFixed(1)} s`);
export function demoNumbers() {
  const got = [0, 0.000019, 0.00006, 0.001, 0.0012, 0.005, 0.0099999, 0.042, 0.1, 0.5, 0.9996, 1, 10.127].map(usd).join(" ");
  if (got !== "$0 <$0.001 <$0.001 $0.001 $0.0012 $0.005 $0.01 $0.042 $0.10 $0.50 $1.00 $1.00 $10.13") throw new Error(`usd: ${got}`);
  if (usd(1234.456) !== "$1,234.46" || usdExact(12345.6) !== "$12,345.60") throw new Error(`usd thousands: ${usd(1234.456)} ${usdExact(12345.6)}`);
  // near a thousand: the rounded figure decides
  const near = [usd(999.994), usd(999.995), usdExact(999.996), usdExact(999.994), usd(1000)].join(" ");
  if (near !== "$999.99 $1,000.00 $1,000.00 $999.99 $1,000.00") throw new Error(`usd near 1000: ${near}`);
  if ([0, 0.000019, 0.0042, 0.042, 0.1746, 0.41, 2.345].map(usdExact).join(" ") !== "$0 $0.000019 $0.0042 $0.042 $0.175 $0.41 $2.35" || [0, 0.04, 0.1, 2.345].map(tenths).join(" ") !== "<0.1 s <0.1 s 0.1 s 2.3 s") throw new Error("usdExact, tenths");
  // the cache's share to a tenth: 99.96% of the input is "99.9%", never "100%" short of all of it; a whole share keeps no ".0"
  const shares = [pct1(0, 100), pct1(1, 3), pct1(998, 1000), pct1(9996, 10000), pct1(100, 100), pct1(101, 100)].join(" ");
  if (shares !== "0 33.3 99.8 99.9 100 100") throw new Error(`pct1: ${shares}`);
  if ([0, 86, 85.3, 99.9, 100].map(pctText).join(" ") !== "0 86.0 85.3 99.9 100") throw new Error("pctText");
  console.log("numbers ok");
}

export const onMac = typeof navigator !== "undefined" && navigator.userAgent.includes("Mac");
/** A shortcut as this machine's keyboard says it: written the Mac's way in the code ("⌘⇧U"), "Ctrl+Shift+U" on Windows
 * and Linux, where the window showed ⌘ on keyboards that have none (design review 11). */
/** A word as a label starts: "Auto", "High" (a mode, an effort: their values stay lower case). */
export const capital = (w: string) => w.charAt(0).toUpperCase() + w.slice(1);
export const keysOf = (k: string, mac = onMac) => (mac ? k : k.replace(/[⌘⌃]/g, "Ctrl+").replace(/⇧/g, "Shift+").replace(/↵/g, "Enter"));
/** The file manager as this system names it: "Finder", "Explorer", the file manager elsewhere ("Open in Finder"). */
export const filesApp = typeof navigator === "undefined" ? "Finder" : onMac ? "Finder" : navigator.userAgent.includes("Windows") ? "Explorer" : "the file manager";
/** A path from the home folder: "~/code/shop-web"; whole where the home is not known yet, or the path is not in it. */
export const tilde = (path: string, home?: string | null) =>
  home && (path === home || (path.startsWith(home) && /[\\/]/.test(path[home.length]))) ? `~${path.slice(home.length)}` : path;
export function demoKeys() {
  const got = [keysOf("⌘⇧U", false), keysOf("⌘K", false), keysOf("⇧Tab", false), keysOf("⌘↵", false), keysOf("⌃⇧Tab", false), keysOf("⌘\\", true)].join(" ");
  if (got !== "Ctrl+Shift+U Ctrl+K Shift+Tab Ctrl+Enter Ctrl+Shift+Tab ⌘\\") throw new Error(`keys: ${got}`);
  const homes = [["/Users/x/code/shop-web", "/Users/x"], ["/Users/x", "/Users/x"], ["C:\\Users\\x\\code", "C:\\Users\\x"], ["/Users/xavier/a", "/Users/x"],
    ["/Users/Shared/build", "/Users/x"], ["/Users/x/a", null]].map(([p, h]) => tilde(p!, h)).join(" ");
  if (homes !== "~/code/shop-web ~ ~\\code /Users/xavier/a /Users/Shared/build /Users/x/a") throw new Error(`tilde: ${homes}`);
  console.log("keys ok");
}

/** The work panel's column, by rule (design reviews 11 and 12: it opened by itself at a turn's end and moved the reading
 * column under the reader, and Undo moved it back):
 * 1. a side chat or a subagent's sheet has the column: no panel, no tab;
 * 2. a choice made by hand in this conversation (the header's button, ⌘\, the tab) stands, in this conversation only;
 * 3. else it is never open: a project in a window of 1280 px or more has the folded tab on the sheet's edge ("Changes 2"),
 *    a plain chat and a narrower window have nothing. It never opens or closes by itself.
 * Closing it by hand is no choice: it goes back to its tab (`panelChoice`).
 * Open, it lies on the desk beside the sheet, and the reading column is centred in what is left (`left`: from the sheet's
 * edge to the column's 756 px box, its 28 px sides included), gliding there with the panel's slide (styles.css .tz-col;
 * design review 14: kept at its left edge, design review 12's B3, the text sat skewed right). Where the sheet beside a
 * panel of 300 px would be under 816 px (a window under 1372 px with the sidebar, any without it), the panel floats over the
 * conversation instead, under its tab, and nothing moves (`over`; design review 12, B2 of mockups/v9.html).
 * Its width (`w`) is the user's (`panel`, dragged by its edge; 300 at first), one for the window, held to 260 px at the
 * least and at the most (`max`) to 45% of the window and, beside the sheet, to what leaves the reading column 580 px of
 * text (a 636 px box, and the scrollbar's width where scrollbars always show: `sbw`, `--tz-sbw`): a smaller window holds it
 * narrower, a wider one gives it back. Over the conversation nothing beside
 * it needs room: 45% alone. Beside or over is the window's choice, not the width's: a width that decided it would flip the
 * panel onto the conversation in the middle of a drag. */
export const PANEL = { min: 260, base: 300 };
/** The sidebar's width, the user's too (dragged by its edge, kept for the window): 248 px at first, 208 at the least, at the
 * most 400 and a third of the window. */
export const SIDE = { min: 208, base: 248, most: 400 };
export const sideSize = (kept: number, width: number) => {
  const max = Math.max(SIDE.min, Math.min(SIDE.most, Math.floor(width / 3)));
  return { w: Math.round(Math.min(max, Math.max(SIDE.min, kept || SIDE.base))), max };
};
/** The terminal's height at the foot of the conversation, in the same way: 280 px at first, 120 at the least, at the most
 * what leaves the conversation over it 300 px (its top row, its box and some lines). */
export const TERM = { min: 120, base: 280, above: 300 };
export const termSize = (kept: number, height: number) => {
  const max = Math.max(TERM.min, height - 44 - TERM.above);
  return { h: Math.round(Math.min(max, Math.max(TERM.min, kept || TERM.base))), max };
};
/** `side`: the sidebar's width beside the sheet, 0 with it hidden (under 1000 px there is none). */
export function panelState(a: { project: boolean; width: number; choice?: boolean; pane?: boolean; panel?: number; sbw?: number; side?: number }): { open: boolean; tab: boolean; over: boolean; left: number; w: number; max: number } {
  const side = a.width < 1000 ? 0 : a.side ?? SIDE.base, sheet = a.width - (side ? side + 8 : 16);   // the sheet with the panel shut: 8 px from the window's edges
  const over = sheet - PANEL.base < 816;                   // a panel of 300 px would leave the sheet under 816 px
  const tab = a.project && a.width >= 1280, open = !!a.choice && !a.pane;
  const max = Math.max(PANEL.min, Math.floor(Math.min(a.width * 0.45, over ? Infinity : sheet - 636 - (a.sbw ?? 0))));
  const w = Math.round(Math.min(max, Math.max(PANEL.min, Number.isFinite(a.panel) ? a.panel! : PANEL.base)));
  const left = Math.max(0, ((open && !over ? sheet - w : sheet) - 756) / 2);
  if (a.pane) return { open: false, tab: false, over, left, w, max };
  if (a.choice) return { open: true, tab: tab && over, over, left, w, max };
  return { open: false, tab, over, left, w, max };
}
/** What stands at the right on one ground (lib/chrome.ts GROUND) floats there and takes no column. The conversation gives way by
 * what its text is missing and no more: not at all in a wide window, then as far to the left as it can go, then it gets
 * narrower, to 560 px; with less than that the piece lies over it (`over`). `width`: the sheet's; `left`, `rim`: what the text
 * keeps free at the left and the piece at the right. `l`, `r`: the room the conversation's column leaves at its sides. */
export function dockState(a: { width: number; left: number; rim: number; want: number; /** a scrollbar that takes room (Windows) */ bar?: number; /** the least its text is left */ least?: number }): { over: boolean; w: number; max: number; l: number; r: number } {
  // (the conversation's scrollbar stays at the window's edge, the piece beside it; once the conversation gives way its bar comes
  // with it, and would lie under the piece unless it goes all the way)
  if (a.bar) { const d = dockState({ ...a, bar: 0, rim: a.rim + a.bar + 6, least: 566 + a.bar }); return d.r ? { ...d, r: Math.max(d.r, d.w + a.rim + a.bar + 8) } : d; }
  const GAP = 24, fits = Math.floor(Math.min(a.width * 0.6, a.width - a.left - a.rim - GAP - (a.least ?? 560))), over = fits < 320, max = Math.max(PANEL.min, fits);
  const w = Math.round(over ? a.want : Math.min(max, Math.max(PANEL.min, Number.isFinite(a.want) ? a.want : PANEL.base))), side = w + a.rim + GAP, whole = a.width - a.left - side >= 700;
  return { over, w, max, l: over || whole ? 0 : Math.max(0, a.left - 28), r: over ? 0 : Math.max(0, whole ? 2 * (side + 350) - a.width : side - 28) };
}
/** The choice a click leaves for a conversation: open, or none (shut: its tab, where it has one). */
export const panelChoice = (open: boolean): boolean | undefined => (open ? undefined : true);
/** What Esc shuts, the innermost first: an open menu, popover or dialog (each shuts itself), then the work panel over the
 * conversation, and with neither it is the message box's Stop for a running reply (review of design review 12: the panel
 * went first and took Stop's Esc). */
export const escFor = (a: { menu: boolean; over: boolean }): "menu" | "panel" | "box" => (a.menu ? "menu" : a.over ? "panel" : "box");
export function demoPanel() {
  const st = (a: Parameters<typeof panelState>[0]) => { const s = panelState(a); return `${s.open ? "open" : "shut"}${s.tab ? "+tab" : ""}${s.open ? (s.over ? "+over" : `@${s.left}`) : ""}`; };
  const wd = (width: number, panel: number) => { const s = panelState({ project: true, width, choice: true, panel }); return s.over ? "over" : `${s.w}@${s.left}`; };
  const P = { project: true, width: 1280 }, by: Record<string, boolean | undefined> = {};
  // the tab opened in one conversation, then another opened: the choice is the first one's only
  by.a = panelChoice(false);
  const cases: [string, string, string][] = [
    ["a plain chat", st({ project: false, width: 1680 }), "shut"],
    ["a plain chat, opened by hand: beside, the column centred 184 px in", st({ project: false, width: 1680, choice: true }), "open@184"],
    ["a plain chat opened by hand, closed again", st({ project: false, width: 1680, choice: panelChoice(true) }), "shut"],
    ["a project, whatever it changed: folded to its tab", st(P), "shut+tab"],
    ["a project opened by its tab, 1280 px: over the conversation, under its tab", st({ ...P, choice: by.a }), "open+tab+over"],
    ["then another conversation in the project", st({ ...P, choice: by.b }), "shut+tab"],
    ["then a plain chat", st({ project: false, width: 1280, choice: by.c }), "shut"],
    ["the opened one closed again: its tab is back", st({ ...P, choice: panelChoice(true) }), "shut+tab"],
    ["a side chat or a subagent has the column", st({ ...P, choice: true, pane: true }), "shut"],
    ["1440 px: beside, the column centred 64 px in (700 px of text, 92 px each side of it)", st({ project: true, width: 1440, choice: true }), "open@64"],
    ["1440 px, the sidebar hidden: beside, centred 184 px in", st({ project: true, width: 1440, choice: true, side: 0 }), "open@184"],
    ["1280 px, the sidebar hidden: beside now, centred 104 px in", st({ project: true, width: 1280, choice: true, side: 0 }), "open@104"],
    ["1440 px, the sidebar dragged to 400: over", st({ project: true, width: 1440, choice: true, side: 400 }), "open+tab+over"],
    ["the sidebar: 248 at first, held between 208 and 400 or a third of the window", [[0, 1440], [100, 1440], [900, 1440], [900, 1020], [NaN, 1440]].map(([k, w]) => sideSize(k, w).w).join(" "), "248 208 400 340 248"],
    ["the terminal at the foot: 280 at first, 300 px of conversation left over it", [[0, 900], [50, 900], [2000, 900], [2000, 400]].map(([k, h]) => termSize(k, h).h).join(" "), "280 120 556 120"],
    ...([[1560, 300, "300 moves 0"], [1560, 440, "440 moves 66"], [1400, 380, "380 moves 106"], [1240, 300, "300 moves 106"], [1560, 720, "720 moves 626"], [1400, 720, "720 narrower 28+715"], [960, 300, "300 narrower 28+295"], [940, 300, "over"]] as const).map(([width, want, said]): [string, string, string] => {
      const d = dockState({ width, left: 56, rim: -1, want }); return [`on one ground, a sheet of ${width} px and ${want} at its right`, d.over ? "over" : d.l ? `${d.w} narrower ${d.l}+${d.r}` : `${d.w} moves ${d.r}`, said]; }),
    ["1440 px, shut: centred 214 px in", `${panelState({ project: true, width: 1440 }).left}`, "214"],
    ["1600 px: beside, centred 144 px in", st({ project: true, width: 1600, choice: true }), "open@144"],
    ["1372 px: an 816 px sheet, still beside, centred 30 px in", st({ project: true, width: 1372, choice: true }), "open@30"],
    ["1371 px: over", st({ project: true, width: 1371, choice: true }), "open+tab+over"],
    ["1100 px", st({ project: true, width: 1100 }), "shut"],
    ["900 px, opened by hand: over (no sidebar)", st({ project: true, width: 900, choice: true }), "open+over"],
    ["1000 px, opened: over, no tab under 1280", st({ project: true, width: 1000, choice: true }), "open+over"],
    ["1279 px, opened: over, no tab", st({ project: true, width: 1279, choice: true }), "open+over"],
    ["1000 px: the sheet (744) is narrower than the column, left 0", `${panelState({ project: true, width: 1000 }).left}`, "0"],
    ["1011 px: still 0", `${panelState({ project: true, width: 1011 }).left}`, "0"],
    ["1014 px: 1", `${panelState({ project: true, width: 1014 }).left}`, "1"],
    // the width dragged (`w@left`): the column centred in what is left, its text 700 px down to a 756 px sheet, then less
    ["1440 px at 300: 64 px each side of the column's box", wd(1440, 300), "300@64"],
    ["1440 px at 420: a 764 px sheet, 4 px", wd(1440, 420), "420@4"],
    ["1440 px at 560: held to 548, a 636 px sheet (580 px of text)", wd(1440, 560), "548@0"],
    ["1440 px, the most: 548", `${panelState({ project: true, width: 1440 }).max}`, "548"],
    ["1600 px at 420", wd(1600, 420), "420@84"],
    ["1600 px at 560", wd(1600, 560), "560@14"],
    ["1600 px, the most: 708 (sheet less 636 under 45%: 720)", wd(1600, 9999), "708@0"],
    ["1920 px, the most: 45% of the window, 864", wd(1920, 9999), "864@22"],
    ["the least: 260", wd(1440, 100), "260@84"],
    ["1372 px, the most: 480", wd(1372, 9999), "480@0"],
    ["1440 px where scrollbars always show (15 px): the most 533, still 580 px of text", `${panelState({ project: true, width: 1440, sbw: 15 }).max}`, "533"],
    ["nothing kept (or not a number): 300", `${panelState({ project: true, width: 1440, panel: NaN }).w}`, "300"],
    ["1280 px at 560: over, 45% of the window holds it to 560 (576)", st({ project: true, width: 1280, choice: true, panel: 560 }) + panelState({ project: true, width: 1280, panel: 560 }).w, "open+tab+over560"],
    ["900 px at 560: over, held to 405", `${panelState({ project: true, width: 900, panel: 560 }).w}`, "405"],
    ["500 px: never under 260", `${panelState({ project: true, width: 500, panel: 560 }).w}`, "260"],
    ["Esc with a menu open over the panel: the menu", escFor({ menu: true, over: true }), "menu"],
    ["then Esc: the panel", escFor({ menu: false, over: true }), "panel"],
    ["then Esc: the box (Stop while a reply runs)", escFor({ menu: false, over: false }), "box"],
  ];
  const bad = cases.filter(([, got, want]) => got !== want).map(([what, got, want]) => `${what}: ${got} (wanted ${want})`);
  if (bad.length) throw new Error(bad.join("\n"));
  console.log("panel ok");
}

/** A file a build or a test run writes, not one anyone edits (bytecode, caches, build output): change lists put such files
 * last and fold them, and @ completion leaves them out (review 16: a turn's card led with three __pycache__/*.pyc). */
export const generated = (path: string) =>
  /(^|\/)(__pycache__|node_modules|\.pytest_cache|\.mypy_cache|\.ruff_cache|\.next|\.nuxt|\.turbo|\.gradle|\.venv|venv|target|dist|build|coverage)\//.test(path)
  || /\.(pyc|pyo|class|o|obj|so|dylib|dll|exe|a|lib|wasm|map|tsbuildinfo)$/i.test(path) || /(^|\/)\.DS_Store$/.test(path);
