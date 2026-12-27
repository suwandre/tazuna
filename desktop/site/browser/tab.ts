// The browser of the preview, behind the website's stand-in (../window/core.ts): two conversations whose agent works on two made-up
// sites (pages/), for real: it finds the buttons, moves its pointer there, clicks and types. The page is a frame laid over the tab's own
// box, as the system's web view will be. What the page around the window sets: `tab.play(which, scene)`.
import type { Page, Picked, Site } from "../../src/lib/browser";
import "../window/core.ts";
import { FLASH, HOME, OPUS, PROJECT, done, now, use } from "../window/world.ts";

type Any = Record<string, any>;
// (as lib/browser.ts has them: read from there, it would listen before there is anybody to tell it)
const BROWSE = "tazuna-browse", BLANK: Page = { url: "", title: "", loading: false, back: false, forward: false, holder: "you", doing: "", size: "fit", picking: false, picks: [], servers: [], lately: [], sites: [] };
const T = (window as Any).__TAURI_INTERNALS__, was = { t: T.transformCallback, invoke: T.invoke }, later = (ms: number) => new Promise<void>((r) => setTimeout(r, ms)), calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
const SHOP = `${HOME}/shop-web`;
localStorage.setItem("tazuna.projects", JSON.stringify([SHOP, PROJECT])); localStorage.setItem("tazuna.setup", "1");

const LINE = (p: Picked) => `[picked on the page: ${p.tag} “${p.name}”, ${p.size[0]} × ${p.size[1]} px, on ${p.url.replace(/^https?:\/\//, "")}]`;
const ask = (text: string) => ({ kind: "prompt", text }), say = (text: string) => ({ kind: "text", text, live: false });
const picture = async (name: string) => { const b = await (await fetch(`shots/${name}`)).blob(); return new Promise<string>((r) => { const f = new FileReader(); f.onload = () => r(String(f.result)); f.readAsDataURL(b); }); };
const shots: Record<string, string> = {}; for (const n of ["remove", "before", "after"]) void picture(`${n}.png`).then((s) => { shots[n] = s; });

type Talk = { id: string; dir: string; title: string; ago: number; model: string; prompt: string; messages: number; blocks: Any[]; asking?: Any; activity?: string; context: number; cost: number; changes: Any[]; answer?: (yes: boolean, always: boolean) => void; page: Tab; run: number; scene: number; scenes: string[]; story: (r: Run) => Promise<void> };
const reach = (e: Element, smooth = false) => { const v = e.ownerDocument.defaultView!; v.scrollBy({ top: e.getBoundingClientRect().bottom - v.innerHeight + 60, behavior: smooth ? "smooth" : "auto" }); };
/** A conversation's page: what the window is told of it, and the frame it is in. */
type Tab = Page & { frame?: HTMLIFrameElement; trail: string[]; at: number; box: Any | null; hand?: Hand; /** what the agent scrolled to: in sight still when the panel changes its size */ seen?: Element | null; wake?: () => void };
const SITES: Site[] = [{ host: "murmur.example", may: "ask", signedIn: false }, { host: "localhost", may: "always", signedIn: false, local: true }], signed = { murmur: false }; let fixed = false;
const LATELY = [{ url: "https://murmur.example/saved", title: "Saved posts, murmur" }], SERVERS = [{ url: "http://localhost:5173/cart", what: "shop-web, npm run dev" }];
const tab = (): Tab => ({ ...BLANK, servers: SERVERS, lately: LATELY, sites: SITES, trail: [], at: -1, box: null, picks: [] });

// the listeners the window adds, heard here too; its lists of conversations get the two of this preview
const cbs = new Map<number, (m: Any) => void>(), ears: Record<string, number[]> = {};
T.transformCallback = (f: (m: Any) => void) => { const id = was.t((m: Any) => f(withOurs(m))); cbs.set(id, f); return id; };
const emit = (event: string, payload: Any) => { for (const id of ears[event] ?? []) cbs.get(id)?.({ event, id: 1, payload: structuredClone(payload) }); }, msg = (tid: string, m: Any) => emit("tazuna-view", { tid, msg: m });
const listed = (dir: string) => Object.values(talks).filter((t) => t.dir === dir).map((t) => ({ id: t.id, first: t.title, last_at: now - t.ago, messages: t.messages, model: t.model }));
const withOurs = (m: Any): Any => { const s = m?.payload?.msg; if (s?.type !== "sessions" || s.removed) return m; return { ...m, payload: { ...m.payload, msg: { ...s, dirs: s.dirs.map((d: Any) => (d.dir === HOME ? { ...d, list: [...listed(HOME), ...d.list.filter((x: Any) => !talks[x.id])] } : d)) } } }; };

