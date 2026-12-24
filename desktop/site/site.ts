import { CORD, RIBBON, silk, type View } from "./silk.ts";
import film from "./film.json";
import { app, from, idle, loops, newest, pairs, tasks, type Line } from "./numbers.ts";
import { dots, plan, tiles } from "./tiles.ts";

const $ = <T extends Element = HTMLElement>(s: string, e: ParentNode = document) => e.querySelector<T>(s)!, $$ = <T extends Element = HTMLElement>(s: string, e: ParentNode = document) => [...e.querySelectorAll<T>(s)];
const calm = matchMedia("(prefers-reduced-motion: reduce)"), root = document.documentElement, fit = (v: number) => Math.min(1, Math.max(0, v)), soft = (v: number) => { const t = fit(v); return t * t * (3 - 2 * t); };
$(".look").addEventListener("click", () => { if (root.dataset.look) delete root.dataset.look; else root.dataset.look = "light"; try { localStorage.setItem("look", root.dataset.look ?? "dark"); } catch { /* not kept then */ } });

const make = (tag: string, name = "", text = "") => Object.assign(document.createElement(tag), { className: name, textContent: text });
/** New words in the place of old ones; they roll in, unless they are the same. */
const say = (e: Element, text: string) => { if (e.textContent === text) return; e.textContent = text; e.classList.remove("roll"); void (e as HTMLElement).offsetWidth; e.classList.add("roll"); };

/** One of a few. The chosen one's ground slides to it; the arrows move, as in any tab list. */
function tabs(list: HTMLElement, pick: (b: HTMLButtonElement) => void, first: (b: HTMLButtonElement) => boolean) {
  const all = $$<HTMLButtonElement>("button", list), on = document.createElement("span"); on.className = "on"; list.prepend(on);
  const lay = (b = all.find((x) => x.ariaSelected === "true")!) => { on.style.cssText = `top:0;width:${b.offsetWidth}px;height:${b.offsetHeight}px;transform:translate(${b.offsetLeft}px,${b.offsetTop}px)`; };
  const choose = (b: HTMLButtonElement) => { for (const x of all) { x.ariaSelected = String(x === b); x.tabIndex = x === b ? 0 : -1; } lay(b); pick(b); };
  for (const b of all) b.addEventListener("click", () => choose(b));
  list.addEventListener("keydown", (e) => { const d = { ArrowRight: 1, ArrowLeft: -1 }[e.key]; if (!d) return; e.preventDefault(); const b = all[(all.indexOf(document.activeElement as HTMLButtonElement) + d + all.length) % all.length]; b.focus(); choose(b); });
  choose(all.find(first) ?? all[0]); new ResizeObserver(() => lay()).observe(list);
}

