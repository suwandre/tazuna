import { RIBBON, silk, type View } from "./silk.ts";
import film from "./film.json";
import { app, before, beside, from, idle, loops, NEEDS, newest, pairs, pc, tasks, type Line, type System } from "./numbers.ts";
import { dots, plan, tiles } from "./tiles.ts";

const $ = <T extends Element = HTMLElement>(s: string, e: ParentNode = document) => e.querySelector<T>(s)!, $$ = <T extends Element = HTMLElement>(s: string, e: ParentNode = document) => [...e.querySelectorAll<T>(s)];
const calm = matchMedia("(prefers-reduced-motion: reduce)"), root = document.documentElement, fit = (v: number) => Math.min(1, Math.max(0, v)), soft = (v: number) => { const t = fit(v); return t * t * (3 - 2 * t); };
$(".look").addEventListener("click", () => { if (root.dataset.look) delete root.dataset.look; else root.dataset.look = "light"; try { localStorage.setItem("look", root.dataset.look ?? "dark"); } catch { /* not kept then */ } });

const make = (tag: string, name = "", text = "") => Object.assign(document.createElement(tag), { className: name, textContent: text });
/** New words in the place of old ones; they roll in, unless they are the same. */
const say = (e: Element, text: string) => { if (e.textContent === text) return; e.textContent = text; e.classList.remove("roll"); void (e as HTMLElement).offsetWidth; e.classList.add("roll"); };

const wait = (ms: number) => new Promise((r) => setTimeout(r, ms)), times = (n: number) => (n >= 9.95 ? String(Math.round(n)) : n.toFixed(1).replace(".0", ""));
/** The first number in some words counts up to what it is. */
const rise = (e: Element, after = 0, ms = 1100) => { const [, a, n, b] = e.textContent!.match(/^(\D*)(\d+)(.*)$/)!; if (calm.matches) return; const from = performance.now() + after, step = (now: number) => { const t = fit((now - from) / ms); e.textContent = a + Math.round(+n * (1 - (1 - t) ** 3)) + b; if (t < 1) requestAnimationFrame(step); }; step(0); };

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
}, gets = $$(".get:not(.small)"), apps = $$<HTMLAnchorElement>(".get .app"), agent = navigator.userAgent;
const system = (os: string) => { apps.forEach((a) => { a.href = APP + OS[os].file; say($("span", a), `Download for ${os}`); }); gets.forEach((g) => { const o = OS[os]; say($(".os span", g), os); say($("code", g), o.cmd); const h = g.querySelector(".hint"); if (h) h.innerHTML = o.hint; $$(".pick li", g).forEach((l) => (l.ariaSelected = String(l.textContent === os))); }); };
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
const mine: System = /Windows/.test(agent) ? "Windows" : /Linux/.test(agent) && !/Android/.test(agent) ? "Linux" : "macOS"; system(mine);
// (nobody installs it on a phone: there the page is sent to the computer instead)
const pocket = /iPhone|Android.*Mobile/.test(agent) && !!navigator.share; root.classList.toggle("pocket", pocket);
if (pocket) apps.forEach((a) => { say($("span", a), "Send it to your computer"); $("path", a).setAttribute("d", "M8 10V2M4.5 5.5 8 2l3.5 3.5M3 8.5v5h10v-5"); a.href = "#top"; a.addEventListener("click", (e) => { e.preventDefault(); navigator.share({ title: "tazuna", url: location.origin + location.pathname }).catch(() => {}); }); });