// which conversation each open thread shows
const open = new Map<string, string>(), loose = new Map<string, Tab>(), talkOf = (tid: string): Talk | undefined => talks[open.get(tid) ?? ""], tabOf = (tid: string): Tab => talkOf(tid)?.page ?? (loose.get(tid) ?? (loose.set(tid, tab()), loose.get(tid)!));
const pageMsg = (p: Tab): Page => { const { frame: _f, trail: _t, at: _a, box: _b, hand: _h, seen: _s, wake: _w, unpick: _u, ...page } = p as Tab & { unpick?: unknown }; return { ...page, back: p.at > 0, forward: p.at < p.trail.length - 1 }; };
const showPage = (p: Tab) => { for (const [tid, id] of open) if (talks[id]?.page === p) emit("tazuna-browser", { tid, page: pageMsg(p) }); for (const [tid, q] of loose) if (q === p && !talkOf(tid)) emit("tazuna-browser", { tid, page: pageMsg(p) }); };
const viewOf = (t: Talk): Any => ({ type: "view", from: 0, calls_from: 0, subagents_from: 0, model: t.model, effort: t.model === FLASH ? "medium" : "high", cwd: t.dir, profile: t.dir === HOME ? "chat" : "repo", mode: "auto", cost: t.cost, usage: use(3000, Math.max(0, t.context - 3000), 900), turns: t.messages, context: t.context, context_window: 200_000, changes: t.changes, edit_points: [], calls: [], subagents: [], tasks: [],
  limits: t.model === FLASH ? null : [36, 58], balance: 12.4, session_id: t.id, activity: t.activity ?? (t.blocks.length ? "Done" : "Ready"), asking: t.asking ?? null, blocks: t.blocks });
const show = (t: Talk) => { for (const [tid, id] of open) if (id === t.id) msg(tid, viewOf(t)); };

// ── the page: a frame over the tab's box ──
const url = (u: string) => { if (/^https?:\/\/localhost:5173/.test(u)) return `pages/shop.html${fixed ? "?fixed" : ""}`; if (/^https?:\/\/murmur\.example/.test(u)) return `pages/murmur.html${signed.murmur ? "?in" : ""}`; return "pages/nowhere.html"; };
const place = (p: Tab) => { const f = p.frame, b = p.box; if (!f) return; const s = f.style, zoom = b?.zoom ?? 1; s.width = `${(b?.w ?? 548) / zoom}px`; s.height = `${(b?.h ?? 700) / zoom}px`; s.transform = `scale(${zoom})`; s.left = `${b?.x ?? -4000}px`; s.top = `${b?.y ?? 0}px`; s.borderRadius = `${(b?.r ?? 0) / zoom}px`; };
async function load(p: Tab, to: string, push = true) {
  if (push) { p.trail = [...p.trail.slice(0, p.at + 1), to]; p.at = p.trail.length - 1; }
  Object.assign(p, { url: to, loading: true, picking: false }); showPage(p);
  if (!p.frame) { p.frame = document.createElement("iframe"); p.frame.ariaLabel = "The page"; p.frame.style.cssText = "position:fixed;border:0;z-index:31;background:#fff;transform-origin:0 0;color-scheme:light"; document.body.append(p.frame); place(p); }
  const f = p.frame; await new Promise<void>((r) => { f.onload = () => r(); f.src = `${url(to)}#${Math.random()}`; const was = f.contentWindow; void was; if (f.dataset.on) f.contentWindow!.location.replace(new URL(url(to), location.href).href); f.dataset.on = "1"; setTimeout(r, 2500); });
  const d = f.contentDocument!; Object.assign(p, { title: d.title, loading: false, hand: undefined, seen: undefined }); d.defaultView!.addEventListener("resize", () => { if (p.seen?.isConnected) reach(p.seen); });
  // a click or a key of the user's in a page the agent works on takes it over
  for (const e of ["pointerdown", "keydown", "wheel"]) d.addEventListener(e, (x) => { if (x.isTrusted && p.holder === "agent") { p.holder = "taken"; showPage(p); } }, { capture: true, passive: true });
  (f.contentWindow as Any).signed = () => { signed.murmur = true; SITES[0].signedIn = true; p.title = d.title; showPage(p); if (p.holder === "login") p.wake?.(); };
  showPage(p);
}
function unload(p: Tab) { p.frame?.remove(); Object.assign(p, tab(), { box: p.box }); }