// getting it: one system, found out from the browser and changed in one place, for the app's file and the terminal's command alike
const RAW = "https://raw.githubusercontent.com/suwandre/tazuna/main/", APP = `https://github.com/suwandre/tazuna/releases/download/desktop-v${app}/tazuna_${app}_`, GUIDE = "https://github.com/suwandre/tazuna/blob/main/docs/GUIDE.md";
const OS: Record<string, { cmd: string; file: string; hint: string }> = {
  macOS: { cmd: `curl -fsSL ${RAW}install.sh | sh`, file: "aarch64.dmg", hint: `For Macs with Apple silicon. Apple has not signed it yet: <a href="${GUIDE}#desktop">how to open it</a>` },
  Windows: { cmd: `irm ${RAW}install.ps1 | iex`, file: "x64-setup.exe", hint: "The command is for PowerShell and needs Git for Windows." },
  Linux: { cmd: `curl -fsSL ${RAW}install.sh | sh`, file: "amd64.AppImage", hint: 'As an AppImage. <a href="https://github.com/suwandre/tazuna/releases">Packages for Debian and Fedora</a>' },
}, gets = $$(".get"), agent = navigator.userAgent;
const system = (os: string) => gets.forEach((g) => { const o = OS[os]; $<HTMLAnchorElement>(".app", g).href = APP + o.file; say($(".app span", g), `Download for ${os}`); say($(".os span", g), os); say($("code", g), o.cmd); const h = g.querySelector(".hint"); if (h) h.innerHTML = o.hint; $$(".pick li", g).forEach((l) => (l.ariaSelected = String(l.textContent === os))); });
for (const g of gets) {
  const open = $<HTMLButtonElement>(".os", g), list = $(".pick", g), copy = $<HTMLButtonElement>(".copy", g); list.append(...Object.keys(OS).map((os) => Object.assign(document.createElement("li"), { role: "option", tabIndex: -1, textContent: os })));
  const show = (on: boolean, back = true) => { list.hidden = !on; open.ariaExpanded = String(on); if (on) ($("[aria-selected=true]", list) as HTMLElement).focus({ preventScroll: true }); else if (back) open.focus({ preventScroll: true }); };
  open.addEventListener("click", () => show(list.hidden)); open.addEventListener("keydown", (e) => { if (e.key === "ArrowDown") { e.preventDefault(); show(true); } });
  list.addEventListener("click", (e) => { const l = (e.target as Element).closest("li"); if (l) { system(l.textContent!); show(false); } });
  list.addEventListener("keydown", (e) => { const all = $$("li", list), i = all.indexOf(document.activeElement as HTMLElement), to = { ArrowDown: (i + 1) % all.length, ArrowUp: (i + all.length - 1) % all.length, Home: 0, End: all.length - 1 }[e.key]; if (to !== undefined) all[to].focus(); else if (e.key === "Enter" || e.key === " ") all[i]?.click(); else if (e.key === "Escape") show(false); else if (e.key === "Tab") return show(false, false); else return; e.preventDefault(); });
  addEventListener("pointerdown", (e) => { if (!list.hidden && !list.contains(e.target as Node) && !open.contains(e.target as Node)) show(false, false); });
  let t = 0; const word = (w: string) => copy.replaceChildren(Object.assign(document.createElement("span"), { textContent: w }));
  copy.addEventListener("click", async () => { clearTimeout(t); const code = $("code", g); try { await navigator.clipboard.writeText(code.textContent!); word("Copied"); } catch { getSelection()?.selectAllChildren(code); word("Selected"); } t = window.setTimeout(() => word("Copy"), 1800); });
}
system(/Windows/.test(agent) ? "Windows" : /Linux/.test(agent) && !/Android/.test(agent) ? "Linux" : "macOS");
// (nobody installs it on a phone: there the page is sent to the computer instead)
const pocket = /iPhone|Android.*Mobile/.test(agent) && !!navigator.share; root.classList.toggle("pocket", pocket);
if (pocket) gets.forEach((g) => { const a = $<HTMLAnchorElement>(".app", g); say($("span", a), "Send it to your computer"); $("path", a).setAttribute("d", "M8 10V2M4.5 5.5 8 2l3.5 3.5M3 8.5v5h10v-5"); a.href = "#top"; a.addEventListener("click", (e) => { e.preventDefault(); navigator.share({ title: "tazuna", url: location.origin + location.pathname }).catch(() => {}); }); });

const times = (n: number) => (n >= 9.95 ? String(Math.round(n)) : n.toFixed(1).replace(".0", ""));

