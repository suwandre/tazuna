// Models for single jobs: one that makes pictures, one that writes down a recording, one that finds by meaning. None of them
// can lead a conversation (they take no tools and answer no question), so they are not in the model picker; the model you talk
// to calls them, or you do (`/image`). Each is off until you pick one, and what is off adds nothing to a conversation.
import { createContext } from "react";
import { matchesWords, usd } from "./types";

export type JobId = "picture" | "video" | "music" | "voice" | "write" | "see" | "hear" | "watch" | "near" | "decide";
/** A model that can do a job: what one of `unit` costs there in dollars (0: free, null: its list does not say); `last`: what
 * one cost the last time, where no list says it; `edits`: whether it can also change what is there; `change`: what that costs,
 * where it is another price; `needs`: it only changes, and has to be given a picture; `says`: what to know before it is picked;
 * `off`: why it cannot be. */
export type JobModel = { id: string; name: string; via: string; price: number | null; unit: string; best?: boolean; about?: string; last?: number; edits?: boolean; change?: number | null; needs?: boolean; says?: string; off?: string; /** a voice's model that names no voices: it reads in its own */ unnamed?: boolean };
/** `trying`: the one a picture or a sound is being tried on before it is taken; `failed`: the last one that did not pass;
 * `blind`: how many of your models cannot do it and are not listed. */
export type Job = { id: JobId; pick: string | null; models: JobModel[]; trying?: string | null; failed?: { name: string; via?: string; why: string } | null; blind?: number };
/** `ask_from`: what it asks you before, in dollars (0: always, null: never). `kept`: the files made so far, and their folder. */
export type Jobs = { ask_from: number | null; list: Job[]; kept?: { files: number; bytes: number; dir: string } };

export const JobsCtx = createContext<Jobs | null>(null);
export const jobOf = (jobs: Jobs | null | undefined, id: JobId) => jobs?.list.find((j) => j.id === id);
export const modelOf = (job: Job | undefined) => job?.models.find((m) => m.id === job.pick);
/** Picked, and shown or played something first: it is taken only if it gets that right. */
export const tryingOf = (job: Job | undefined) => (job?.trying ? job.models.find((m) => m.id === job.trying) : undefined);
export const trySaid = (job: Job, m: JobModel) => (job.id === "hear" ? `Playing ${m.name} a test sound` : `Showing ${m.name} a test picture`);

/** The jobs whose models the box can ask by itself, in the model picker's order; what each is called, and what to write for it. */
export type MakeId = "picture" | "video" | "music" | "voice";
export const MAKES: MakeId[] = ["picture", "video", "music", "voice"];
export const JOB_NAME: Record<JobId, string> = { picture: "Pictures", video: "Video", music: "Music and sounds", voice: "Voices", write: "Speech to text", see: "What a picture shows", hear: "How something sounds", watch: "Screen recordings", near: "Search by meaning", decide: "Yes or no" };
export const WRITE_IT: Record<MakeId, string> = { picture: "Describe the picture", video: "Describe the video", music: "Describe the music or the sound", voice: "Write what is read aloud" };
/** A model picked at the box for making things: what is written there goes to it, until the one you talk to is picked again. */
export type Making = { job: MakeId; model: string };
/** What one costs, without its unit (the column over it has that). */
export const costSaid = (m: JobModel) => (m.price == null ? (m.last != null ? `~${usd(m.last)}` : m.about ?? "not listed") : m.price === 0 ? "free" : m.price < 0.001 ? "under $0.001" : usd(m.price));
export const unitOf = (job: Job) => { const u = job.models.find((m) => m.unit)?.unit; return mixed(job) ? "$" : u ? `$ ${u}` : "$ per M, in / out"; };
/** Not all of them are paid for by the same thing (a track here, a second there): then each row says it. */
export const mixed = (job: Job) => new Set(job.models.filter((m) => m.price).map((m) => m.unit)).size > 1;
/** What it costs cannot be said before: it is paid by the second, and how long it gets is the model's to say. */
export const bySecond = (m: JobModel) => m.unit === "a second";
/** A job's models as its picker lists them. Nothing typed: the one in use, those suggested, then each provider's, the cheapest
 * first (those with no price of that kind last). Typed: each provider's that match, by name, ID or provider ("free" too). */