// memory: a pile of tiles for each tool, one tile for each tazuna
const piles = $(".piles"); let list = idle.macOS.list, chosen = "OpenCode";
const heap = tiles($("canvas", piles), () => $$(".in", piles).map((e) => ({ box: e.getBoundingClientRect(), flat: innerWidth <= 760 })), (px) => $$(".in", piles).forEach((e, i) => e.style.setProperty("--tall", `${px[i].toFixed(1)}px`)));
const choose = (who: string) => { chosen = who; const i = list.findIndex(([w]) => w === who), [a, b] = $$(".says b"); $$("button", piles).forEach((b, k) => b.setAttribute("aria-pressed", String(k === i))); say(a, who); say(b, times(list[i][1] / list[0][1])); heap.choose(i); };
const pile = (system: System) => {
  ({ list } = idle[system]); piles.style.setProperty("--n", String(list.length)); if (!list.some(([w]) => w === chosen)) chosen = "OpenCode"; $(".lowest").textContent = `Lowest in ${idle[system].first} of 17 measurements on ${system}.`; $(".which").textContent = system === "Windows" ? "tazuna 0.9.0, December 2026" : "tazuna 0.4.24, December 2026"; $<HTMLAnchorElement>(".memory .fine a").href = `https://github.com/suwandre/tazuna/blob/main/${system === "Windows" ? "bench/PC.md#090-round-windows-2026-12-23" : "docs/PC-0424.md"}`; const one = list[0][1]; say($(".memory .now"), String(one)); piles.querySelectorAll("button").forEach((b) => b.remove());
  piles.append(...list.map(([who, n]) => { const b = make("button") as HTMLButtonElement, box = make("span", "in"), name = make("span", "who", who); box.append(make("span", "x", times(n / one))); name.append(make("small", "", `${n} MiB`)); b.type = "button"; b.append(box, name); b.ariaLabel = `${who}: ${n} MiB, ${times(n / one)} tazunas`; for (const k of ["pointerenter", "focus", "click"]) b.addEventListener(k, () => choose(who)); return b; }));
  heap.count(list.map(([, n]) => n / one)); choose(chosen);
};
tabs($(".memory .tabs"), (b) => pile(b.textContent as System), (b) => b.textContent === mine);
piles.addEventListener("pointermove", (e) => { const r = piles.getBoundingClientRect(); if (e.pointerType === "mouse") heap.mouse(e.clientX - r.left, e.clientY - r.top); }); piles.addEventListener("pointerleave", () => heap.mouse(-999, -999));
// the mark stands whole for a moment; then, once the piles have their room on the screen, it comes apart into them
let soon = 0; const build = () => { clearTimeout(soon); soon = 0; piles.classList.add("up"); heap.build(); };
if (calm.matches) piles.classList.add("up"); else new IntersectionObserver(([e]) => { const part = e.intersectionRect.height / Math.min(e.boundingClientRect.height, innerHeight - 64); if (part > 0.1) heap.show(true); if (part > 0.94 || (part > 0.1 && e.boundingClientRect.top < 0)) soon ||= window.setTimeout(build, 240); else if (part > 0.5) soon ||= window.setTimeout(build, 1500); if (!e.isIntersecting && e.boundingClientRect.top > 0) { clearTimeout(soon); soon = 0; piles.classList.remove("up"); heap.show(false); } }, { threshold: [0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 0.95, 1] }).observe(piles);

// the tests: a dot for each, and which run it was under the pointer
const seenBy = plan(tasks), once = new IntersectionObserver((es) => es.forEach((e) => { if (e.isIntersecting) { once.unobserve(e.target); plays.get(e.target)?.(); } }), { threshold: 0.35 }), plays = new Map<Element, () => void>(), tag = make("div", "tag");
$(".five").append(...loops.map(([who, missed], i) => {
  const a = make("article"), c = document.createElement("canvas"), gone = seenBy.set(missed), n = gone.size; a.append(make("h3", "", who), make("p", "off", String(seenBy.total - n)), c, make("p", "q", n ? `missed ${n}` : "missed none")); c.role = "img"; c.ariaLabel = `${who}: ${seenBy.total - n} of ${seenBy.total} hidden tests passed.`;
  const d = dots(c, gone, !i); plays.set(c, () => { setTimeout(d.play, i * 90); rise($(".off", a), i * 90, 1300); }); once.observe(c);
  c.addEventListener("pointermove", (e) => { const at = d.at(e.offsetX, e.offsetY); if (at < 0) return void tag.remove(); const r = seenBy.of(at), out = Array.from({ length: r.tests }, (_, k) => gone.has(r.from + k)).filter(Boolean).length; tag.replaceChildren(make("b", "", `${r.task}, ${r.low ? "low" : "high"} effort`), `run ${r.run + 1}: ${r.tests - out} of ${r.tests} passed`); a.append(tag); tag.style.cssText = `left:${Math.min(Math.max(e.offsetX, 70), c.clientWidth - 70)}px;top:${c.offsetTop + e.offsetY}px`; }); c.addEventListener("pointerleave", () => tag.remove());
  return a;
}));
const bars = (at: Element, rows: [string, number][], show: (n: number) => string, words: string) => { const top = Math.max(...rows.map(([, n]) => n)); $("ol", at).innerHTML = rows.map(([who, n], i) => `<li style="--i:${i}">${who}<span>${show(n)}</span><i style="width:${((n / top) * 100).toFixed(1)}%"></i></li>`).join(""); $("p", at).textContent = words; };
bars($$(".bars")[0], newest.map(([who, n]) => [who, n]), (n) => `$${n.toFixed(4)}`, `${Math.round((1 - newest[0][1] / newest[2][1]) * 100)}% below OMP. All three solved 35 or 36 of 40. Counting every task the same, pi is level.`); bars($$(".bars")[1], before, (n) => `$${n.toFixed(2)}`, `The lowest bill of the five, ${Math.round((1 - before[0][1] / before[4][1]) * 100)}% below OMP.`);