/** The agent's pointer on the page: glides to what it is about to press, rings it, and presses. */
class Hand {
  box: HTMLElement; x = 60; y = 120; tip: HTMLElement; ring: HTMLElement; on: Element | null = null; waits = false;
  constructor(public d: Document) {
    this.box = d.createElement("div"); this.box.style.cssText = "position:fixed;inset:0;z-index:2147483647;pointer-events:none"; const s = this.box.attachShadow({ mode: "closed" });
    s.innerHTML = `<style>i,b{position:absolute;left:0;top:0;display:block} b{border:2px solid #2f7fb4;border-radius:9px;background:#2f7fb41a;opacity:0;transition:opacity .16s} i{width:24px;height:26px;transition:transform ${calm ? 0 : 0.38}s cubic-bezier(.3,.1,.1,1);filter:drop-shadow(0 2px 4px #0005)} u{position:absolute;left:-13px;top:-13px;width:30px;height:30px;border-radius:50%;background:#2f7fb4;opacity:0} .go u{animation:go .42s ease-out} @keyframes go{0%{transform:scale(.25);opacity:.5}100%{transform:scale(1.25);opacity:0}}</style><b></b><i><u></u><svg width="24" height="26" viewBox="0 0 24 26" style="position:relative"><path d="M3 2.2 20.2 11.4 12.6 13.7 8.9 21z" fill="#2f7fb4" stroke="#fff" stroke-width="2" stroke-linejoin="round"/></svg></i>`;
    this.tip = s.querySelector("i")!; this.ring = s.querySelector("b")!; d.documentElement.append(this.box); this.to(this.x, this.y);
    // (the panel slides in or its edge is dragged: the mark stays on its place)
    d.defaultView!.addEventListener("resize", () => { if (this.waits && this.on?.isConnected) this.point(this.on); });
  }
  to(x: number, y: number) { this.x = x; this.y = y; this.tip.style.transform = `translate(${x}px,${y}px)`; }
  point(e: Element) { const r = e.getBoundingClientRect(); this.to(r.left + r.width / 2, r.top + r.height / 2); this.mark(e, true); }
  mark(e: Element | null, waits = false) { this.on = e; this.waits = waits; if (!e) { this.ring.style.opacity = "0"; return; } const r = e.getBoundingClientRect(); this.ring.style.cssText = `transform:translate(${r.left - 5}px,${r.top - 5}px);width:${r.width + 10}px;height:${r.height + 10}px;box-sizing:border-box;opacity:1${waits ? ";border-color:#c98a1b;background:#c98a1b1f;box-shadow:0 0 0 4px #c98a1b38" : ""}`; }
  press() { this.tip.classList.remove("go"); void this.tip.offsetWidth; this.tip.classList.add("go"); }
}