export function groupsOf(job: Job, now: string | null, q = "", chip = "All"): [string, JobModel[]][] {
  const f = q.trim(), pool = job.models.filter((m) => (chip === "All" || (chip === "Free" ? m.price === 0 : `provider:${m.via}` === chip)) && matchesWords(f, `${m.name} ${m.id} ${m.via} ${m.says ?? ""} ${m.price === 0 ? "free" : ""}`));
  const cur = f ? undefined : pool.find((m) => m.id === now), best = f ? [] : pool.filter((m) => m.best && m !== cur), by = new Map<string, JobModel[]>();
  for (const m of pool) if (m !== cur && !best.includes(m)) by.set(m.via, [...(by.get(m.via) ?? []), m]);
  // (what cannot be picked stands below what can)
  const cost = (m: JobModel) => (m.off ? Infinity : m.price ?? Number.MAX_VALUE);
  // (a name typed in full comes first, and its provider: Enter takes the first row, and "Transcribe 2" is not "Transcribe 2 Nano")
  const typed = (m: JobModel) => (f && !m.off && m.name.toLowerCase() === f.toLowerCase() ? 0 : 1), first = (r: JobModel[]) => Math.min(...r.map(typed));
  return [...(cur ? [["Current", [cur]] as [string, JobModel[]]] : []), ...(best.length ? [["Suggested", best] as [string, JobModel[]]] : []), ...[...by].map(([v, r]) => [v, r.sort((a, b) => typed(a) - typed(b) || (cost(a) === cost(b) ? 0 : cost(a) - cost(b)))] as [string, JobModel[]]).sort(([, a], [, b]) => first(a) - first(b))];
}
/** The first `n` rows of them; a group that is cut says how many it has. */
export function firstOf(groups: [string, JobModel[]][], n: number): [string, JobModel[], number?][] {
  const out: [string, JobModel[], number?][] = [];
  for (const [t, r] of groups) { if (n <= 0) break; out.push([t, r.slice(0, n), r.length]); n -= r.length; }
  return out;
}

export type MadeKind = "picture" | "video" | "music" | "voice" | "written" | "watched";
export type MadeFile = { path: string; name?: string; note?: string; secs?: number; /** a voice, as its provider calls it */ voice?: string };
/** One round of it: the first, then one for each change asked for. */
export type Take = { said: string; files: MadeFile[]; cost: number; /** some of it was paid for without a word on how much */ unpriced?: boolean; /** the one it was changed from: which round, which of it */ from?: [number, number] | null };
export type Made = { kind: MadeKind; title: string; by: string; via?: string; state: "asks" | "making" | "done" | "stopped" | "failed"; why?: string;
  /** while it is made: since when (ms), about how long that takes, how many there will be and their shape (width over height) */
  began?: number; about?: number; want: number; shape?: number; takes: Take[];
  /** who made it, as the jobs' list has it; how many were on their way when it was stopped, and still may come */
  maker?: string; late?: number;
  /** asked for at the message box, not by the model you talk to */
  own?: boolean;
  /** where the agent means to put it, and what is there now: the file of `takes[at[0]].files[at[1]]` */
  put?: string; at?: [number, number] | null;
  /** the words a voice says; a recording's lines, each with when it begins and who speaks (`who` names them) */
  words?: string; /** (-1: it was not said when, or by whom) */ lines?: [at: number, who: number, text: string][]; who?: string[]; secs?: number; /** where its text was put in the project */ saved?: string; /** what it goes by: files' paths, a recording's own */ given?: string[]; /** how many parts a long one went in, where each counts its speakers anew */ parts?: number;
  /** a recording that was watched: of how many pictures these are */
  of?: number; tokens?: number };

/** The question before something dear: every part of it can be changed, and the price goes with it. */
export type MakeAsk = { id: string; kind: "video"; brief: string; model: string; secs: number; size: string;
  models: { id: string; name: string; via: string; /** dollars a second, by size */ price: Record<string, number>; secs: number[] }[] };
export const askPrice = (a: Pick<MakeAsk, "models" | "model" | "secs" | "size">) => (a.models.find((m) => m.id === a.model)?.price[a.size] ?? 0) * a.secs;

const plural = (n: number, one: string) => `${n} ${one}${n === 1 ? "" : "s"}`;
export const isMake = (name: string) => /^(mcp__\w+?__)?make$/.test(name);
export const costOf = (m: Made) => m.takes.reduce((n, t) => n + t.cost, 0);
/** What it cost in all, in words: "price not said" where nobody told, "$0.02 and more" where some did. */
export function paidSaid(m: Made): string {
  const cost = costOf(m), unsaid = m.takes.some((t) => t.unpriced);
  if (m.late) return cost ? `${usd(cost)} so far` : "";
  return unsaid ? (cost ? `${usd(cost)} and more` : "price not said") : cost ? usd(cost) : m.takes.some((t) => t.files.length) ? "free" : "nothing paid";
}
/** What one costs, as far as is known: by its list, else as the last time. */
export const eachOf = (m: JobModel | undefined) => m?.price ?? m?.last ?? null;
/** Why what is in the box cannot be made as it stands: `given`, how many files are attached. */
export const stuck = (id: MakeId, m: JobModel, given: number): string | null =>
  id !== "picture" && id !== "music" ? null : m.needs && !given ? "changes a picture you give it. Attach one, and write what should change." : given && m.edits === false ? `makes ${id === "picture" ? "pictures" : "music"} from words alone. Take the attachment off, or pick another model.` : null;