// coming from another tool: the same measurements, for the one you use
const show = (n: number, unit: string, how?: string) => (how === "score" && !unit ? n.toFixed(2) : unit === "$" ? `$${n < 1 ? n.toFixed(4) : n.toFixed(2)}` : `${n >= 1000 ? n.toLocaleString("en") : n}${unit && `<small>${unit}</small>`}`);
/** Who is ahead, and by how much: [how it looks, the words]. */
const said = ([, us, they, , how, most]: Line, who: string): [string, string] => {
  if (us === they) return ["level", "Level"]; const up = how === "count" || how === "score"; if (up ? us < they : us > they) return ["ahead", `${who} ahead${how === "count" ? ` by ${they - us}` : ""}`];
  if (up) return ["", how === "count" ? `Ahead by ${us - they}` : "Ahead"]; const n = they / us; return ["", how === "share" || n < 2 ? `${most || how !== "share" ? "Up to " : ""}${Math.round((1 - us / they) * 100)}% less` : `Up to ${times(n)}x ${how}`];
};
const rows = (at: Element, lines: Line[], who: string) => { at.innerHTML = lines.map((l, i) => { const [look, words] = said(l, who); return `<tr style="--i:${i}"><th scope="row">${l[0]}</th><td>${show(l[1], l[3], l[4])}</td><td class="them">${show(l[2], l[3], l[4])}</td><td class="${look}">${words}</td></tr>`; }).join(""); };
let tool = "Claude Code", on: System = mine;
const needs = () => { const us = pc[on].tazuna, they = pc[on][tool]; if (they) rows($(".needs"), NEEDS.flatMap(([what, unit, how], i): Line[] => (us[i] && they[i] ? [[what, us[i]!, they[i]!, unit, how]] : [])), tool); else $(".needs").innerHTML = `<tr><th scope="row" colspan="4">${tool} was not in the round on ${on}.</th></tr>`;
  $(".notes p").textContent = `${tool === "Claude Code" ? `Use your own Claude plan: Claude models run through the official claude CLI, so memory at work is then about Claude Code's own, ${beside[on]} MiB after 100 turns. The numbers for your computer are from tazuna's own loop.` : from[tool].note}${on === "Windows" ? " Windows was measured with tazuna 0.9.0, macOS and Linux with 0.4.24." : ""}`; };
tabs($(".part .tabs"), (b) => { on = b.textContent as System; needs(); }, (b) => b.textContent === mine);
const kinds = $(".from > .tabs"); kinds.append(...Object.keys(from).map((who) => Object.assign(make("button", "", who), { role: "tab" })));
tabs(kinds, (b) => { tool = b.textContent!; say($(".whom b"), tool); $(".from thead .them").textContent = tool; rows($(".does"), from[tool].work, tool); needs(); }, (b) => b.textContent === "Claude Code");