type Do = { do: string; on?: string; text?: string; /** what it is done to on the page */ el?: (d: Document) => Element | null | undefined; run?: () => unknown; url?: string };
class Stopped extends Error {}
/** One playing of a story: it waits as a model and a page take their time, but not on the way to the scene asked for. */
class Run {
  n: number; constructor(public t: Talk, public to: number) { this.n = ++t.run; }
  get fast() { return this.t.scene < this.to; }
  check() { if (this.t.run !== this.n) throw new Stopped(); }
  /** Time passes; while the user has the page nothing goes on. */
  async wait(ms: number) { for (let left = this.fast ? 0 : ms; ; ) { this.check(); if (this.t.page.holder === "taken") { await this.given(); continue; } if (left <= 0) return; const s = Math.min(left, 60); await later(s); left -= s; } }
  given() { return new Promise<void>((r) => { this.t.page.wake = r; }).then(() => this.check()); }
  scene(n: number) { this.t.scene = n; tellPage(); }
  hold(holder: Page["holder"], doing = "") { Object.assign(this.t.page, { holder, doing }); showPage(this.t.page); }
  async say(text: string) { const b = { ...say(""), live: true }; this.t.blocks.push(b); this.t.activity = "Text"; for (const w of text.match(/\S+\s*/g)!) { b.text += w; if (!this.fast) { show(this.t); await this.wait(24); } } b.live = false; show(this.t); }
  /** A step: its row runs, what it does is done, its result stands there. */
  async step(name: string, input: Any, work: () => Promise<string>, asking?: Any, place?: Do["el"]): Promise<boolean> {
    const t = this.t, b: Any = { kind: "tool", id: `${t.id}-${t.blocks.length}`, name, input, result: null, error: false, declined: false, secs: 0, running: true, stopped: false, sub: null }, from = Date.now(); t.blocks.push(b); t.activity = "Tool";
    if (asking) {
      t.asking = { id: b.id, note: "", once: false, queued: 0, ...asking }; show(t); const login = asking.page?.kind === "login", d = t.page.frame?.contentDocument; if (login) { this.hold("login"); t.page.wake = () => t.answer?.(true, false); } else if (t.page.url) this.hold("asks");
      if (place && d) { const e = place(d), h = (t.page.hand ??= new Hand(d)); if (e) h.point(e); }
      const yes = this.fast ? true : await new Promise<boolean>((r) => { t.answer = (y, always) => { if (always) SITES[0].may = "always"; r(y); }; }); this.check(); t.asking = undefined; t.answer = undefined; t.page.hand?.mark(null); if (t.page.url) this.hold("agent");
      if (!yes) { Object.assign(b, { running: false, declined: true, error: true, result: "declined" }); show(t); this.hold("you"); return false; }
    }
    show(t); b.result = await work(); this.check(); Object.assign(b, { running: false, secs: this.fast ? Math.round(10 * (0.9 + 0.42 * (input.do?.length ?? 0))) / 10 : Math.round((Date.now() - from) / 100) / 10 }); show(t); t.context += 1400; t.cost += t.model === FLASH ? 0.0006 : 0.012; await this.wait(420); return true;
  }
  /** Things done on the page, one after the other, as the row under it lists them. */
  async act(all: Do[], quick = false) {
    const p = this.t.page, pace = quick ? 0.5 : 1;
    for (const a of all) {
      this.check(); const doing: Record<string, string> = { open: `Opening ${a.on}`, read: "Reading the page", click: `Clicking “${a.on}”`, type: `Typing “${a.text}”`, look: "Looking at the page", size: `Trying it as wide as a ${a.on}`, scroll: `Scrolling to ${a.on}` };
      this.hold("agent", doing[a.do]); const d = () => p.frame?.contentDocument!, hand = () => (p.hand ??= new Hand(d()));
      if (a.do === "open") { await load(p, a.url!); await this.wait(500); }
      else if (a.do === "click" || a.do === "type") {
        const e = a.el!(d()) as HTMLElement | null; if (!e) continue;
        if (!this.fast) { const r = e.getBoundingClientRect(), top = 70, foot = d().documentElement.clientHeight - 110; if (r.top < top || r.bottom > foot) { d().defaultView!.scrollBy({ top: r.top - 200, behavior: quick || calm ? "auto" : "smooth" }); await this.wait(quick ? 60 : 380); }
          const q = e.getBoundingClientRect(); hand().to(q.left + Math.min(q.width / 2, 120), q.top + q.height / 2); hand().mark(e); await this.wait(quick ? 210 : 430); hand().press(); }
        if (a.do === "type") { const i = e as HTMLInputElement; i.focus({ preventScroll: true }); for (const c of a.text!) { i.value += c; await this.wait(38); } await this.wait(200); i.dispatchEvent(new (d().defaultView as Any).KeyboardEvent("keydown", { key: "Enter", bubbles: true })); } else e.click();
        await this.wait(120 * pace); if (!this.fast) hand().mark(null);
      } else if (a.do === "read") { if (!this.fast) { const h = d().documentElement; for (const y of [0.33, 0.66, 1]) { d().defaultView!.scrollTo({ top: (h.scrollHeight - h.clientHeight) * y, behavior: calm ? "auto" : "smooth" }); await this.wait(420); } d().defaultView!.scrollTo({ top: 0, behavior: calm ? "auto" : "smooth" }); await this.wait(300); } }
      else if (a.do === "scroll") { const e = a.el!(d()); p.seen = e; if (e) reach(e, !this.fast && !calm); await this.wait(600); }
      else if (a.do === "size") { p.size = ({ phone: "phone", tablet: "tablet", desktop: "desktop" } as Any)[a.on!] ?? "fit"; showPage(p); await this.wait(700); }
      else await this.wait(700);
      a.run?.(); await this.wait(140 * pace);
    }
  }
  /** Several things in one call, or one: the row says which. */
  page(input: { for?: string }, all: Do[], result: string | (() => string), asking?: Any, quick = false) { return this.step("browser", { ...input, do: all.map(({ do: d, on, text }) => ({ do: d, on, text })) }, async () => { await this.act(all, quick); if (this.t.page.holder === "agent") this.hold("agent"); return typeof result === "string" ? result : result(); }, asking, asking ? all[0].el : undefined); }
  end(secs: number) { const t = this.t; t.page.hand?.box.remove(); t.page.hand = undefined; this.hold("you"); t.blocks.push(done(secs, t.cost, use(3000, t.context, 1400), 0, t.model)); t.activity = undefined; t.ago = 0; show(t); }
}