// memory: a pile of tiles for each tool, one tile for each tazuna
const piles = $(".piles"); let list = idle.mac, chosen = "OpenCode";
const heap = tiles($("canvas", piles), () => $$(".in", piles).map((e) => ({ box: e.getBoundingClientRect(), flat: innerWidth <= 760 })), (px) => $$(".in", piles).forEach((e, i) => e.style.setProperty("--tall", `${px[i].toFixed(1)}px`)));
const choose = (who: string) => { chosen = who; const i = list.findIndex(([w]) => w === who), [a, b] = $$(".says b"); $$("button", piles).forEach((b, k) => b.setAttribute("aria-pressed", String(k === i))); say(a, who); say(b, times(list[i][1] / list[0][1])); heap.choose(i); };
const pile = (system: string) => {
  list = idle[system]; const one = list[0][1]; say($(".memory .now"), String(one)); piles.querySelectorAll("button").forEach((b) => b.remove());
  piles.append(...list.map(([who, n]) => { const b = make("button") as HTMLButtonElement, box = make("span", "in"), name = make("span", "who", who); box.append(make("span", "x", times(n / one))); name.append(make("small", "", `${n} MiB`)); b.type = "button"; b.append(box, name); b.ariaLabel = `${who}: ${n} MiB, ${times(n / one)} tazunas`; for (const k of ["pointerenter", "focus", "click"]) b.addEventListener(k, () => choose(who)); return b; }));
  heap.count(list.map(([, n]) => n / one)); choose(chosen);
};
tabs($(".memory .tabs"), (b) => pile(b.dataset.on!), (b) => b.dataset.on === "mac");
piles.addEventListener("pointermove", (e) => { const r = piles.getBoundingClientRect(); if (e.pointerType === "mouse") heap.mouse(e.clientX - r.left, e.clientY - r.top); }); piles.addEventListener("pointerleave", () => heap.mouse(-999, -999));
// the mark stands whole for a moment; then, once the piles have their room on the screen, it comes apart into them
let soon = 0; const build = () => { clearTimeout(soon); soon = 0; piles.classList.add("up"); heap.build(); };
if (calm.matches) piles.classList.add("up"); else new IntersectionObserver(([e]) => { const part = e.intersectionRect.height / Math.min(e.boundingClientRect.height, innerHeight - 64); if (part > 0.1) heap.show(true); if (part > 0.94 || (part > 0.1 && e.boundingClientRect.top < 0)) soon ||= window.setTimeout(build, 240); else if (part > 0.5) soon ||= window.setTimeout(build, 1500); if (!e.isIntersecting && e.boundingClientRect.top > 0) { clearTimeout(soon); soon = 0; piles.classList.remove("up"); heap.show(false); } }, { threshold: [0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 0.95, 1] }).observe(piles);

// the tests: a dot for each, and which run it was under the pointer
const seenBy = plan(tasks), once = new IntersectionObserver((es) => es.forEach((e) => { if (e.isIntersecting) { once.unobserve(e.target); plays.get(e.target)?.(); } }), { threshold: 0.35 }), plays = new Map<Element, () => void>(), tag = make("div", "tag");
$(".five").append(...loops.map(([who, missed], i) => {
  const a = make("article"), c = document.createElement("canvas"), gone = seenBy.set(missed), n = gone.size; a.append(make("h3", "", who), make("p", "off", String(seenBy.total - n)), c, make("p", "q", n ? `missed ${n}` : "missed none")); c.role = "img"; c.ariaLabel = `${who}: ${seenBy.total - n} of ${seenBy.total} hidden tests passed.`;
  const d = dots(c, gone, !i); plays.set(c, () => setTimeout(d.play, i * 90)); once.observe(c);
  c.addEventListener("pointermove", (e) => { const at = d.at(e.offsetX, e.offsetY); if (at < 0) return void tag.remove(); const r = seenBy.of(at), out = Array.from({ length: r.tests }, (_, k) => gone.has(r.from + k)).filter(Boolean).length; tag.replaceChildren(make("b", "", `${r.task}, ${r.low ? "low" : "high"} effort`), `run ${r.run + 1}: ${r.tests - out} of ${r.tests} passed`); a.append(tag); tag.style.cssText = `left:${Math.min(Math.max(e.offsetX, 70), c.clientWidth - 70)}px;top:${c.offsetTop + e.offsetY}px`; }); c.addEventListener("pointerleave", () => tag.remove());
  return a;
}));
const most = (k: 1 | 2 | 3) => Math.max(...newest.map((r) => r[k])), rule = (v: number, k: 1 | 2 | 3) => `<i class="bar" style="width:${((v / most(k)) * 100).toFixed(1)}%"></i>`;
$(".again tbody").innerHTML = newest.map((r) => `<tr><th scope="row">${r[0]}</th><td>$${r[1].toFixed(4)}${rule(r[1], 1)}</td><td>${r[2]} min${rule(r[2], 2)}</td><td>${r[3]}${rule(r[3], 3)}</td></tr>`).join("");