// what the threads are doing, from where the page is: a loose sheet gathered at the terminal, then behind the three places, and loose again at the end
const ride = $(".ride"), glass = $(".glass"), bar = $("header"), set = $(".set"), last = $(".last");
const view = (): View => {
  const w = innerWidth, h = innerHeight, small = w < 1001, g = (p: number[], dy: number) => p.map((v, i) => (i % 2 ? v * h + dy : v * w)), base = { a: RIBBON, b: RIBBON, t: 0, wide: [h * 0.4, h * 0.1, h * 0.6] as [number, number, number] };
  const end = last.getBoundingClientRect().top; if (end < h) return { ...base, alpha: soft((h * (small ? 0.6 : 0.8) - end) / (h * 0.55)), guide: g(small ? [1.4, 0.0, 0.5, 0.05, 0.6, 0.5, -0.4, 0.3] : [1.12, -0.1, 0.62, -0.1, 0.58, 0.72, -0.12, 0.34], end * 0.9) };
  const three = set.getBoundingClientRect(); if (three.top < h && three.bottom > 0) { const y = three.top, H = three.height; return { ...base, wide: small ? [H * 0.16, H * 0.14, H * 0.2] : [H * 0.3, H * 0.19, H * 0.34], alpha: 0.85 * soft((h - three.top) / (h * 0.5)) * soft(three.bottom / (h * 0.35)), guide: small ? [-0.7 * w, y + H * 0.5, w * 0.4, y + H * 1.1, w * 0.5, y - H * 0.3, w * 1.8, y + H * 0.3] : [-0.08 * w, y + H * 0.6, w * 0.3, y + H * 1.16, w * 0.5, y - H * 0.42, w * 1.1, y + H * 0.2] }; }
  const at = glass.getBoundingClientRect(), out = ride.getBoundingClientRect().bottom;
  return { ...base, wide: small ? [h * 0.2, h * 0.09, h * 0.05] : [h * 0.46, h * 0.13, h * 0.07], alpha: soft(out / (h * 0.6)), guide: [...g(small ? [-0.4, 0.05, 0.35, -0.22, 2.2, 0.06] : [-0.14, 0.02, 0.36, -0.3, 0.94, -0.08], -scrollY * 0.4), at.left + at.width * (small ? 0.9 : 0.6), at.top + 40] };
};
const free = (e: PointerEvent) => e.button === 0 && e.pointerType === "mouse" && !(e.target as Element).closest?.("a, button, code, p, .get, .glass, header") && !!(e.target as Element).closest?.(".ride, .last");
const reins = silk($("canvas"), view, (e) => { if (!free(e)) return false; root.classList.add("pulled"); return true; }); if (!reins.ok) root.classList.add("plain");

// the headline's last word: the mark opens to it by itself, once; a click closes it and it opens again, with what the name means beside it
const h1 = $("h1"), word = $(".word"), means = $(".means"); let hush = 0, soon2 = 0; new ResizeObserver(([e]) => word.style.setProperty("--wide", `${e.contentRect.width}px`)).observe($("b", word));
const tell = () => { means.classList.add("on"); clearTimeout(hush); hush = window.setTimeout(() => means.classList.remove("on"), 5600); };
const unroll = () => { h1.classList.add("out"); reins.send(1); clearTimeout(soon2); soon2 = window.setTimeout(tell, 820); };
if (calm.matches) h1.classList.add("out"); else soon2 = window.setTimeout(unroll, 2100);
word.addEventListener("click", () => { if (calm.matches) return tell(); if (!h1.classList.contains("out")) return unroll(); h1.classList.remove("out"); means.classList.remove("on"); clearTimeout(soon2); soon2 = window.setTimeout(unroll, 1500); });

// what the three numbers mean, in small squares, and the numbers count along
const cell = (name: string, i = 0) => { const s = make("s", name); s.style.setProperty("--i", String(i)); return s; }, some = (n: number, name: string) => Array.from({ length: n }, (_, i) => cell(name, i)), group = (...c: HTMLElement[]) => { const e = make("em"); e.append(...c); return e; };
$(".cents").append(...some(73, ""), ...some(27, "v")); $(".gone").append(group(...some(5, "o")), ...loops.slice(1).map(([, m]) => group(...some(m.reduce((n, x) => n + x[3], 0), "x")))); $(".tens").append(group(cell("v")), group(...some(21, "n")));
$$(".why b").forEach((b) => rise(b, 950, 1150));

/** What stands under a picture: one after the other by itself, each as long as its line takes, until the visitor picks one. It rests while nobody
 *  sees it, and while the pointer is on it. */