const $ = (s: string) => (d: Document) => d.querySelector(s), post = (i: number) => (d: Document) => d.querySelector(`article[data-i="${i}"] .tick`);
const READ = `Saved posts, murmur.example/saved
[1] Select  [2] Not sorted 24
[3] Lena Vogt: Optical sizes are the most underused feature of variable fonts. One axis, and small text stops looking starved. (link: A field guide to the opsz axis)
[4] Tom Achterberg: We deleted 11,000 lines last month. Nobody noticed. That is the review I wanted.
[5] Mira Osei: Ease out for what enters, ease in for what leaves. Most jank is a wrong curve, not a slow frame. (link: Curves, compared side by side)
[6] Ines Caldera: Line height is not a ratio, it is a conversation between x-height and measure.
[7] Kofi Brandt: A test that sleeps for half a second is a bug with an appointment.
[8] Paper Boat: Long read for the train: how a city got its clocks to agree. (link: The hour before the hour)
[9] Yuki Tanabe: SQLite in the browser, 400 KB, and it opens faster than your spinner. (link: Local first, for real)
[10] Noor Haddad: Set your captions two steps lighter, not two steps smaller.
[11] Post removed
… 15 more`;
const FOLDERS: [string, number[]][] = [["Typography", [0, 3, 7, 12, 16, 20]], ["Motion", [2, 9, 13, 17, 22]], ["Code", [1, 4, 6, 10, 14, 19, 21]], ["To read", [5, 11, 15, 23]]];
const BY = "Lena Vogt,Tom Achterberg,Mira Osei,Ines Caldera,Kofi Brandt,Paper Boat,Yuki Tanabe,Noor Haddad,Post removed,Pablo Reyes,Tom Achterberg,Elif Aydin,Lena Vogt,Mira Osei,Sanne de Wit,Paper Boat,Ines Caldera,Jonas Lind,Post removed,Yuki Tanabe,Noor Haddad,Kofi Brandt,Pablo Reyes,Elif Aydin".split(",").map((n) => (n === "Post removed" ? n : `${n}'s post`));
const sort = ([name, all]: [string, number[]], first: boolean): Do[] => [...(first ? [{ do: "click", on: "Select", el: $("#choose") }] : []), ...all.map((i) => ({ do: "click", on: BY[i], el: post(i) })), { do: "click", on: "Move to…", el: $("#move") }, { do: "type", text: name, on: "New folder", el: $("#name") }];

const talks: Record<string, Talk> = {};
const talk = (id: string, dir: string, title: string, model: string, scenes: string[], story: Talk["story"]) => { talks[id] = { id, dir, title, prompt: title, ago: 30, model, messages: 1, blocks: [], context: 6000, cost: 0, changes: [], page: tab(), run: 0, scene: -1, scenes, story }; };

