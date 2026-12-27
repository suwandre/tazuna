// Behind the sign-in: what all of somebody's computers used. The door (door.tsx), then four pages; everything of the account
// comes through account.ts.
import { render } from "preact";
import { useEffect, useMemo, useRef, useState, type FunctionComponent } from "react";
import { addPasskey, drop, erase, keepWords, leave, load, meet, needsWords, openWords, readCode, removePasskey, signIn, signUp, unlink, type All } from "./account.ts";
import { Computers, First } from "./computers.tsx";
import { real, twice, type Me } from "./data.ts";
import { Door } from "./door.tsx";
import { Foot, HOME, Look, Mark, type Acts } from "./parts.tsx";
import { Account, Privacy, Words } from "./privacy.tsx";
import { Usage, startOver } from "./usage.tsx";

const TABS = { usage: "Usage", computers: "Computers", privacy: "Privacy", account: "Account" } as const;
type Tab = keyof typeof TABS;
const tabOf = (): Tab => { const t = location.hash.slice(1).split("/")[0]; return t in TABS ? (t as Tab) : "usage"; };

/** The pages, for one account. `code`: tazuna opened this page to be linked. */
export function Inside({ me, acts, code }: { me: Me; acts: Acts; code: string | null }) {
  const [tab, setTab] = useState(tabOf);
  useEffect(() => { const f = () => { const t = tabOf(); setTab((was) => { if (was !== t) scrollTo(0, 0); return t; }); }; f(); addEventListener("hashchange", f); return () => removeEventListener("hashchange", f); }, []);
  return <><header class="bar"><a class="name" href="#usage" aria-label="tazuna, to your usage"><Mark /><span>tazuna</span></a><nav aria-label="Your tazuna">{(Object.keys(TABS) as Tab[]).map((t) => <a key={t} href={`#${t}`} aria-current={t === tab ? "page" : undefined}>{TABS[t]}</a>)}</nav><Look /></header>
    <main key={tab} class="page">{!me.d.computers.length && (tab === "usage" || tab === "computers") ? <First code={code} acts={acts} /> : tab === "usage" ? <Usage d={me.d} words={!!me.words} /> : tab === "computers" ? <Computers d={me.d} code={code} acts={acts} /> : tab === "privacy" ? <Privacy me={me} /> : <Account me={me} acts={acts} />}</main><Foot /></>;
}

/** Whether somebody signed in here before: a stranger's visit asks the server nothing. */
const known = { get: () => { try { return localStorage.getItem("in") === "1"; } catch { return true; } }, set: (on: boolean) => { try { if (on) localStorage.setItem("in", "1"); else localStorage.removeItem("in"); } catch { /* asked each time then */ } } };
const codeIn = () => { const [what, c] = location.hash.slice(1).split("/"); return what === "link" ? readCode(c ?? "") : null; };
declare const __OPEN__: boolean;
/** The word that lets somebody make an account before that is open to everyone: `#invite/WORD`. Kept until there is one: tazuna opens a page of its own to be linked. */
const invited = { get: () => { try { return localStorage.getItem("invite"); } catch { return null; } }, set: (w: string | null) => { try { if (w) localStorage.setItem("invite", w); else localStorage.removeItem("invite"); } catch { /* good in this page */ } } };
const inviteIn = () => { const [what, w] = location.hash.slice(1).split("/"); if (what !== "invite" || !w) return null; history.replaceState(null, "", location.pathname); invited.set(w); return w; };
/** Everything there is, without what would count twice. */
async function fresh() {
  const a = await load();
  if (!a || a === "sealed") return a;
  const old = twice(a);
  for (const id of old) await drop(id);
  return old.length ? load() : a;
}
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));