/** "about $0.006", as short as it can be said; "free" where it is. */
export const about = (p: number | null | undefined) => (p == null ? "" : p === 0 ? "free" : p < 0.001 ? "under $0.001" : `about ${usd(p)}`);
export const priceOf = (m: JobModel) => (m.price == null ? (m.last != null ? `${usd(m.last)} last time` : m.about ?? "Price not listed") : m.price === 0 ? "Free" : `${m.price < 0.001 ? "Under $0.001" : usd(m.price)} ${m.unit}`);

/** Its step in the reply's fold. */
export function madeSaid(m: Made): { verb: string; target: string; detail?: string } {
  const cost = costOf(m), detail = m.state === "asks" || !cost ? undefined : usd(cost);
  if (m.kind === "written") return { verb: "Wrote down", target: !m.lines?.length && (m.state === "failed" || m.state === "stopped") ? `nothing of ${m.title}` : m.title, detail };
  if (m.kind === "watched") return { verb: "Watched", target: m.title, detail };
  const came = m.takes.reduce((k, t) => k + t.files.length, 0), n = came || m.want;
  if (!came && (m.state === "failed" || m.state === "stopped")) return { verb: "Made", target: `no ${m.kind === "picture" ? "pictures" : m.kind === "voice" ? "voices" : m.kind}`, detail };
  return { verb: "Made", target: m.kind === "picture" ? plural(n, "picture") : m.kind === "video" ? "a video" : m.kind === "music" ? "music" : `${plural(n, "voice")}`, detail };
}
export const MADE_NOW: Record<string, string> = { Made: "Making", "Wrote down": "Writing down", Watched: "Watching" };
export const MADE_WAIT: Record<string, string> = { Made: "Make", "Wrote down": "Write down", Watched: "Watch" };