talk("saved", HOME, "Open my saved posts on murmur.example, sort them into folders by topic and remove the ones that are gone.", OPUS, ["It asks for the site", "You sign in", "It works", "It asks before removing", "Done"], async (r) => {
  const p = r.t.page, NO = "I left it at that: without the site there is nothing I can sort. Say so if you want to do it another way."; signed.murmur = false; SITES[0].signedIn = false;
  r.scene(0); await r.wait(700);
  const site = SITES[0].may === "always" ? undefined : { tool: "browser", what: "murmur.example", page: { kind: "site", host: "murmur.example" } };
  if (!await r.step("browser", { do: [{ do: "open", on: "murmur.example/saved" }] }, async () => { dispatchEvent(new Event(BROWSE)); await r.act([{ do: "open", on: "murmur.example", url: "https://murmur.example/saved" }]); return "Sign in, murmur.example/sign-in\nWelcome back. Sign in to see what you saved.\n[1] Email  [2] Password  [3] Sign in"; }, site)) { await r.say(NO); r.end(4); return; }
  r.scene(1); const enter = () => { const w = p.frame!.contentWindow as Any; w.murmur.S.signed = true; w.murmur.draw(); w.signed(); };
  if (!await r.step("browser", { do: [{ do: "login", on: "murmur.example" }] }, async () => { if (!signed.murmur) enter(); return ""; }, { tool: "browser", what: "murmur.example", page: { kind: "login", host: "murmur.example" } })) { await r.say("I left it at that: your saved posts are only there once you are signed in."); r.end(6); return; }
  r.scene(2); await r.page({}, [{ do: "read", on: "Saved posts" }], READ);
  await r.say("There are 24 posts, and most fall into three topics: typography, motion and code. Four are longer reads, and two were taken down by the people who wrote them.");
  for (const [k, f] of FOLDERS.entries()) await r.page({ for: `${f[1].length} posts into “${f[0]}”` }, sort(f, k === 0), `${f[0]} ${f[1].length}\nNot sorted ${24 - FOLDERS.slice(0, k + 1).reduce((n, x) => n + x[1].length, 0)}`, undefined, true);
  await r.page({ for: "the two that are gone" }, [{ do: "click", on: BY[8], el: post(8) }, { do: "click", on: BY[18], el: post(18) }, { do: "click", on: "Remove", el: $("#remove") }], "Remove 2 saved posts?\nThey leave your saved posts for good. This cannot be undone.\n[1] Cancel  [2] Remove 2 posts");
  r.scene(3); const yes = await r.page({}, [{ do: "click", on: "Remove 2 posts", el: $("#yes") }], "2 posts removed\nNot sorted 0", { tool: "browser", what: "Remove 2 posts", risky: true, risky_why: "It deletes something on the site, and the site says it cannot be undone.", page: { kind: "press", host: "murmur.example", shot: shots.remove } });
  if (!yes) await r.page({}, [{ do: "click", on: "Cancel", el: $("#no") }], "Saved posts\nNot sorted 2");
  r.scene(4); await r.say(`Your 24 saved posts have a place now:\n\n| Folder | Posts | In it |\n|---|---:|---|\n| Typography | 6 | optical sizes, captions, tabular figures |\n| Motion | 5 | curves, press states, springs |\n| Code | 7 | deleting code, local SQLite, error texts |\n| To read | 4 | clocks, old maps, a style guide |\n\n${yes ? "I removed the two that were gone." : "The two that are gone are still there, unsorted, as you said no."} The one I'd open first is Lena Vogt's guide to optical sizes, in Typography.`);
  r.end(58);
});
const LINES = ".summary {\n  min-width: 420px;\n  border: 1px solid var(--line);\n  border-radius: 14px;\n  padding: 18px;\n}\n\n.checkout {\n  width: 100%;\n  height: 46px;\n}", OLD = ".summary {\n  min-width: 420px;\n", NEW = ".summary {\n  min-width: 0;\n";
const DIFF = "diff --git a/src/cart.css b/src/cart.css\n--- a/src/cart.css\n+++ b/src/cart.css\n@@ -38,7 +38,7 @@\n }\n \n .summary {\n-  min-width: 420px;\n+  min-width: 0;\n   border: 1px solid var(--line);\n   border-radius: 14px;\n   padding: 18px;\n";
talk("cart", SHOP, "The checkout button is cut off on phones. Fix it and look at it yourself.", OPUS, ["It looks", "It fixes", "Done, and you pick"], async (r) => {
  const p = r.t.page, U = "http://localhost:5173/cart"; fixed = false; r.t.changes = [];
  r.scene(0); await r.wait(600); dispatchEvent(new Event(BROWSE));
  await r.page({ for: "the cart as a phone shows it" }, [{ do: "open", on: "localhost:5173/cart", url: U }, { do: "size", on: "phone" }, { do: "scroll", on: "the checkout button", el: $(".checkout") }, { do: "look" }], () => shots.before);
  await r.say("I see it: the summary runs off the right edge, and the button with it. Something keeps it wider than the screen.");
  await r.step("bash", { command: "rg -n \"min-width|width: \\d+px\" src/cart.css" }, async () => { await r.wait(500); return "41:  min-width: 420px;"; }); await r.step("read", { path: "src/cart.css", offset: 40, limit: 12 }, async () => { await r.wait(200); return LINES.split("\n").map((l, i) => `${40 + i}\t${l}`).join("\n"); });
  r.scene(1); await r.step("edit", { path: "src/cart.css", old: OLD, new: NEW }, async () => { await r.wait(300); return "ok"; });
  fixed = true; p.frame?.contentDocument?.documentElement.classList.add("fixed"); await r.wait(900);
  await r.page({ for: "the same page at three widths" }, [{ do: "look" }, { do: "size", on: "tablet" }, { do: "look" }, { do: "size", on: "desktop" }, { do: "look" }, { do: "size", on: "phone" }, { do: "scroll", on: "the checkout button", el: $(".checkout") }], () => shots.after);
  r.scene(2); r.t.changes = [{ turn: 0, at_block: r.t.blocks.length + 1, undone: false, can_undo: true, files: [{ path: "src/cart.css", added: 1, removed: 1, status: "M" }] }];
  await r.say("Fixed. The summary insisted on 420 px, wider than any phone; now it takes the room there is. I looked at the cart at 390, 820 and 1,280 px: the button is whole on all three.\n\nIf something else bothers you there, pick it on the page and say what should change.");
  r.end(24);
});