function ways(part: Element, over: Element, ms: number, pick: (i: number, picked: boolean) => void) {
  const list = $(".ways", part), all = $$<HTMLButtonElement>("button", list); let at = 0, near = false, held = false; list.style.setProperty("--ms", `${ms}ms`);
  const mark = () => all.forEach((b, k) => { b.classList.toggle("now", k === at); b.ariaPressed = String(k === at); }), go = (i: number, picked = false) => { at = i; mark(); if (picked) list.classList.add("mine"); pick(i, picked); }, rest = () => list.classList.toggle("still", !near || held);
  all.forEach((b, i) => { $("span", b).dataset.name = $("b", b).textContent!; b.addEventListener("click", () => go(i, true)); }); list.addEventListener("animationend", (e) => { if (e.animationName === "pass") go((at + 1) % all.length); });
  new IntersectionObserver(([e]) => { near = e.isIntersecting; rest(); }, { threshold: 0.4 }).observe(over); for (const e of [list, over]) { e.addEventListener("pointerenter", (x) => { held = (x as PointerEvent).pointerType === "mouse"; rest(); }); e.addEventListener("pointerleave", () => { held = false; rest(); }); }
  rest(); go(0); return { go, next: () => go((at + 1) % all.length, true), /** It was moved by other means: this one is it now. */ is(i: number) { at = i; list.classList.add("mine"); mark(); } };
}

// the terminal: a recording of the real one (film.mjs). It runs up to its question and waits; the visitor's answer decides how it ends
type Reel = number[][]; const reel = film as unknown as { ask: Reel; yes: Reel; no: Reel; lines: string[] }, pre = $(".glass pre"), ask = $(".ask"), saying = $(".ask p"), buttons = $(".ask span"); let take = 0, waits = false;
const draw = (f: number[], on: Element = pre, lines = reel.lines) => { for (let i = 1; i < f.length; i += 2) on.children[f[i]].innerHTML = lines[f[i + 1]]; };
const inSight = (e: Element) => { const r = e.getBoundingClientRect(); return !document.hidden && r.bottom > 80 && r.top < innerHeight - 60; }, seenNow = () => inSight(glass);
/** Plays a part; it stands still while nobody can see it, and stops when another part begins. */
const play = async (part: Reel, on: (i: number) => void = () => {}) => { const me = ++take; if (calm.matches) { part.forEach((f) => draw(f)); return true; } for (const [i, f] of part.entries()) { await wait(f[0]); while (me === take && !seenNow()) await wait(300); if (me !== take) return false; draw(f); on(i); } return me === take; };
const button = (name: string, key: string, words: string, go: () => void) => { const b = make("button", `btn ${name}`, words) as HTMLButtonElement; b.type = "button"; if (key) b.append(make("kbd", "", key)); b.addEventListener("click", go); return b; };
const question = () => { waits = true; saying.textContent = "It wants to rewrite your branch."; buttons.replaceChildren(button("line", "n", "Decline", () => void answer(false)), button("full", "y", "Allow", () => void answer(true))); ask.classList.add("on"); reins.send(-1); };
const answer = async (yes: boolean) => { if (!waits) return; waits = false; ask.classList.remove("on"); reins.send(1); if (!(await play(yes ? reel.yes : reel.no))) return; saying.textContent = yes ? "Pushed, because you said yes." : "Not pushed, because you said no."; buttons.replaceChildren(button("line", "", "Play it again", () => void begin())); ask.classList.add("on"); };
const begin = async () => { waits = false; ask.classList.remove("on"); if (!calm.matches) pre.querySelectorAll("div").forEach((d) => (d.innerHTML = "")); if (await play(reel.ask)) { await wait(calm.matches ? 0 : 500); question(); } };
addEventListener("keydown", (e) => { if (waits && !e.metaKey && !e.ctrlKey && !e.altKey && (e.key === "y" || e.key === "n") && seenNow() && !(e.target as Element).closest?.("[role=listbox]")) void answer(e.key === "y"); });