/** What the box asks a job for itself, without the model you talk to: "/image a paper fox". */
const DIRECT: Record<string, MakeId> = { image: "picture", video: "video", music: "music", speak: "voice" };
const ABOUT: [string, JobId, string][] = [["/image", "picture", "Make pictures, straight from the image model"], ["/video", "video", "Make a short video"], ["/music", "music", "Make music or a sound"], ["/speak", "voice", "Have a text read aloud, as a file"], ["/transcribe", "write", "Have a recording written down"]];
/** Those of the jobs there are. */
export const directAbout = (jobs: Jobs | null) => ABOUT.flatMap(([c, id, does]) => (jobOf(jobs, id) ? [[c, does] as [string, string]] : []));
/** "/transcribe call.m4a": what is to be written down ("" where it is what is attached). Null: it is no such command. */
export const noteOf = (text: string) => /^\/transcribe(?:\s+([\s\S]*))?$/.exec(text)?.slice(1).map((w) => (w ?? "").trim().replace(/^(["'])(.*)\1$/, "$2"))[0] ?? null;
export function directOf(text: string): { job: MakeId; words: string } | null {
  const m = /^\/(image|video|music|speak)(?:\s+([\s\S]*))?$/.exec(text);
  return m && (m[2] !== undefined || /\s$/.test(text)) ? { job: DIRECT[m[1]], words: (m[2] ?? "").trim() } : null;
}
export const SHAPES: [string, number][] = [["square", 1], ["wide", 16 / 9], ["tall", 9 / 16], ["4:3", 4 / 3]];

/** The voice last chosen of each model, so that the next line can be read by the same one. */
const VOICES = "tazuna-voices";
export type Voice = { id: string; name: string };
const voices = (): Record<string, Voice> => { try { return JSON.parse(localStorage.getItem(VOICES) ?? "{}") ?? {}; } catch { return {}; } };
export const lastVoice = (maker: string | undefined): Voice | undefined => (maker ? voices()[maker] : undefined);
export function keepVoice(maker: string | undefined, f: MadeFile | undefined) {
  if (!maker || !f?.voice) return;
  try { localStorage.setItem(VOICES, JSON.stringify({ ...voices(), [maker]: { id: f.voice, name: f.name ?? f.voice } })); } catch { /* the box offers no name then */ }
}

/** Who says a line, by the names a recording's speakers were given; nobody where there is one alone, or it was not said. */
export const saidBy = (w: number, who: string[]) => (w < 0 || who.length < 2 ? "" : who[w] || `Speaker ${w + 1}`);
export const textOf = (m: Made, who: string[]) => (m.lines ?? []).map(([, w, t]) => (saidBy(w, who) ? `${saidBy(w, who)}: ${t}` : t)).join("\n");
/** Whether it was said when each line begins: else it can be no subtitles, and no line can be played. */
export const timed = (m: Made) => !!m.lines?.length && m.lines.every((l) => l[0] >= 0);

/** The same as subtitles (SubRip): each line until the next begins, 7 seconds at most. */
export function srtOf(m: Made, who: string[]): string {
  const at = (s: number) => { const ms = Math.round(s * 1000), p = (n: number, k = 2) => String(n).padStart(k, "0"); return `${p(Math.floor(ms / 3600000))}:${p(Math.floor(ms / 60000) % 60)}:${p(Math.floor(ms / 1000) % 60)},${p(ms % 1000, 3)}`; }, lines = m.lines ?? [];
  return lines.map(([t, w, text], i) => `${i + 1}\n${at(t)} --> ${at(Math.max(t + 0.5, Math.min(t + 7, lines[i + 1]?.[0] ?? m.secs ?? t + 7)))}\n${who[w] ? `${who[w]}: ` : ""}${text}\n`).join("\n");
}

/** A check: `npx tsx -e 'import("./src/lib/making.ts").then(m => m.demo())'`. */
export function demo() {
  const is = (got: unknown, want: unknown, what: string) => { if (JSON.stringify(got) !== JSON.stringify(want)) throw new Error(`making, ${what}: ${JSON.stringify(got)}`); };
  const m: Made = { kind: "picture", title: "Logo", by: "A", state: "done", want: 4, takes: [{ said: "", files: [{ path: "a" }, { path: "b" }], cost: 0.02 }, { said: "x", files: [{ path: "c" }], cost: 0.005 }] };
  is(madeSaid(m), { verb: "Made", target: "3 pictures", detail: "$0.025" }, "its step");
  is(madeSaid({ ...m, takes: [], state: "making" }), { verb: "Made", target: "4 pictures" }, "while it is made");
  is([madeSaid({ ...m, takes: [], state: "failed" }), madeSaid({ ...m, state: "stopped" }).target], [{ verb: "Made", target: "no pictures" }, "3 pictures"], "when none came");
  is([textOf({ ...m, lines: [[0, -1, "Hi."], [-1, 0, "Yes."]] }, []), textOf({ ...m, lines: [[0, 0, "Hi."]] }, [""]), timed({ ...m, lines: [[0, 0, "Hi."], [-1, 0, "x"]] }), timed({ ...m, lines: [[0, 0, "Hi."]] }), timed(m)], ["Hi.\nYes.", "Hi.", false, true, false], "nobody named, and no times");
  is([madeSaid({ ...m, kind: "written", state: "failed", takes: [] }).target, madeSaid({ ...m, kind: "written", lines: [[0, 0, "x"]] }).target], ["nothing of Logo", "Logo"], "written down or not");
  const call: Made = { ...m, kind: "written", secs: 6.2, lines: [[0.3, 0, "Hi."], [4.5, 1, "Hello."]] };
  is(srtOf(call, ["Ana"]), "1\n00:00:00,300 --> 00:00:04,500\nAna: Hi.\n\n2\n00:00:04,500 --> 00:00:06,200\nHello.\n", "as subtitles");
  is([srtOf({ ...call, lines: [[3661.0004, 0, "Late."]] }, []).split("\n")[1], srtOf({ ...call, lines: [] }, [])], ["01:01:01,000 --> 01:01:01,500", ""], "an hour in, and none");
  is([directOf("/image a fox"), directOf("/image"), directOf("/image "), directOf("/images x"), directOf("see /image x")], [{ job: "picture", words: "a fox" }, null, { job: "picture", words: "" }, null, null], "from the box");
  is([about(0), about(0.0004), about(0.0059), about(null)], ["free", "under $0.001", "about $0.0059", ""], "prices");
  is(askPrice({ model: "b", secs: 5, size: "720p", models: [{ id: "b", name: "", via: "", secs: [5], price: { "720p": 0.08 } }] }), 0.4, "the question's price");
  is(textOf({ ...m, lines: [[0, 0, "Hi."], [2, 1, "Hello."]] }, ["Ana", ""]), "Ana: Hi.\nSpeaker 2: Hello.", "copied with its names");
  const x = (id: string, via: string, price: number | null, best?: boolean): JobModel => ({ id, name: id.toUpperCase(), via, price, unit: "a picture", best }), job: Job = { id: "picture", pick: "b", models: [x("a", "One", 0.02, true), x("b", "Two", 0.01), x("c", "One", null), x("d", "One", 0), x("e", "Two", 0.005)] };
  const ids = (...a: [string?, string?]) => groupsOf(job, "b", ...a).map(([t, r]) => `${t}: ${r.map((m) => m.id)}`);
  is(ids(), ["Current: b", "Suggested: a", "One: d,c", "Two: e"], "its list"); is([ids("two"), ids("free"), ids("", "Free"), ids("zz")], [["Two: e,b"], ["One: d"], ["One: d"], []], "searched");
  is([costSaid(job.models[0]), costSaid(job.models[2]), costSaid(job.models[3]), unitOf(job)], ["$0.02", "not listed", "free", "$ a picture"], "its prices");
  const tune: Job = { id: "music", pick: null, models: [{ ...x("a", "One", 0.04), unit: "a track" }, { ...x("b", "One", 0.0025), unit: "a second" }, { ...x("c", "One", null), unit: "a track" }] };
  is([unitOf(tune), mixed(tune), mixed(job), mixed({ ...tune, models: [tune.models[0], tune.models[2]] }), bySecond(tune.models[1]), bySecond(tune.models[0])], ["$", true, false, false, true, false], "paid by different things");
  const fix = { ...x("f", "One", 0.001), needs: true, edits: true }, batch = { ...x("g", "One", 0.001), off: "later" };
  is([stuck("picture", fix, 0)?.slice(0, 7), stuck("picture", fix, 1), stuck("picture", { ...fix, needs: false, edits: false }, 1)?.slice(0, 5), stuck("voice", { ...fix, edits: false }, 1), stuck("music", { ...fix, needs: false }, 1)], ["changes", null, "makes", null, null], "what it has to be given");
  is(groupsOf({ ...job, models: [batch, x("h", "One", null), fix] }, null).map(([, r]) => r.map((m) => m.id).join()), ["f,h,g"], "one that cannot be picked comes last");
  const near: Job = { ...job, models: [{ ...x("n", "One", 0.001), name: "Say 2 Nano" }, { ...x("s", "One", 0.01), name: "Say 2" }, { ...x("t", "Two", 0.02), name: "Say 2 Pro" }] };
  is([groupsOf(near, null, "say 2"), groupsOf(near, null, "Say 2 pro"), groupsOf(near, null, "say")].map((g) => g.map(([, r]) => r.map((m) => m.id).join())), [["s,n", "t"], ["t"], ["n,s", "t"]], "a name typed in full comes first");
  const seen = { ...job.models[2], last: 0.04 }; is([costSaid(seen), priceOf(seen), priceOf(job.models[2]), eachOf(seen), eachOf(job.models[2]), eachOf(job.models[3]), eachOf(undefined)], ["~$0.04", "$0.04 last time", "Price not listed", 0.04, null, 0, null], "one without a price in its list");
  const paid = (...t: [number, boolean?][]) => paidSaid({ ...m, takes: t.map(([cost, unpriced]) => ({ said: "", files: [{ path: "a" }], cost, unpriced })) });
  is([paid([0.02], [0.005]), paid([0, true]), paid([0.02], [0, true]), paid([0]), paidSaid({ ...m, takes: [] }), paidSaid({ ...m, late: 2 }), paidSaid({ ...m, takes: [], late: 2 })], ["$0.025", "price not said", "$0.02 and more", "free", "nothing paid", "$0.025 so far", ""], "what it cost");
  is([directAbout(null).length, directAbout({ ask_from: 0, list: [job] })], [0, [["/image", "Make pictures, straight from the image model"]]], "the commands there are");
  is([noteOf("/transcribe my call.m4a "), noteOf("/transcribe \"a b.wav\""), noteOf("/transcribe"), noteOf("/transcribe "), noteOf("/transcribed x"), noteOf("write /transcribe x"), noteOf("")], ["my call.m4a", "a b.wav", "", "", null, null, null], "what is written down");
  const two: [string, JobModel[]][] = [["A", [job.models[0], job.models[0], job.models[0]]], ["B", [job.models[0]]]]; is([firstOf(two, 2), firstOf(two, 4), firstOf(two, 3)].map((g) => g.map(([t, r, n]) => [t, r.length, n])), [[["A", 2, 3]], [["A", 3, 3], ["B", 1, 1]], [["A", 3, 3]]], "the first rows of a long list, and how many there are");
  console.log("making ok");
}