async function play(id: string, to = 0) { const t = talks[id], r = new Run(t, to); t.answer = undefined; Object.assign(t, { blocks: [ask(t.prompt)], asking: undefined, activity: "Thinking", scene: -1, context: 6000, cost: 0, changes: [], messages: 1 }); unload(t.page); showPage(t.page); show(t); try { await t.story(r); } catch (e) { if (!(e instanceof Stopped)) throw e; } }

/** Something picked on the page: what is under the pointer is outlined, a click takes it. */
function pick(p: Tab, on: boolean) {
  p.picking = on; const d = p.frame?.contentDocument; d?.getElementById("tz-pick")?.remove(); (p as Any).unpick?.(); if (!on || !d) { showPage(p); return; }
  const o = d.createElement("div"); o.id = "tz-pick"; o.style.cssText = "position:fixed;z-index:2147483647;pointer-events:none;border:2px solid #2f7fb4;background:#2f7fb41f;border-radius:6px;display:none"; const l = d.createElement("div"); l.style.cssText = "position:absolute;left:-2px;top:calc(100% + 6px);padding:2px 7px;border-radius:5px;background:#2f7fb4;color:#fff;font:11.5px/1.5 ui-monospace,Menlo,monospace;white-space:nowrap"; o.append(l); d.documentElement.append(o);
  const at = (e: Event) => { const t = e.target as Element; return t.closest("button, a, .item, .summary, .coupon, article, .link, .folders") ?? t; }, tag = (e: Element) => `${e.localName}${e.className && typeof e.className === "string" ? `.${e.className.split(" ")[0]}` : ""}`;
  const move = (e: Event) => { const t = at(e), r = t.getBoundingClientRect(); if (t === d.documentElement || t === d.body) { o.style.display = "none"; return; } Object.assign(o.style, { display: "block", left: `${r.left - 2}px`, top: `${r.top - 2}px`, width: `${r.width + 4}px`, height: `${r.height + 4}px`, boxSizing: "border-box" }); l.textContent = `${tag(t)}  ${Math.round(r.width)} × ${Math.round(r.height)}`; l.style.top = r.bottom + 34 > d.documentElement.clientHeight ? "-28px" : "calc(100% + 6px)"; };
  const take = (e: Event) => { e.preventDefault(); e.stopPropagation(); const t = at(e), r = t.getBoundingClientRect(), said = (t.querySelector("h2, strong, b")?.textContent ?? t.textContent ?? "").replace(/\s+/g, " ").trim(); const one: Picked = { id: String(Math.random()), name: said.length > 34 ? `${said.slice(0, 33)}…` : said || t.localName, tag: tag(t), size: [Math.round(r.width), Math.round(r.height)], url: p.url }; p.picks = [...p.picks, one]; pick(p, false); setTimeout(() => document.querySelector<HTMLElement>("textarea[aria-label=Message]")?.focus(), 60); };
  const stop = (e: Event) => { e.preventDefault(); e.stopPropagation(); }, key = (e: KeyboardEvent) => { if (e.key === "Escape") pick(p, false); };
  d.addEventListener("pointermove", move, true); d.addEventListener("click", take, true); d.addEventListener("pointerdown", stop, true); d.addEventListener("keydown", key, true); d.documentElement.style.cursor = "crosshair";
  (p as Any).unpick = () => { d.removeEventListener("pointermove", move, true); d.removeEventListener("click", take, true); d.removeEventListener("pointerdown", stop, true); d.removeEventListener("keydown", key, true); d.documentElement.style.cursor = ""; (p as Any).unpick = undefined; }; showPage(p);
}