// coming from another tool: the same measurements, for the one you use
const show = (n: number, unit: string) => (unit === "$" ? `$${n < 1 ? n.toFixed(4) : n.toFixed(2)}` : `${n >= 1000 ? n.toLocaleString("en") : n}${unit && `<small>${unit}</small>`}`), word = ([, us, they, , how]: Line, who: string) => ({ less: `${times(they / us)} times less`, faster: `${times(they / us)} times faster`, off: `${Math.round((1 - us / they) * 100)}% less`, more: `${us - they} more`, level: "level", them: `${who} is ahead` })[how];
const kinds = $(".from .tabs"); kinds.append(...Object.keys(from).map((who) => Object.assign(make("button", "", who), { role: "tab" })));
tabs(kinds, (b) => { const who = b.textContent!, { lines, note } = from[who]; say($(".whom b"), who); $(".from thead .them").textContent = who; $(".from tbody").innerHTML = lines.map((l, i) => `<tr style="--i:${i}"><th scope="row">${l[0]}</th><td>${show(l[1], l[3])}</td><td class="them">${show(l[2], l[3])}</td><td class="${l[4] === "level" ? "level" : l[4] === "them" ? "ahead" : ""}">${word(l, who)}</td></tr>`).join(""); $(".from .fine").innerHTML = `${note} <a href="https://github.com/suwandre/tazuna/tree/main/bench">How it was measured</a>`; }, (b) => b.textContent === "Claude Code");

// what the threads are doing, from where the page is: at first a loose sheet gathered at the terminal, then a cord behind the device, loose again at the end
const ride = $(".ride"), steps = $(".steps"), device = $(".device"), glass = $(".glass"), bar = $("header"), last = $(".last");
const view = (): View => {
  const w = innerWidth, h = innerHeight, small = w < 1001, g = (p: number[], dy: number) => p.map((v, i) => (i % 2 ? v * h + dy : v * w)), at = glass.getBoundingClientRect(), base = { wide: [h * 0.4, h * 0.1, h * 0.6] as [number, number, number], cord: [at.top + at.height / 2, small ? 9 : 14, 5] as [number, number, number] };
  const end = last.getBoundingClientRect().top, out = ride.getBoundingClientRect().bottom, t = soft(scrollY / (small ? steps.offsetTop : h * 0.9));
  if (end < h) return { ...base, a: RIBBON, b: RIBBON, t: 0, alpha: soft((h * (small ? 0.6 : 0.8) - end) / (h * 0.55)), guide: g(small ? [1.4, 0.0, 0.5, 0.05, 0.6, 0.5, -0.4, 0.3] : [1.12, -0.1, 0.62, -0.1, 0.58, 0.72, -0.12, 0.34], end * 0.9) };
  const tie = [at.left + at.width * (small ? 0.9 : 0.6), at.top + 40];
  return { ...base, wide: small ? [h * 0.2, h * 0.09, h * 0.05] : [h * 0.46, h * 0.13, h * 0.07], a: RIBBON, b: CORD, t, alpha: soft(out / (h * 0.5)) * (1 - 0.35 * Math.sin(Math.PI * t)), guide: [...g(small ? [-0.4, 0.05, 0.35, -0.22, 2.2, 0.06] : [-0.14, 0.02, 0.36, -0.3, 0.94, -0.08], -scrollY * 0.4), ...tie] };
};
const free = (e: PointerEvent) => e.button === 0 && e.pointerType === "mouse" && !(e.target as Element).closest?.("a, button, code, p, .get, .glass, header") && !!(e.target as Element).closest?.(".ride, .last");
const reins = silk($("canvas"), view, (e) => { if (!free(e)) return false; root.classList.add("pulled"); return true; }); if (!reins.ok) root.classList.add("plain");

