import { Check, LoaderCircle, Search, TriangleAlert, X } from "lucide-react";
import { useEffect, useId, useMemo, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { useDialog } from "../lib/dialog";
import { core, type ModelChoice, type Seller, type SellerCosts, type SellerFacts } from "../lib/tazuna";
import { accentButton, dialogShell, quietButton, Segmented } from "./Controls";

// An Antseed model's sellers, compared (a window of its own since 0.31.0: a menu had no room for what one chooses by). A
// line a seller, each column an order, and at the foot the chosen one in sentences.

type Fact = SellerFacts["sellers"][string];
/** One seller with all that is known of it; `known`: what has been told so far. */
type Row = { s: Seller; f?: Fact; w?: SellerCosts["waits"][string]; known: { told: boolean; speeds: boolean; live: boolean; more: boolean; now: number } };
type Group = "price" | "speed" | "calls";
type Column = {
  id: string; group: Group | null; name: string; /** what its number means */ means: string;
  /** what it sorts by, least first; nothing known: last */ key: (r: Row) => number | null | undefined;
  show: (r: Row) => ReactNode; /** how wide its bar is while it is on its way */ due?: (r: Row) => number | false;
};

const usd = (x: number) => `$${x.toLocaleString("en-US", { maximumSignificantDigits: 3, maximumFractionDigits: 20, useGrouping: false })}`;
const share = (x: number) => `${Math.round(x * 100)}%`, num = (x: number) => x.toLocaleString("en-US");
const price = (x: number | null | undefined) => (x === 0 ? "free" : x == null ? "—" : usd(x));
const minus = (x: number | null | undefined) => (x == null ? null : -x);
const ago = (secs: number) => { const m = Math.max(0, Math.floor(secs / 60)); return m < 1 ? "just now" : m < 60 ? `${m} min` : m < 2880 ? `${Math.floor(m / 60)} h` : `${Math.floor(m / 1440)} days`; };
const agoSaid = (secs: number) => { const t = ago(secs); return t === "just now" ? t : `${t} ago`; };
const DAY = 86_400_000;
/** The time a free limit is for: "a day", "in 30 days", "in 5 h". */
const per = (ms: number) => (ms === DAY ? "a day" : ms % DAY === 0 ? `in ${ms / DAY} days` : `in ${Math.max(1, Math.round(ms / 3_600_000))} h`);
const firstMs = (r: Row) => r.w?.first_ms ?? r.s.first_token_ms;
/** Tokens a second over the whole call: the user's own calls there, else worked out from the seller's report. */
const speed = (r: Row) => r.w?.whole?.tps ?? r.f?.speed?.tps, per_s = (x: number) => num(x < 10 ? Math.max(0.1, Math.round(x * 10) / 10) : Math.round(x));
const calls = (r: Row, k: "h1" | "h24") => (r.known.live ? r.f?.live?.[k] ?? 0 : null);
const trust = (r: Row) => r.f?.trust?.score ?? r.s.trust;
const rateDue = (r: Row) => !r.known.told && (!r.f || !!r.f.pending), liveDue = (r: Row) => !r.known.told && !r.known.live;

const COLUMNS: Column[] = [
  { id: "call", group: null, name: "Agent call", means: "What an agent’s call really costs per million input tokens: this seller’s prices at its own cache rate. The number to go by. ~ is an estimate: too few calls to know its cache rate, so the other sellers’ usual one counts.",
    key: (r) => (rateDue(r) ? null : r.f?.per_m), show: (r) => (r.f?.per_m ? `${r.f.guess ? "~" : ""}${usd(r.f.per_m)}` : price(r.f?.per_m)), due: (r) => rateDue(r) && 48 },
  { id: "input", group: "price", name: "Input", means: "List price per million new input tokens. In an agent’s call only a small part of the input is new.", key: (r) => r.s.prices?.[0], show: (r) => price(r.s.prices?.[0]) },
  { id: "read", group: "price", name: "Cached", means: "List price per million input tokens the seller still has in its cache. In an agent’s call that is nearly all of the input.", key: (r) => r.s.prices?.[1], show: (r) => price(r.s.prices?.[1]) },
  { id: "output", group: "price", name: "Output", means: "List price per million tokens the model writes. An agent’s call writes little: a few hundred tokens for 100,000 read.", key: (r) => r.s.prices?.[2], show: (r) => price(r.s.prices?.[2]) },
  { id: "rate", group: "price", name: "Cache rate", means: "Share of the input this seller read from its cache, for all its buyers in the last 7 days. The higher, the more you pay the cached price. — is too few calls to tell.",
    key: (r) => minus(r.f?.cached), show: (r) => (r.f?.cached == null ? "—" : share(r.f.cached)), due: (r) => rateDue(r) && 26 },
  { id: "ttft", group: "speed", name: "TTFT", means: "Time to first token: how long until the answer begins, in the middle of its latest calls. Your gateway’s own measurement where it has one, else what the seller reports. — is neither.",
    key: firstMs, show: (r) => { const t = firstMs(r); return t == null ? "—" : `${(t / 1000).toFixed(1)} s`; }, due: (r) => !r.known.speeds && firstMs(r) == null && 26 },
  { id: "tps", group: "speed", name: "Tokens/s", means: "Tokens a second over the whole call, the wait for the first one included: what you really get. From your own calls of 150 tokens and more where there are 5 in the last 7 days, else ~, worked out from the seller’s report and how long its answers are. Antseed’s own figure leaves out the wait, so a seller that holds its answer back and sends it in one go shows thousands.",
    key: (r) => minus(speed(r)), show: (r) => { const t = speed(r); return t == null ? "—" : `${r.w?.whole ? "" : "~"}${per_s(t)}`; }, due: (r) => !r.w?.whole && (!r.known.speeds || (liveDue(r) && !r.f?.copied)) && 26 },
  { id: "success", group: "speed", name: "Success", means: "Share of its calls that worked in the last hour, by the seller’s own report. — is no report.", key: (r) => minus(r.s.success), show: (r) => (r.s.success == null ? "—" : share(r.s.success)) },
  { id: "trust", group: "speed", name: "Trust", means: "Antseed’s score from 0 to 100: ANTS staked on the seller (up to 70 points), its paid use last week (30), a proven identity (20) and a free model (5), more or less by how its models did in checks.", key: (r) => minus(trust(r)), show: (r) => trust(r) ?? "—" },
  { id: "h1", group: "calls", name: "1 h", means: "Calls of this model that all its buyers made in the last hour, as settled on Antseed’s chain. Sellers settle in batches, so the newest calls may still be missing.",
    key: (r) => minus(calls(r, "h1")), show: (r) => { const n = calls(r, "h1"); return n == null ? "—" : num(n); }, due: (r) => liveDue(r) && 22 },
  { id: "h24", group: "calls", name: "24 h", means: "Calls of this model that all its buyers made in the last 24 hours, as settled on Antseed’s chain.",
    key: (r) => minus(calls(r, "h24")), show: (r) => { const n = calls(r, "h24"); return n == null ? "—" : `${num(n)}${n && r.known.more ? "+" : ""}`; }, due: (r) => liveDue(r) && 32 },
  { id: "last", group: "calls", name: "Last served", means: "When its latest calls of this model were settled on Antseed’s chain; the calls themselves were a little earlier. — is none in the last 24 hours.",
    key: (r) => (r.f?.live?.last ? r.known.now - r.f.live.last : null), show: (r) => (r.f?.live?.last ? ago(r.known.now - r.f.live.last) : "—"), due: (r) => liveDue(r) && 36 },
  { id: "free", group: "calls", name: "Free/day", means: "Calls the seller gives away a day (* another time). “Stakers” gives them only to who stakes ANTS on it. Choose a seller to see its limits and what a stake adds.",
    key: (r) => { const f = r.f?.free; return f ? (f.calls ? -(f.calls * DAY) / f.ms : -0.001) : r.s.prices?.[0] === 0 && r.s.prices[2] === 0 ? -1e12 : null; },
    show: (r) => { const f = r.f?.free; return f ? (f.calls ? (f.ms === DAY ? num(f.calls) : <span title={`${num(f.calls)} ${per(f.ms)}`}>{num(f.calls)}*</span>) : "Stakers") : r.s.prices?.[0] === 0 && r.s.prices[2] === 0 ? "all" : "—"; } },
];
const GROUPS: [Group, string, string][] = [["price", "Price", "$ per million tokens"], ["speed", "Speed and trust", "Speed and trust"], ["calls", "Calls", "Calls"]];

/* The window's own width decides (a larger text size makes it smaller too): from 1100 px every column; under that one group of
   them at a time, beside the agent call; under 600 a seller is a card: its name and the number sorted by, the rest below. */
const dotOnly = "@max-[720px]:@min-[600px]:sr-only", cardOff = "@max-[600px]:hidden", cardOnly = "@min-[600px]:hidden", wideOff = "@min-[1100px]:hidden", wideOnly = "@max-[1100px]:hidden";
const grid = "grid items-center gap-x-2.5 grid-cols-[14px_minmax(0,1fr)_104px_68px_62px_66px_60px_58px_44px_50px_46px_32px_40px_54px_62px_52px] @max-[1100px]:grid-cols-[14px_minmax(0,1fr)_104px_repeat(5,66px)] @max-[720px]:grid-cols-[14px_minmax(0,1fr)_10px_repeat(5,60px)] @max-[600px]:grid-cols-[14px_minmax(0,1fr)_auto]";

/** In the place of a number that is on its way. */
const Bone = ({ w }: { w: number }) => <span role="img" aria-label="loading" className="tz-bone" style={{ width: w }} />;

/** Antseed's sticker: auditors asked the seller and found the model it names, or another, or only a wrong count of tokens. */
const CHECKS = { same: ["Verified model", "text-ok"], diff: ["Different model", "text-warn"], tokens: ["Token count off", "text-warn"] } as const;
const ModelCheck = ({ found }: { found: keyof typeof CHECKS }) => (
  <span className={`flex items-center gap-1.5 whitespace-nowrap ${CHECKS[found][1]}`}>
    {found === "same" ? <span className="mx-[2px] h-1.5 w-1.5 flex-none rounded-full bg-current" /> : <TriangleAlert size={10} strokeWidth={2} className="flex-none" aria-hidden="true" />}
    <span className={dotOnly}>{CHECKS[found][0]}</span></span>
);

/** What the auditors found, in a sentence. */
function auditSaid(f: Fact | undefined, audited: boolean | null | undefined): string {
  const a = f?.audit, on = a?.at ? `, checked ${new Date(a.at * 1000).toLocaleDateString("en-US", { month: "short", day: "numeric" })}` : "";
  const test = a?.asked != null ? `: ${a.wrong} of ${a.asked} test answers wrong, the real model gets up to ${a.usual}` : "";
  if (f?.check === "same") return `Verified${test}${on}.`;
  if (f?.check === "diff") return `Very likely another model than it names${test}${on}.`;
  if (f?.check === "tokens") return `Answers like the model it names, but counts input tokens differently${on}. You pay by that count.`;
  if (audited === false) return "Antseed’s auditors don’t check this model yet.";
  return a?.state === "expired" ? "Its last check has expired." : a?.state === "undetermined" ? "Checked, but too few usable answers to tell."
    : a?.state === "unconfirmed" ? "Checked, but not confirmed by enough auditors." : audited ? "No check of this seller yet." : "Not known.";
}

/** How its other models did, where nobody checks this one: [right, checked]. */
const record = (f: Fact | undefined): [number, number] | null => { const { right = 0, wrong = 0 } = f?.trust ?? {}, all = (right ?? 0) + (wrong ?? 0); return all ? [right ?? 0, all] : null; };
const recordSaid = (f: Fact | undefined) => { const [right, all] = record(f) ?? [0, 0]; return !all ? "" : right === all ? (all === 1 ? "The one model of its that was checked is what it says." : `All ${all} of its checked models are what they say.`) : right ? `Of its ${all} checked models ${right} ${right === 1 ? "is" : "are"} what ${right === 1 ? "it says" : "they say"}, ${all - right} ${all - right === 1 ? "is" : "are"} not.` : all === 1 ? "The one model of its that was checked is another than it says." : `None of its ${all} checked models is what it says.`; };

/** What the trust score is made of; a part that is not there is not named. */
function trustSaid(r: Row): string {
  const t = r.f?.trust, all = trust(r);
  if (t?.wash) return "Trust 0: Antseed caught it buying from itself.";
  if (all == null) return "";
  const parts = t && [t.stake && `${t.stake} for staked ANTS`, t.use && `${t.use} for paid use last week`, t.identity && `${t.identity} for a proven ${t.kind === "domain" ? "website" : t.kind === "github" ? "GitHub account" : "identity"}`, t.free && `${t.free} for a free model`,
    t.checks && (t.checks > 0 ? `${t.checks} for passed checks` : `${-t.checks} less for failed checks`)].filter(Boolean);
  return `Trust ${all} of 100${parts?.length ? `: ${parts.join(", ")}` : ""}.${t?.score != null && r.s.trust != null && Math.abs(t.score - r.s.trust) > 2 ? ` Your gateway counts ${r.s.trust}.` : ""}`;
}

/** One seller in sentences: what its numbers are made of. */
function SellerSaid({ r, score, audited }: { r: Row; score?: number; audited?: boolean | null }) {
  const { s, f, w, known } = r, [input, read, out] = s.prices ?? [null, null, null], free = f?.free, live = f?.live, sent = (...x: (string | number | false | null | undefined)[]) => x.filter(Boolean).join(" ");
  const first = firstMs(r), whole = w?.whole, about = f?.speed, now = known.now, own = w?.own;
  const part = (name: string, said: ReactNode) => said && <div className="min-w-0"><dt className="font-medium text-ink">{name}</dt><dd className="text-muted">{said}</dd></div>;
  return <dl className="grid grid-cols-[repeat(auto-fit,minmax(188px,1fr))] gap-x-5 gap-y-2">
    {part("Model", sent(audited == null && !known.told ? "Asking whether it was checked…" : auditSaid(f, audited), known.told && recordSaid(f), s.context_window != null && `${num(s.context_window)} tokens of context.`))}
    {part("Price", rateDue(r) ? "Asking for its cache rate…" : f?.per_m == null || input == null ? "" : f.per_m === 0 ? "Free." : `${f.guess ? "~" : ""}${usd(f.per_m)} per M of input in an agent’s call, ${f.cached != null ? `${share(f.cached)} of it cached (${num(f.calls!)} calls in ${f.days === 1 ? "24 hours" : "7 days"})` : "if as much is cached as at other sellers (too few calls to tell)"}: ${read != null ? `${usd(read)} cached, ${usd(input)} new` : `${usd(input)}, cached or not`}, ${usd(out!)} output.`)}
    {part("Speed", sent(first != null && `${(first / 1000).toFixed(1)} s to the first token.`, whole ? `${per_s(whole.tps)} tokens a second over the whole call, in your ${num(whole.calls)} longer calls of the last 7 days.` : about && known.speeds && `About ${per_s(about.tps)} tokens a second over the whole call.`,
      about && about.claims > 1.5 * (whole?.tps ?? about.tps) && known.speeds && `It claims ${num(about.claims)}, which leaves out the wait.`, f?.copied && `It reports the very same figures for ${f.copied} models, so nobody measured them: they are left out here.`,
      first == null && !whole && !about && !f?.copied && (known.speeds ? "Nobody has measured it yet." : "Asking your gateway…"),
      first != null && "The first call takes about 5 s more, to open a payment channel.",
      s.success != null && `${share(s.success)}${f?.reported ? ` of ${num(f.reported)}` : ""} calls worked in the last hour, it reports.`, own?.worked && (!own.failed || own.worked > own.failed) && `It last answered your gateway ${agoSaid(now - own.worked / 1000)}.`, own?.failed && (!own.worked || own.failed > own.worked) && `It failed your gateway ${agoSaid(now - own.failed / 1000)}.`,
      s.health && s.health !== "healthy" && `Antseed says it is ${s.health}.`, score != null && w?.price != null && w.success && `Antseed’s $/answer: ${usd(Number(score.toFixed(4)))}, which mostly rates speed.`))}
    {part("Use and trust", liveDue(r) ? "Asking how much it is used…" : sent(known.live && (live?.h24 ? `${num(live.h24)}${known.more ? "+" : ""} call${live.h24 === 1 ? "" : "s"} in 24 hours, ${num(live.h1)} in the last one${live.free ? `, ${live.free === live.h24 ? "all" : num(live.free)} free` : ""}.` : "No calls of this model in 24 hours."),
      live?.buyers && `${num(live.buyers)} buyer${live.buyers === 1 ? "" : "s"} for all its models${live.since ? ` since ${new Date(live.since * 1000).toLocaleDateString("en-US", { month: "short", year: "numeric" })}` : ""}.`, trustSaid(r)))}
    {part("Free calls", free ? <>
      {free.stakers ? "Only for who stakes ANTS on it" : `${num(free.calls!)} ${per(free.ms)} for you${free.each && free.ip && free.ip !== free.each ? `, ${num(free.ip)} for all who share your internet address` : ""}`}{input === 0 && out === 0 ? "." : free.stakers ? "; others pay." : ", then you pay."}
      {free.tiers.length > 0 && <><span className="mt-0.5 block">{free.stakers ? "ANTS staked for a year" : "More with ANTS staked on it for a year"}{free.ms === DAY ? ", calls a day" : `, calls ${per(free.ms)}`}:</span>
        <span className="grid w-max grid-cols-[auto_auto] gap-x-3 tabular-nums">{free.tiers.map(([ants, n]) => <span key={ants} className="contents"><span className="text-right">{num(ants)} ANTS</span><span className="text-ink-2">{n == null ? "no limit" : num(n)}</span></span>)}</span>
        <span className="block text-faint">Half as many if locked for two years. A stake counts for less as its lock runs down.</span></>}</>
      : input === 0 && out === 0 ? "Every call is free; it names no limit." : known.told || f ? "None." : "")}
  </dl>;
}

/** The window. `pick`: the id that pins the chosen seller, or the model's own for any. */
export function Sellers({ current, onPick, onClose }: { current: ModelChoice; onPick: (model: string) => void; onClose: () => void }) {
  const dialog = useDialog(), said = useId(), close = useRef(onClose); close.current = onClose;
  const [costs, setCosts] = useState<SellerCosts | null>(), [facts, setFacts] = useState<SellerFacts | null>(null), [told, setTold] = useState(false), [why, setWhy] = useState<string | undefined>(), [asked, ask] = useState(0);
  const [by, sort] = useState("call"), [group, setGroup] = useState<Group>("price"), [q, setQ] = useState(""), [only, setOnly] = useState<string[]>([]), [turn, setTurn] = useState(0);
  // the seller in words at the foot ("": any), and the column pointed at, whose meaning stands there meanwhile
  const mine = current.seller_model ?? "", [look, setLook] = useState(mine), [head, setHead] = useState<string | null>(null);
  const list = useRef<HTMLDivElement>(null), held = useRef(false), late = useRef(false), was = useRef<string | null>(null);
  // what arrives sorts the list again: once when most of it is there, then not under a pointer or the keyboard, where it
  // would move what one reads (it cannot take a wrong seller: that needs two clicks on the same one). A seller already
  // looked at stays in sight. The window may open under a resting mouse: only one that moves holds the list
  const settled = useRef(false), spot = useRef("");
  const again = (now = false) => {
    late.current = held.current && !now;
    if (late.current) return;
    setTurn((n) => n + 1);
    if (was.current != null) requestAnimationFrame(() => list.current?.querySelector(".bg-selected")?.scrollIntoView({ block: "nearest" }));
  };
  const hold = (on: boolean) => { held.current = on; if (!on && late.current) again(); };
  const moved = (e: React.PointerEvent) => { const at = `${e.screenX},${e.screenY}`, was = spot.current; spot.current = at; if (was && was !== at) hold(true); };
  useEffect(() => {
    let here = true;
    setTold(false); setWhy(undefined); setCosts((c) => c ?? undefined);
    core.sellerCosts(current.model, current.url ?? "").then((got) => { if (here) { setCosts(got); again(); } });
    const stop = core.sellerFacts(current.model, current.url ?? "", (got, done, error) => { if (here) { if (got) setFacts(got); setTold(done); setWhy(error); if (got?.live != null && !settled.current) { settled.current = true; again(true); } else if (done) again(); } }); // (one by one they fill in where they stand)
    return () => { here = false; stop(); };
  }, [current.model, current.url, asked]);
  useEffect(() => {
    const esc = (e: KeyboardEvent) => { if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); close.current(); } };
    window.addEventListener("keydown", esc, true);
    return () => window.removeEventListener("keydown", esc, true);
  }, []);
  // (the time the numbers were told: "3 min" does not tick while one compares)
  const now = useMemo(() => Date.now() / 1000, [facts, costs]);
  const known: Row["known"] = { told, speeds: costs !== undefined, live: facts?.live != null, more: !!facts?.more, now };
  const row = (s: Seller): Row => ({ s, f: facts?.sellers[s.model], w: costs?.waits[s.model], known });
  const column = COLUMNS.find((c) => c.id === by)!, sellers = current.sellers ?? [];
  // the unrounded numbers; ties and sellers nothing is known of keep the core's order, the latter last
  const order = useMemo(() => sellers.map((s) => [s, column.key(row(s)) ?? Infinity] as const).sort(([, a], [, b]) => (a === b ? 0 : a - b)).map(([s]) => s), [by, turn, current.sellers]);
  const FILTERS: [string, string, (r: Row) => boolean][] = [["same", "Verified", (r) => r.f?.check === "same"], ["free", "Free calls", (r) => !!r.f?.free || (r.s.prices?.[0] === 0 && r.s.prices[2] === 0)], ["used", "Used today", (r) => !!r.f?.live?.h24]];
  const fits = (r: Row) => (!q.trim() || r.s.name.toLowerCase().includes(q.trim().toLowerCase())) && FILTERS.every(([id, , ok]) => !only.includes(id) || ok(r));
  const rows = order.map(row).filter(fits), chosen = sellers.find((s) => s.model === look), means = COLUMNS.find((c) => c.id === head);
  const use = (model: string) => onPick(model || current.model);
  // the first click tells of a seller, the second takes it: a look at its numbers must not cost a conversation its cache.
  // By the keyboard the arrows tell, and Enter takes.
  const press = (id: string) => ({
    onPointerDown: () => { was.current = look; }, onFocus: () => { setLook(id); setHead(null); },
    onClick: (e: React.MouseEvent<HTMLElement>) => { if (e.detail === 0) { if (id === mine) onClose(); else use(id); } else if (was.current === id && id !== mine) use(id); else { setLook(id); was.current = id; e.currentTarget.focus(); e.currentTarget.scrollIntoView({ block: "nearest" }); } },
  });
  const keys = (e: React.KeyboardEvent) => {
    const step = { ArrowDown: 1, ArrowUp: -1, Home: -1e6, End: 1e6 }[e.key], from = e.target as HTMLElement;
    if (step == null || (from.role === "radio" && !from.dataset.seller) || (from.tagName === "INPUT" && Math.abs(step) > 1)) return;
    const all = [...(list.current?.querySelectorAll<HTMLElement>("[data-seller]") ?? [])], at = all.indexOf(from);
    e.preventDefault();
    all[Math.min(all.length - 1, Math.max(0, at < 0 ? 0 : at + step))]?.focus();
  };
  const cell = (c: Column) => (c.group && c.group !== group ? wideOnly : ""), [have, all] = facts?.rates ?? [0, 0];
  const missing = !told ? "" : why ?? (!facts ? "No answer about these sellers." : facts.gone ? `Antseed’s explorer didn’t answer${facts.live == null ? "" : ": the numbers are from earlier"}.` : facts.live == null ? "Antseed’s explorer didn’t say how much each is used." : "");
  const radio = (id: string, name: string) => ({ "data-seller": true, role: "radio", "aria-checked": id === mine, "aria-describedby": said, "aria-label": name });
  const line = (on: boolean) => `mx-[5px] w-[calc(100%-10px)] rounded-md px-[9px] py-[5px] text-left text-[12px] tabular-nums hover:bg-hover ${on ? "bg-selected" : ""}`;
  return createPortal(
    <div onMouseDown={onClose} className="tz-fade fixed inset-0 z-30 grid place-items-center bg-scrim">
      <div ref={dialog} role="dialog" aria-modal="true" aria-label="Sellers" tabIndex={-1} onMouseDown={(e) => e.stopPropagation()} onKeyDown={keys}
        className={`${dialogShell(1200)} @container h-[780px] text-[13px] max-[700px]:max-h-[calc(100dvh-1rem)] max-[700px]:max-w-[calc(100vw-1rem)]`}>
        <div className="flex flex-none items-center gap-3 border-b border-line-soft py-2.5 pl-4 pr-3">
          <h2 className="min-w-0 flex-1 truncate font-medium text-ink">Sellers of {current.label || current.model}<span className="ml-2 font-normal text-faint">{sellers.length} on Antseed</span></h2>
          <button tabIndex={0} onClick={onClose} title="Close (Esc)" aria-label="Close" className="grid size-6 flex-none place-items-center rounded text-muted hover:bg-hover"><X size={15} strokeWidth={1.5} /></button>
        </div>
        <div className="flex flex-none flex-wrap items-center gap-x-2 gap-y-1.5 px-4 pb-1.5 pt-2.5">
          <label className="flex h-[26px] w-[190px] items-center gap-1.5 rounded-md border border-line-strong bg-card px-2 text-muted focus-within:border-accent">
            <Search size={13} strokeWidth={1.5} className="flex-none" aria-hidden="true" />
            <input value={q} onChange={(e) => setQ(e.target.value)} autoFocus={!matchMedia("(hover: none)").matches} aria-label="Search sellers" placeholder="Search sellers" spellCheck={false} className="min-w-0 flex-1 bg-transparent text-[12.5px] text-ink outline-none placeholder:text-faint" />
          </label>
          {FILTERS.filter(([id]) => id !== "same" || facts?.audited !== false).map(([id, name]) => { const on = only.includes(id); return (
            <button key={id} tabIndex={0} aria-pressed={on} onClick={() => setOnly(on ? only.filter((x) => x !== id) : [...only, id])} className={`h-[26px] rounded-md border px-2 text-[12px] ${on ? "border-accent bg-selected text-ink" : "border-line-strong text-muted hover:bg-hover"}`}>{name}</button>); })}
          <span className={wideOff}><Segmented label="Columns" value={group} options={GROUPS.map(([id, name]) => [id, name] as const)} onChange={(g) => setGroup(g)} /></span>
          <span role="status" className="ml-auto flex min-h-[26px] items-center gap-1.5 text-[11.5px] text-faint">
            {!told ? <><LoaderCircle size={11} strokeWidth={2} className="flex-none animate-spin text-live" aria-hidden="true" />{have ? `Reading cache rates: ${have} of ${all} sellers` : "Reading model checks, calls and cache rates…"}</>
              : missing ? <><TriangleAlert size={11} strokeWidth={2} className="flex-none text-warn" aria-hidden="true" /><span className="text-muted">{missing}</span><button tabIndex={0} onClick={() => ask((n) => n + 1)} className={`${quietButton} !py-0 !text-[11.5px]`}>Try again</button></> : ""}
          </span>
        </div>
        <div role="group" aria-label="Sort sellers" onPointerLeave={() => setHead(null)} className={`${grid} flex-none px-[14px] pb-1 pt-1 text-[11.5px] text-muted @max-[600px]:flex @max-[600px]:flex-wrap @max-[600px]:gap-x-3 @max-[600px]:gap-y-0.5`}>
          <span className={`${wideOnly} col-span-3`} />{GROUPS.map(([id, , title]) => <span key={id} className={`${wideOnly} ${id === "price" ? "col-span-5" : "col-span-4"} border-b border-line-soft pb-0.5 text-center text-[11px] text-faint`}>{title}</span>)}
          <span className={cardOff} /><span className={cardOff}>Seller</span><span className={cardOff}><span className={dotOnly} title={facts?.audited === false ? "Nobody checks this model yet. This is how the seller’s other models did: how many are what they say" : undefined}>{facts?.audited === false ? "Other models" : "Model"}</span></span><span className={cardOnly}>Sort by</span>
          {COLUMNS.map((c) => <button key={c.id} tabIndex={0} aria-pressed={by === c.id} aria-describedby={said} disabled={c.id !== "call" && !sellers.some((s) => c.key(row(s)) != null)} onPointerEnter={() => setHead(c.id)} onFocus={() => setHead(c.id)} onBlur={() => setHead(null)}
            onClick={() => { sort(c.id); list.current?.scrollTo(0, 0); }}
            className={`-mx-1 justify-self-end whitespace-nowrap rounded-md px-1 py-0.5 disabled:text-faint ${cell(c)} ${by === c.id ? "bg-field font-medium text-ink" : "enabled:hover:bg-hover"}`}>{c.name}</button>)}
        </div>
        <div role="progressbar" aria-label="Cache rates" aria-hidden={told} aria-valuemin={0} aria-valuemax={all || undefined} aria-valuenow={all ? have : undefined} className={`mx-4 h-[2px] flex-none overflow-hidden rounded transition-opacity duration-300 ${told ? "opacity-0" : "bg-line"}`}>
          {have ? <i className="block h-full rounded bg-live transition-[width] duration-300" style={{ width: `${(100 * have) / all}%` }} /> : !told && <i className="tz-loading block h-full" />}
        </div>
        <div ref={list} role="radiogroup" aria-label="Seller" onPointerMove={moved} onPointerLeave={() => { spot.current = ""; hold(false); }} onFocus={() => hold(true)} onBlur={() => hold(false)} className="min-h-[96px] flex-1 overflow-y-auto py-[3px]">
          {!q.trim() && !only.length && <button {...radio("", "Any seller")} tabIndex={look ? -1 : 0} {...press("")} className={`grid grid-cols-[14px_minmax(0,1fr)] items-center gap-x-2.5 ${line(look === "")}`}>
            <span className="text-accent">{!mine && <Check size={14} strokeWidth={1.75} />}</span>
            <span className="truncate text-[13px] text-ink">Any seller<span className="ml-2 text-[12px] text-faint">your gateway picks one a call, billed at that seller’s price</span></span>
          </button>}
          {rows.map((r) => {
            const { s, f } = r, call = f?.per_m, t = firstMs(r), done = record(f);
            // (a card's second line: what fits beside the sticker at 320 px)
            const few = [by !== "call" && call != null && `agent call ${COLUMNS[0].show(r)}`, by === "call" && f?.cached != null && `${share(f.cached)} cached`, by === "call" && t != null && `TTFT ${(t / 1000).toFixed(1)} s`].filter(Boolean).join(", ");
            return <button key={s.model} {...radio(s.model, s.name)} tabIndex={look === s.model ? 0 : -1} {...press(s.model)} className={`${grid} ${line(look === s.model)}`}>
              <span className="text-accent">{s.model === mine && <Check size={14} strokeWidth={1.75} />}</span>
              <span data-name title={s.name} className="truncate text-[13px] text-ink">{s.name}</span>
              <span className="text-[11.5px] @max-[600px]:col-span-2 @max-[600px]:col-start-2 @max-[600px]:row-start-2 @max-[600px]:flex @max-[600px]:flex-wrap @max-[600px]:gap-x-2">
                {f?.check ? <ModelCheck found={f.check} /> : facts?.audited === false ? done && <span className={`${dotOnly} ${done[0] * 2 < done[1] ? "text-warn" : "text-muted"}`}>{done[0]} of {done[1]} right</span> : !told && facts?.audited == null && <span className={cardOff}><span className="@max-[720px]:hidden"><Bone w={64} /></span></span>}<span className={`text-muted ${cardOnly}`}>{few}</span></span>
              {COLUMNS.map((c) => { const due = c.due?.(r); return <span key={c.id} data-col={c.id} className={`justify-self-end whitespace-nowrap ${by === c.id ? `font-medium text-ink ${cell(c)} @max-[600px]:!block @max-[600px]:col-start-3 @max-[600px]:row-start-1` : `text-muted ${cell(c)} ${cardOff}`}`}>{due ? <Bone w={due} /> : c.show(r)}</span>; })}
            </button>;
          })}
          {!rows.length && <div className="px-4 py-6 text-center text-muted">No seller fits.<button tabIndex={0} onClick={() => { setQ(""); setOnly([]); }} className={`ml-2 ${quietButton}`}>Show all</button></div>}
        </div>
        <div className="flex h-[clamp(150px,31vh,252px)] flex-none flex-col border-t border-line text-[11.5px] leading-[17px]">
          <div id={said} className="min-h-0 flex-1 overflow-y-auto px-4 pb-2 pt-2.5">
            {means ? <><div className="mb-0.5 text-[12.5px] font-medium text-ink">{means.name}</div><p className="max-w-[86ch] text-muted">{means.means}</p></>
              : chosen ? <SellerSaid r={row(chosen)} score={costs?.costs[chosen.model]} audited={facts?.audited} />
              : <><div className="mb-0.5 text-[12.5px] font-medium text-ink">Any seller</div><p className="max-w-[86ch] text-muted">Your gateway picks a seller for each call and stays with this conversation’s last one where it can, so its cache is used. Each call is billed at that seller’s price. Choose a seller above to see what its numbers are made of.</p></>}
          </div>
          <div className="flex flex-none items-center gap-3 border-t border-line-soft py-2 pl-4 pr-3">
            <span className="min-w-0 flex-1 truncate text-[12.5px] text-ink">{chosen?.name ?? "Any seller"}{look === mine && <span className="ml-2 text-faint">in use</span>}</span>
            <button tabIndex={0} disabled={look === mine} onClick={() => use(look)} className={accentButton}>Use {chosen ? "this seller" : "any seller"}</button>
          </div>
        </div>
      </div>
    </div>, document.body);
}