const PAGE: Record<string, (p: Tab, m: Any) => unknown> = {
  state: () => {}, place: (p, m) => { p.box = m.box; place(p); }, go: (p, m) => load(p, m.url), reload: (p) => (p.url ? load(p, p.url, false) : null), back: (p) => { if (p.at > 0) void load(p, p.trail[--p.at], false); }, forward: (p) => { if (p.at < p.trail.length - 1) void load(p, p.trail[++p.at], false); },
  size: (p, m) => { p.size = m.size; }, pick: (p, m) => pick(p, m.on), unpick: (p, m) => { p.picks = p.picks.filter((x) => x.id !== m.id); }, take: (p) => { if (p.holder === "agent") p.holder = "taken"; },
  give: (p) => { const w = p.wake; if (p.holder === "taken") p.holder = "agent"; p.wake = undefined; w?.(); }, outside: () => {}, site: (_, m) => { const s = SITES.find((x) => x.host === m.host)!; if (m.may === "forget") { s.may = "ask"; s.signedIn = false; signed.murmur = false; } else s.may = m.may; },
};
const OPS: Record<string, (tid: string, t: Talk, m: Any) => unknown> = {
  full: (_, t) => show(t), answer: (_, t, m) => t.answer?.(m.allow !== false, !!m.always), review: (tid, _, m) => msg(tid, { type: "review", scope: m.scope, turn: m.turn ?? null, path: m.path ?? null, prefix: "", base: "main", text: DIFF }), diff: (tid, _, m) => msg(tid, { type: "diff", turn: m.turn, path: m.path, text: DIFF }),
  undo: (_, t) => { Object.assign(t.changes[0], { undone: true, can_undo: false, can_redo: true }); show(t); }, redo: (_, t) => { Object.assign(t.changes[0], { undone: false, can_undo: true, can_redo: false }); show(t); }, model: (_, t, m) => { t.model = m.model; show(t); }, mode: () => {}, effort: () => {}, pr: () => {}, context_info: () => {},
};
T.invoke = async (cmd: string, a: Any = {}) => {
  if (cmd === "plugin:event|listen") { (ears[a.event] ??= []).push(a.handler); return was.invoke(cmd, a); }
  if (cmd === "browser") { const p = tabOf(a.tid); PAGE[a.msg.do]?.(p, a.msg); if (a.msg.do !== "place") showPage(p); return null; }
  const op = cmd === "op" ? a.msg.op : "";
  if (op === "sessions" && !a.msg.removed && (a.msg.dirs as string[])?.includes(SHOP)) setTimeout(() => msg(a.tid, { type: "sessions", dirs: [{ dir: SHOP, list: listed(SHOP) }] }), 20);
  if (op === "resume" && talks[a.msg.id]) { open.set(a.tid, a.msg.id); const t = talks[a.msg.id]; setTimeout(() => { show(t); showPage(t.page); }, 20); if (t.scene < 0 && !t.run) void play(t.id); return null; }
  if (op === "resume") open.delete(a.tid);
  const t = talkOf(a.tid); if (t && OPS[op]) { OPS[op](a.tid, t, a.msg); return null; }
  if (cmd === "git_branch" && a.path === SHOP) return "main";
  if (cmd === "send") { const p = tabOf(a.tid), picks = p.picks; p.picks = []; showPage(p); 
    if (t && !t.asking) { t.blocks.push(ask([a.text, ...picks.map((x) => LINE(x))].join("\n"))); t.messages++; t.activity = "Thinking"; show(t); const r = new Run(t, -1); r.t.scene = 9; try { await r.wait(800); await r.say(picks.length ? "This is the preview, so no model answers. In the app tazuna gets what you picked with your message, and finds its place in the code by it." : "This is the preview, so no model answers here. Use the buttons over the window to play a scene again."); r.end(2); } catch { /* another scene was asked for */ } return null; } }
  if (cmd === "interrupt" && t) { t.run++; t.asking = undefined; t.activity = undefined; t.page.holder = "you"; for (const b of t.blocks) if (b.running) Object.assign(b, { running: false, stopped: true }); show(t); showPage(t.page); return null; }
  if (cmd === "stop") open.delete(a.tid);
  return was.invoke(cmd, a);
};

let told: null | ((which: string, scene: number) => void) = null, which = "";
const tellPage = () => { if (which && talks[which]) told?.(which, talks[which].scene); };
const until = async <V,>(f: () => V | null | undefined, ms = 8000) => { for (const end = Date.now() + ms; Date.now() < end; await later(40)) { const v = f(); if (v) return v; } }, row = (s: string) => [...document.querySelectorAll<HTMLElement>("aside a[title]")].find((e) => e.title.startsWith(s));
(window as Any).tab = {
  scenes: Object.fromEntries(Object.values(talks).map((t) => [t.id, t.scenes])), hear: (f: typeof told) => { told = f; },
  /** The conversation `id` from its beginning, at once as far as scene `to`; "own": a new chat with the empty browser. */
  play: async (id: string, to = 0) => {
    which = id; await until(() => row("Open my saved"));
    if (id === "own") { [...document.querySelectorAll<HTMLElement>("aside button")].find((b) => /^New chat/.test(b.textContent!.trim()))?.click(); await later(250); if (!document.getElementById("tz-panel-web")) dispatchEvent(new Event(BROWSE)); return; }
    const t = talks[id], r = row(t.title.slice(0, 20)); void play(id, to); if (r && r.getAttribute("aria-current") == null) r.click(); if (to > 0 && !document.getElementById("tz-panel-web")) setTimeout(() => { if (!document.getElementById("tz-panel-web")) dispatchEvent(new Event(BROWSE)); }, 260);
  },
};