// the conversation: which place it is at, by how far its words have been scrolled
const lines = $$(".steps li"), span = () => steps.offsetHeight - innerHeight, start = () => steps.getBoundingClientRect().top + scrollY; let at = 0;
const follow = () => { bar.classList.toggle("on", scrollY > innerHeight * 0.3); steps.classList.toggle("not-yet", steps.getBoundingClientRect().top > innerHeight * (innerWidth < 1001 ? 0.7 : 0.2)); const k = fit((scrollY - start()) / span()) * 3, n = Math.min(2, Math.floor(k)); lines[n].style.setProperty("--gone", String(fit(k - n))); if (n !== at) { at = n; device.dataset.at = String(n); lines.forEach((s, i) => s.classList.toggle("now", i === n)); reins.pluck(innerHeight * 0.07); } };
addEventListener("scroll", follow, { passive: true }); follow();
lines.forEach((s, i) => s.addEventListener("click", () => scrollTo({ top: start() + span() * ((i + 0.4) / 3) })));

// the terminal: a recording of the real one (film.mjs). It runs up to its question and waits; the visitor's answer decides how it ends
type Reel = number[][]; const reel = film as unknown as { ask: Reel; yes: Reel; no: Reel; lines: string[] }, pre = $(".term pre"), ask = $(".ask"), saying = $(".ask p"), buttons = $(".ask span"); let take = 0, waits = false;
const draw = (f: number[]) => { for (let i = 1; i < f.length; i += 2) pre.children[f[i]].innerHTML = reel.lines[f[i + 1]]; };
const seenNow = () => { const r = glass.getBoundingClientRect(); return !document.hidden && at === 0 && r.bottom > 80 && r.top < innerHeight - 60; };
/** Plays a part; it stands still while nobody can see it, and stops when another part begins. */
const play = async (part: Reel, on: (i: number) => void = () => {}) => { const me = ++take; if (calm.matches) { part.forEach(draw); return true; } for (const [i, f] of part.entries()) { await wait(f[0]); while (me === take && !seenNow()) await wait(300); if (me !== take) return false; draw(f); on(i); } return me === take; };
const button = (name: string, key: string, words: string, go: () => void) => { const b = make("button", `btn ${name}`, words) as HTMLButtonElement; b.type = "button"; if (key) b.append(make("kbd", "", key)); b.addEventListener("click", go); return b; };
const question = () => { waits = true; saying.textContent = "It wants to rewrite your branch."; buttons.replaceChildren(button("line", "n", "Decline", () => void answer(false)), button("full", "y", "Allow", () => void answer(true))); ask.classList.add("on"); reins.send(-1); };
const answer = async (yes: boolean) => { if (!waits) return; waits = false; ask.classList.remove("on"); reins.send(1); if (!(await play(yes ? reel.yes : reel.no))) return; saying.textContent = yes ? "Pushed, because you said yes." : "Not pushed, because you said no."; buttons.replaceChildren(button("line", "", "Play it again", () => void begin())); ask.classList.add("on"); };
const begin = async () => { waits = false; ask.classList.remove("on"); if (!calm.matches) pre.querySelectorAll("div").forEach((d) => (d.innerHTML = "")); const sent = reel.ask.findIndex((f) => f[0] > 250 && reel.ask.indexOf(f) > 20); if (await play(reel.ask, (i) => { if (i === sent) reins.send(1); })) { await wait(calm.matches ? 0 : 500); question(); } };
addEventListener("keydown", (e) => { if (waits && !e.metaKey && !e.ctrlKey && !e.altKey && (e.key === "y" || e.key === "n") && seenNow() && !(e.target as Element).closest?.("[role=listbox]")) void answer(e.key === "y"); });

// what the three numbers mean, small
$(".gone").append(...loops.map(([, m]) => { const s = make("s"); s.append(...Array.from({ length: m.reduce((n, x) => n + x[3], 0) }, (_, i) => { const u = make("u"); u.style.setProperty("--i", String(i)); return u; })); return s; }));
$(".tens").append(...Array.from({ length: 11 }, (_, i) => { const s = make("s"); s.style.setProperty("--i", String(i)); return s; }));

$(".pairs").innerHTML = pairs.map(([what, us, cc, a, b]) => `<article class="pair"><h3>${what}</h3><p class="off"><span>${Math.round((1 - us / cc) * 100)}</span><small>%</small></p><dl><div><dt>tazuna</dt><dd>$${us.toFixed(2)}</dd><i class="bar" style="width:${((us / cc) * 100).toFixed(1)}%"></i></div><div><dt>Claude Code</dt><dd>$${cc.toFixed(2)}</dd><i class="bar"></i></div></dl><p class="q">Judged <b>${a.toFixed(2)}</b> and ${b.toFixed(2)} of 10</p></article>`).join("");