// its two views: both recordings run side by side, one lying on the other, and the seam between them shows more of the one or the other
const both = $(".both"), zen = $(".zen"), pit = $(".pit"), seam = $(".seam"), split = (n: number) => { both.style.setProperty("--seam", String(n)); seam.ariaValueNow = String(Math.round(n)); }, pulled = (n: number) => { split(n); sight.is(n < 50 ? 1 : 0); }; let run = 0, done = true, twin: { zen: Reel; cockpit: Reel; lines: string[] } | undefined;
const roll = async () => {
  if (!twin) return; const me = ++run, two = twin; done = false; let t = 0;
  const all = ([["zen", zen], ["cockpit", pit]] as const).flatMap(([k, on]) => { let at = 900; return two[k].map((f, i) => ({ at: i ? (at += f[0] * 1.3) : 0, f, on })); }).sort((a, b) => a.at - b.at);
  for (const x of all) { if (!calm.matches && x.at > t) { await wait(x.at - t); t = x.at; while (me === run && !inSight(both)) await wait(300); } if (me !== run) return; draw(x.f, x.on, two.lines); } done = true;
};
const sight = ways($(".views"), both, 8600, (i, picked) => { split(i ? 0 : 100); if (!picked || done) void roll(); });
new IntersectionObserver((es, o) => { if (!es.some((e) => e.isIntersecting)) return; o.disconnect(); void import("./views.json").then((m) => { twin = m.default as unknown as typeof twin; zen.replaceChildren(...Array.from({ length: 30 }, () => make("div"))); void roll(); }); }, { rootMargin: "900px" }).observe(both);
seam.addEventListener("pointerdown", (e) => { const r = both.getBoundingClientRect(), from = e.clientX; let far = false; seam.setPointerCapture(e.pointerId); const move = (x: PointerEvent) => { if (!far && Math.abs(x.clientX - from) < 4) return; far = true; both.classList.add("pulled"); const n = fit((x.clientX - r.left) / r.width) * 100; pulled(n); }, up = () => { seam.removeEventListener("pointermove", move); both.classList.remove("pulled"); if (!far) sight.next(); }; seam.addEventListener("pointermove", move); seam.addEventListener("pointerup", up, { once: true }); });
seam.addEventListener("keydown", (e) => { const d = { ArrowLeft: -10, ArrowRight: 10 }[e.key]; if (d) { e.preventDefault(); pulled(Math.min(100, Math.max(0, Number(seam.ariaValueNow) + d))); } else if (e.key === "Enter" || e.key === " ") { e.preventDefault(); sight.next(); } });
addEventListener("keydown", (e) => { if (e.ctrlKey && e.key === "t" && inSight(both)) { e.preventDefault(); sight.next(); } });

// the window and the three places
const pics = $$(".window figure"), shows = ways($(".app-part"), $(".window"), 5600, (i) => pics.forEach((p, k) => p.classList.toggle("on", k === i))); $(".window").addEventListener("click", () => shows.next());
ways($(".trio"), set, 5200, (i) => { if (set.dataset.at === String(i)) return; set.dataset.at = String(i); if (inSight(set)) reins.send(1); });
const tilt = $(".tilt"), pane = $(".window"), follow = () => { bar.classList.toggle("on", scrollY > innerHeight * 0.3); if (calm.matches) return; const top = tilt.getBoundingClientRect().top; if (top < innerHeight * 1.2 && top > -innerHeight) pane.style.setProperty("--lean", (1 - soft((innerHeight - top) / (innerHeight * 0.72))).toFixed(3)); };
addEventListener("scroll", follow, { passive: true }); follow();

$(".pairs").innerHTML = pairs.map(([what, us, cc, a, b]) => `<article class="pair"><h3>${what}</h3><p class="off"><span>${Math.round((1 - us / cc) * 100)}</span><small>%</small></p><dl><div><dt>tazuna</dt><dd>$${us.toFixed(2)}</dd><i class="bar" style="width:${((us / cc) * 100).toFixed(1)}%"></i></div><div><dt>Claude Code</dt><dd>$${cc.toFixed(2)}</dd><i class="bar"></i></div></dl><p class="q">Judged <b>${a.toFixed(2)}</b> and ${b.toFixed(2)} of 10</p></article>`).join("");