function Real() {
  const [all, setAll] = useState<All | null>(null), [state, set] = useState<"wait" | "away" | "out" | "sealed" | "words" | "in">(known.get() ? "wait" : "out"), [note, say] = useState(""), [why, setWhy] = useState("");
  // (a code is used once: it goes out of the address as soon as it is read)
  const [code, setCode] = useState(codeIn), [invite, setInvite] = useState(() => inviteIn() ?? invited.get()), [visit, setVisit] = useState(0), now = useRef<All | null>(null);
  const out = (words: string) => { known.set(false); now.current = null; setAll(null); say(words); set("out"); startOver(); history.replaceState(null, "", location.pathname); scrollTo(0, 0); };
  const got = (a: All) => { now.current = a; known.set(true); setAll(a); set((was) => (needsWords(a) ? "words" : was === "words" || was !== "in" ? "in" : was)); };
  const look = async () => { const a = await fresh(); if (a === null) out(""); else if (a === "sealed") { known.set(true); set("sealed"); } else got(a); };
  const first = () => { set("wait"); look().catch((e) => { setWhy((e as Error).message); set("away"); }); };
  useEffect(() => {
    const read = () => { const w = inviteIn(); if (w) setInvite(w); const c = codeIn(); if (location.hash.startsWith("#link/")) { history.replaceState(null, "", "#computers"); if (c) { setCode(c); setVisit((n) => n + 1); } dispatchEvent(new HashChangeEvent("hashchange")); } };
    read(); addEventListener("hashchange", read); if (known.get()) first();
    return () => removeEventListener("hashchange", read);
  }, []);
  // new numbers when somebody comes back to the page, and every five minutes while it is looked at
  useEffect(() => { if (state !== "in") return; let at = Date.now(); const f = () => { if (!document.hidden && Date.now() - at > 30_000) { at = Date.now(); look().catch(() => {}); } }, t = setInterval(f, 300_000); document.addEventListener("visibilitychange", f); return () => { clearInterval(t); document.removeEventListener("visibilitychange", f); }; }, [state]);
  const me = useMemo(() => all && real(all), [all]), ids = () => now.current?.passkeys.map((p) => p.id) ?? [];
  const acts: Acts = {
    meet: (c, gone) => { setCode(null); return meet(c, ids, gone); },
    async linked(id) {
      for (const end = Date.now() + 90_000; Date.now() < end; await wait(1200)) { const a = await fresh(); if (a && a !== "sealed" && a.computers.some((c) => c.id === id && c.seen)) return got(a); }
      throw new Error("It is linked, but nothing came from it yet. Is it online?");
    },
    async unlink(c) { await unlink(c.id!); await look(); }, async forget(c) { await drop(c.id!); await look(); },
    async addPasskey() { await addPasskey(ids()); await look(); }, async removePasskey(id) { await removePasskey(ids(), id); await look(); }, async words(w) { await keepWords(ids(), w); await look(); },
    save: () => ({ made: new Date().toISOString(), computers: now.current!.computers.map((c) => ({ name: c.name, system: c.system, tazuna: c.version, linked: new Date(c.made).toISOString(),
      hours: now.current!.hours.get(c.id)!.slice().sort((a, b) => a[0] - b[0]).map(([h, model, provider, plan, cost, input, cache_write, cache_read, output, replies]) => ({ hour: new Date(h * 1000).toISOString(), model, provider, plan, cost, input, cache_write, cache_read, output, replies })) })) }),
    async leave() { await leave(); out("You are signed out."); }, async erase() { await erase(ids()); out("Everything is deleted. Nothing of yours is left here."); },
  };
  if (state === "wait") return null;
  const alone = <header class="bar"><a class="name" href={HOME}><Mark /><span>tazuna</span></a><nav aria-hidden="true" /><Look /></header>;
  if (state === "away") return <>{alone}<main class="page"><h1 class="said mid">Your numbers did not come.</h1><p class="note">{why}</p><p class="btns"><button class="btn main" type="button" onClick={first}>Try again</button></p></main></>;
  const enter = (f: () => Promise<void>) => async () => { await f(); say(""); await look(); };
  if (state === "out" || state === "sealed") return <Door key={state} sealed={state === "sealed"} shut={!__OPEN__ && !invite} note={note || (state !== "out" ? "" : code ? `To link your computer, sign in${__OPEN__ || invite ? " or make an account" : ""}.` : invite ? "You are invited: make an account." : "")} ways={{ signIn: enter(signIn), signUp: enter(async () => { await signUp(invite); invited.set(null); }), words: (t) => enter(() => openWords(t))(), leave: acts.leave }} />;
  if (state === "words") return <>{alone}<main class="page"><h1 class="said mid">First, write down your recovery key.</h1><p class="note">Your numbers are sealed, and the passkey of this browser cannot open them. These six words can: every new browser asks for them once.</p><section class="wide"><Words acts={acts} done={() => {}} /></section></main></>;
  return <Inside key={visit} me={me!} acts={acts} code={code} />;
}

// While it is worked on, a bar below shows the pages with made-up numbers (demo.tsx); what is put online has none of it.
const root = document.getElementById("you")!;
if (import.meta.env.DEV) void import("./demo.tsx").then(({ Demo }) => render(<Demo real={Real as FunctionComponent} />, root)); else render(<Real />, root);