// what happens in the cards, once each time they come into view
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms)), NAMES = ["GLM", "Kimi", "Qwen", "Gemini", "Claude Opus", "DeepSeek", "GPT", "Mistral", "Grok", "MiniMax", "your own computer", "GLM", "Kimi", "Qwen"], wheel = $(".wheel ul");
wheel.replaceChildren(...NAMES.map((n) => Object.assign(document.createElement("li"), { textContent: n })));
const mid = () => (wheel.clientHeight - 52) / 2, turn = (i: number, ms: number) => { [...wheel.children].forEach((l, k) => { l.classList.toggle("on", k === i); (l as HTMLElement).style.cssText = `transform:translateY(${mid() - i * 52}px);transition:transform ${ms}ms cubic-bezier(.3,1.2,.4,1),color .4s`; }); }; turn(4, 0);
const PLAY: Record<string, (c: HTMLElement, on: () => boolean) => Promise<void>> = {
  models: async (_, on) => { let i = 4; while (on()) { await wait(1500); if (!on()) break; i = i >= 10 ? 4 : i + 1; turn(i, i === 4 ? 900 : 520); } },
  checks: async (c) => { const p = $$(".show p", c); p.forEach((x) => x.classList.add("off-yet")); for (const [i, x] of p.entries()) { await wait(i === 1 || i === 3 ? 900 : 420); x.classList.remove("off-yet"); } },
  recall: async (c) => { const p = $$(".show p", c); p.forEach((x) => x.classList.add("off-yet")); for (const x of p) { await wait(500); x.classList.remove("off-yet"); await wait(500); } },
  clock: async (c) => { const l = $$("li", c); l.forEach((x) => x.classList.remove("did")); for (const x of l.slice(0, 5)) { await wait(330); x.classList.add("did"); } },
};
const live = new Set<Element>(), stage = new IntersectionObserver((es) => es.forEach((e) => { const c = e.target as HTMLElement; if (!e.isIntersecting) return void live.delete(c); if (live.has(c)) return; live.add(c); void PLAY[c.dataset.play!](c, () => live.has(c)); }), { threshold: 0.5 });
if (calm.matches) $$(".auto li").slice(0, 5).forEach((l) => l.classList.add("did")); else $$("[data-play]").forEach((c) => stage.observe(c));
const MODE: Record<string, [string, string][]> = { plan: [["no", "Not yet, only a plan"], ["no", "Not yet, only a plan"]], ask: [["asks", "Asks you"], ["asks", "Asks you"]], auto: [["does", "Does it"], ["asks", "Asks you"]], full: [["does", "Does it"], ["does", "Does it"]] };
tabs($(".modes .tabs"), (b) => $$(".modes p b").forEach((e, i) => { [e.dataset.is, e.textContent] = MODE[b.dataset.mode!][i]; }), (b) => b.dataset.mode === "auto");
$(".grid").addEventListener("pointermove", (e) => $$(".card").forEach((c) => { const r = c.getBoundingClientRect(); c.style.setProperty("--x", `${(e as PointerEvent).clientX - r.left}px`); c.style.setProperty("--y", `${(e as PointerEvent).clientY - r.top}px`); }), { passive: true });

const seen = new IntersectionObserver((es) => es.forEach((e) => e.isIntersecting && (e.target.classList.add(e.target.classList.contains("come") ? "came" : "seen"), seen.unobserve(e.target))), { threshold: 0.15 });
$$(".top > *, .pair, .card, .cost .fine, .tests .fine, .again > *, .from h2, .last .lead, .last .get").forEach((e, i) => { if (e.getBoundingClientRect().top < innerHeight) return; e.classList.add("come"); if (e.matches(".pair, .card")) e.style.transitionDelay = `${(i % 4) * 60}ms`; seen.observe(e); }); seen.observe($(".pairs"));
void begin();