// what happens in the cards, once each time they come into view
const WAYS = [["Claude plan", "Claude"], ["ChatGPT plan", "GPT"], ["OpenRouter", "Kimi"], ["DeepSeek", "DeepSeek"], ["Google", "Gemini"], ["Z.ai", "GLM"], ["xAI", "Grok"], ["Your computer", "Qwen"]], wheels = $$(".wheel ul"), N = WAYS.length;
wheels.forEach((w, k) => w.replaceChildren(...[...WAYS, ...WAYS, ...WAYS].map((p) => make("li", "", p[k]))));
/** Both wheels at one pair: where it comes from first, then the model. */
const turn = (i: number, ms: number) => wheels.forEach((w, n) => [...w.children].forEach((l, k) => { l.classList.toggle("on", k === i); (l as HTMLElement).style.cssText = `transform:translateY(${(w.clientHeight - 52) / 2 - i * 52}px);transition:${ms ? `transform ${ms}ms ${n * 170}ms cubic-bezier(.3,1.2,.4,1),color .4s ${n * 170}ms` : "none"}`; })); turn(N, 0);
const PLAY: Record<string, (c: HTMLElement, on: () => boolean) => Promise<void>> = {
  models: async (_, on) => { let i = N; while (on()) { await wait(1700); if (!on()) break; turn(++i, 560); if (i === 2 * N) { await wait(900); turn((i = N), 0); } } },
  checks: async (c) => { const p = $$(".show p", c); p.forEach((x) => x.classList.add("off-yet")); for (const [i, x] of p.entries()) { await wait(i === 1 || i === 3 ? 900 : 420); x.classList.remove("off-yet"); } },
  recall: async (c) => { const p = $$(".show p", c); p.forEach((x) => x.classList.add("off-yet")); for (const x of p) { await wait(500); x.classList.remove("off-yet"); await wait(500); } },
  clock: async (c) => { const l = $$("li", c); l.forEach((x) => x.classList.remove("did")); for (const x of l.slice(0, 5)) { await wait(330); x.classList.add("did"); } },
};
const live = new Set<Element>(), stage = new IntersectionObserver((es) => es.forEach((e) => { const c = e.target as HTMLElement; if (!e.isIntersecting) return void live.delete(c); if (live.has(c)) return; live.add(c); void PLAY[c.dataset.play!](c, () => live.has(c)); }), { threshold: 0.5 });
if (calm.matches) $$(".auto li").slice(0, 5).forEach((l) => l.classList.add("did")); else $$("[data-play]").forEach((c) => stage.observe(c));
const MODE: Record<string, [string, string][]> = { plan: [["no", "Not yet, only a plan"], ["no", "Not yet, only a plan"]], ask: [["asks", "Asks you"], ["asks", "Asks you"]], auto: [["does", "Does it"], ["asks", "Asks you"]], full: [["does", "Does it"], ["does", "Does it"]] };
tabs($(".modes .tabs"), (b) => $$(".modes p b").forEach((e, i) => { [e.dataset.is, e.textContent] = MODE[b.dataset.mode!][i]; }), (b) => b.dataset.mode === "auto");
$(".grid").addEventListener("pointermove", (e) => $$(".card").forEach((c) => { const r = c.getBoundingClientRect(); c.style.setProperty("--x", `${(e as PointerEvent).clientX - r.left}px`); c.style.setProperty("--y", `${(e as PointerEvent).clientY - r.top}px`); }), { passive: true });

const seen = new IntersectionObserver((es) => es.forEach((e) => { if (!e.isIntersecting) return; const t = e.target; t.classList.add(t.classList.contains("come") ? "came" : "seen"); seen.unobserve(t); if (t.matches(".pairs")) $$(".off span", t).forEach((x, i) => rise(x, i * 90)); }), { threshold: 0.15 });
$$(".top > *, .both, .views .ways, .app-part .ways, .trio > *, .pair, .card, .cost .fine, .tests .fine, .own > div, .from h2, .notes, .last .lead, .last .get").forEach((e, i) => { if (e.getBoundingClientRect().top < innerHeight) return; e.classList.add("come"); if (e.matches(".pair, .card")) e.style.transitionDelay = `${(i % 4) * 60}ms`; seen.observe(e); }); for (const e of $$(".pairs, .bars")) seen.observe(e);
void begin();
