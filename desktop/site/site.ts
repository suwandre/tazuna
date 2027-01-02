import { RIBBON, silk, type View } from "./silk.ts";
import film from "./film.json";
import { app, before, beside, from, idle, loops, NEEDS, newest, pairs, pc, tasks, weighs, type Line, type System } from "./numbers.ts";
import { threads, type End } from "./threads.ts";
import talkDark from "./img/talk-dark.avif"; import talkLight from "./img/talk-light.avif"; import reviewDark from "./img/review-dark.avif"; import reviewLight from "./img/review-light.avif"; import usageDark from "./img/usage-dark.avif"; import usageLight from "./img/usage-light.avif";
import { dots, plan, tiles } from "./tiles.ts";
import { tools } from "./tools.ts";

const $ = <T extends Element = HTMLElement>(s: string, e: ParentNode = document) => e.querySelector<T>(s)!, $$ = <T extends Element = HTMLElement>(s: string, e: ParentNode = document) => [...e.querySelectorAll<T>(s)];
const calm = matchMedia("(prefers-reduced-motion: reduce)"), root = document.documentElement, fit = (v: number) => Math.min(1, Math.max(0, v)), soft = (v: number) => { const t = fit(v); return t * t * (3 - 2 * t); };
$(".look").addEventListener("click", () => { if (root.dataset.look) delete root.dataset.look; else root.dataset.look = "light"; try { localStorage.setItem("look", root.dataset.look ?? "dark"); } catch { /* not kept then */ } bar1(); });
// (a phone's own bars take the page's ground)
const bar1 = () => { $<HTMLMetaElement>("meta[name=theme-color]").content = getComputedStyle(root).getPropertyValue("--bg").trim(); }; bar1();

const make = (tag: string, name = "", text = "") => Object.assign(document.createElement(tag), { className: name, textContent: text });
/** New words in the place of old ones; they roll in, unless they are the same. */
const say = (e: Element, text: string) => { if (e.textContent === text) return; e.textContent = text; e.classList.remove("roll"); void (e as HTMLElement).offsetWidth; e.classList.add("roll"); };

const wait = (ms: number) => new Promise((r) => setTimeout(r, ms)), /** How many times as much; from ten on the whole times only, never rounded up. */
  times = (n: number) => (n >= 9.95 ? String(Math.max(10, Math.floor(n))) : n.toFixed(1).replace(".0", ""));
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
/** For each system the line, the file, and what to know about the file and about the line. */
const OS: Record<string, { cmd: string; file: string; app?: string; line?: string }> = {
  macOS: { cmd: `curl -fsSL ${RAW}install.sh | sh`, file: "aarch64.dmg", app: `For Macs with Apple silicon. Apple has not signed it yet: <a href="${GUIDE}#desktop">how to open it</a>` },
  Windows: { cmd: `irm ${RAW}install.ps1 | iex`, file: "x64-setup.exe", line: "The command is for PowerShell and needs Git for Windows." },
  Linux: { cmd: `curl -fsSL ${RAW}install.sh | sh`, file: "amd64.AppImage", app: 'As an AppImage. <a href="https://github.com/suwandre/tazuna/releases">Packages for Debian and Fedora</a>' },
}, gets = $$(".get:not(.small)"), apps = $$<HTMLAnchorElement>(".get .app"), agent = navigator.userAgent;
const system = (os: string) => { apps.forEach((a) => { a.href = APP + OS[os].file; if (a.closest(".bar")) a.ariaLabel = `Download for ${os}`; else if (a.closest(".small")) say($("span", a), `Download for ${os}`); }); gets.forEach((g) => { const o = OS[os], brief = g.matches(".brief"); say($(brief ? ".app span" : ".os span", g), brief ? `Desktop app for ${os}` : os); say($("code", g), o.cmd); if (!brief) $(".hint", g).innerHTML = (o.app ?? o.line)!; $$(".pick li", g).forEach((l) => (l.ariaSelected = String(l.textContent === os))); }); };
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
// (in the opening the line stays away until it is asked for; then it is copied already. What to know about the file comes with the file)
const picked = () => $(".brief .pick [aria-selected=true]").textContent as System, slip = $(".slip"), way = $(".line-way"), tellIt = (of: "app" | "line" | "") => {
  const os = picked(), o = OS[os], text = of === "app" ? o.app : `${o.line ?? "Paste it into your terminal."} It is a ${weighs[os]} MB download.`; slip.hidden = !of || !text; way.ariaExpanded = String(of === "line"); if (slip.hidden) return; slip.dataset.of = of; $(".hint", slip).innerHTML = text!; if (of === "line") $(".copy", slip).click();
};
slip.hidden = true; way.addEventListener("click", () => tellIt(way.ariaExpanded === "true" ? "" : "line")); $(".brief a.app").addEventListener("click", () => { if (!root.classList.contains("pocket")) tellIt("app"); });
addEventListener("keydown", (e) => { if (e.key === "Escape" && !slip.hidden) { const inside = slip.contains(document.activeElement); tellIt(""); if (inside) way.focus({ preventScroll: true }); } }); addEventListener("pointerdown", (e) => { const t = e.target as Element; if (!slip.hidden && !t.closest(".slip, .line-way")) tellIt(""); });
// (the two other buttons, in the header and above the window, start the same download: what to know about the file comes with it there too)
for (const g of $$(".get.small")) {
  const note = Object.assign(make("p", "hint note"), { role: "status", hidden: true }), shut = () => { note.hidden = true; }; g.append(note);
  $(".app", g).addEventListener("click", () => { const { app } = OS[picked()]; note.hidden = !app; note.innerHTML = app ?? ""; }); addEventListener("pointerdown", (e) => { if (!g.contains(e.target as Node)) shut(); }); addEventListener("keydown", (e) => { if (e.key === "Escape") shut(); });
}
// where there is no room for the header's links they are behind a button
const more = $<HTMLButtonElement>(".more"), menu = $("#menu"), unfold = (on: boolean) => { menu.classList.toggle("shown", on); more.ariaExpanded = String(on); };
more.addEventListener("click", () => unfold(more.ariaExpanded !== "true")); menu.addEventListener("click", () => unfold(false)); addEventListener("pointerdown", (e) => { const t = e.target as Node; if (!menu.contains(t) && !more.contains(t)) unfold(false); });
addEventListener("keydown", (e) => { if (e.key !== "Escape" || more.ariaExpanded !== "true") return; unfold(false); more.focus({ preventScroll: true }); });
const mine: System = /Windows/.test(agent) ? "Windows" : /Linux/.test(agent) && !/Android/.test(agent) ? "Linux" : "macOS"; system(mine);
tools(Object.keys(OS), mine, (os) => ({ terminal: OS[os].cmd, desktop: APP + OS[os].file, note: OS[os].line, guide: GUIDE }));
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
// the mark is there whole as it comes into sight; as soon as the piles have their room on the screen it comes apart into them. Half in sight it waits a little for the rest
let soon = 0, when = Infinity; const stay = () => { clearTimeout(soon); when = Infinity; }, build = () => { stay(); piles.classList.add("up"); heap.build(); }, within = (ms: number) => { const at = performance.now() + ms; if (at >= when || piles.classList.contains("up")) return; stay(); when = at; soon = window.setTimeout(build, ms); };
if (calm.matches) piles.classList.add("up"); else new IntersectionObserver(([e]) => { const part = e.intersectionRect.height / Math.min(e.boundingClientRect.height, innerHeight - 64); if (part > 0.1) heap.show(true); if (part > 0.8 || (part > 0.1 && e.boundingClientRect.top < 0)) within(260); else if (part > 0.5) within(900); if (!e.isIntersecting && e.boundingClientRect.top > 0) { stay(); piles.classList.remove("up"); heap.show(false); } }, { threshold: [0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 0.95, 1] }).observe(piles);

// the tests: a dot for each, and which run it was under the pointer
const seenBy = plan(tasks), once = new IntersectionObserver((es) => es.forEach((e) => { if (e.isIntersecting) { once.unobserve(e.target); plays.get(e.target)?.(); } }), { threshold: 0.35 }), plays = new Map<Element, () => void>(), tag = make("div", "tag");
$(".five").append(...loops.map(([who, missed], i) => {
  const a = make("article"), c = document.createElement("canvas"), gone = seenBy.set(missed), n = gone.size; a.append(make("h3", "", who), make("p", "off", String(seenBy.total - n)), c, make("p", "q", n ? `missed ${n}` : "missed none")); c.role = "img"; c.ariaLabel = `${who}: ${seenBy.total - n} of ${seenBy.total} hidden tests passed.`;
  const d = dots(c, gone, !i); plays.set(c, () => { setTimeout(d.play, i * 90); rise($(".off", a), i * 90, 1300); }); once.observe(c);
  c.addEventListener("pointermove", (e) => { const at = d.at(e.offsetX, e.offsetY); if (at < 0) return void tag.remove(); const r = seenBy.of(at), out = Array.from({ length: r.tests }, (_, k) => gone.has(r.from + k)).filter(Boolean).length; tag.replaceChildren(make("b", "", `${r.task}, ${r.low ? "low" : "high"} effort`), `run ${r.run + 1}: ${r.tests - out} of ${r.tests} passed`); a.append(tag); tag.style.cssText = `left:${Math.min(Math.max(e.offsetX, 70), c.clientWidth - 70)}px;top:${c.offsetTop + e.offsetY}px`; }); c.addEventListener("pointerleave", () => tag.remove());
  return a;
}));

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
const ride = $(".ride"), glass = $(".stack"), bar = $("header"), set = $(".set"), last = $(".last");
const view = (): View => {
  const w = innerWidth, h = innerHeight, small = w < 1001, g = (p: number[], dy: number) => p.map((v, i) => (i % 2 ? v * h + dy : v * w)), base = { a: RIBBON, b: RIBBON, t: 0, wide: [h * 0.4, h * 0.1, h * 0.6] as [number, number, number] };
  const end = last.getBoundingClientRect().top; if (end < h) return { ...base, alpha: soft((h * (small ? 0.6 : 0.8) - end) / (h * 0.55)), guide: g(small ? [1.4, 0.0, 0.5, 0.05, 0.6, 0.5, -0.4, 0.3] : [1.12, -0.1, 0.62, -0.1, 0.58, 0.72, -0.12, 0.34], end * 0.9) };
  const three = set.getBoundingClientRect(); if (three.top < h && three.bottom > 0) { const y = three.top, H = three.height; return { ...base, wide: small ? [H * 0.16, H * 0.14, H * 0.2] : [H * 0.3, H * 0.19, H * 0.34], alpha: 0.85 * soft((h - three.top) / (h * 0.5)) * soft(three.bottom / (h * 0.35)), guide: small ? [-0.7 * w, y + H * 0.5, w * 0.4, y + H * 1.1, w * 0.5, y - H * 0.3, w * 1.8, y + H * 0.3] : [-0.08 * w, y + H * 0.6, w * 0.3, y + H * 1.16, w * 0.5, y - H * 0.42, w * 1.1, y + H * 0.2] }; }
  const at = glass.getBoundingClientRect(), out = ride.getBoundingClientRect().bottom;
  return { ...base, wide: small ? [h * 0.2, h * 0.09, h * 0.05] : [h * 0.46, h * 0.13, h * 0.07], alpha: soft(out / (h * 0.6)), guide: [...g(small ? [-0.4, 0.05, 0.35, -0.22, 2.2, 0.06] : [-0.14, 0.02, 0.36, -0.3, 0.82, -0.08], -scrollY * 0.4), at.left + at.width * (small ? 0.9 : 0.54), at.top + 40] };
};
const free = (e: PointerEvent) => e.button === 0 && e.pointerType === "mouse" && !(e.target as Element).closest?.("a, button, .word, code, p, .get, .device, header") && !!(e.target as Element).closest?.(".ride, .last");
const reins = silk($("canvas"), view, (e) => { if (!free(e)) return false; root.classList.add("pulled"); return true; }); if (!reins.ok) root.classList.add("plain");

// the last word of the first and of the last headline is there to be read. Once, a while after it came into sight, it closes into the mark and opens again; from then on it
// does so under the pointer, a click turns it, and a finger or the mouse pulls it either way, until it opens again by itself. In the first one, what the name means shows
// with it; under the last one it is written out
const turning = (line: HTMLElement, means?: Element) => {
  const word = $(".word", line), READ = 3600, SHUT = 2200, LEFT = 9000; let hush = 0, due = 0, ticks = 0, asked = 0, turned = false, over = false, drawn = false; new ResizeObserver(([e]) => word.style.setProperty("--wide", `${e.contentRect.width}px`)).observe($("b", word));
  const isOpen = () => line.classList.contains("out"), still = () => means?.classList.remove("on"), tell = () => { means?.classList.add("on"); clearTimeout(hush); hush = window.setTimeout(still, 5600); };
  const swing = (open: boolean, stay = SHUT) => { line.classList.toggle("out", open); due = performance.now() + stay; turned = true; if (open) reins.send(1); }, byHand = (open: boolean) => { swing(open, LEFT); window.setTimeout(tell, 700); };
  if (calm.matches) line.classList.add("out", "seen"); else new IntersectionObserver(([e]) => { clearInterval(ticks); if (!e.isIntersecting) return; if (!due) { due = performance.now() + READ; line.classList.add("seen"); } ticks = window.setInterval(() => { if (document.hidden || over || performance.now() < due || (turned && isOpen())) return; swing(!isOpen()); }, 120); }, { threshold: 0.5 }).observe(word);
  word.addEventListener("pointerenter", (e) => { over = e.pointerType === "mouse"; if (over) asked = window.setTimeout(() => { if (isOpen()) swing(false); tell(); }, 260); }); word.addEventListener("pointerleave", () => { over = false; clearTimeout(asked); still(); due = Math.max(due, performance.now() + 900); });
  word.addEventListener("click", () => { if (drawn) return void (drawn = false); if (calm.matches) return tell(); byHand(!isOpen()); });
  word.addEventListener("pointerdown", (e) => {
    drawn = false; if (calm.matches || e.button) return; const from = e.clientX, start = isOpen() ? 1 : 0, way = word.offsetWidth * 0.66; let go = start; word.setPointerCapture(e.pointerId);
    const move = (x: PointerEvent) => { if (!drawn && Math.abs(x.clientX - from) < 6) return; drawn = true; due = Infinity; go = fit(start + (x.clientX - from) / way); word.style.transition = "none"; word.style.setProperty("--go", String(go)); };
    const up = (x: PointerEvent) => { word.removeEventListener("pointermove", move); word.removeEventListener("pointerup", up); word.removeEventListener("pointercancel", up); if (!drawn) return; word.style.transition = ""; word.style.removeProperty("--go"); byHand(go > (start ? 0.75 : 0.25)); if (x.type === "pointercancel") drawn = false; };
    word.addEventListener("pointermove", move); word.addEventListener("pointerup", up); word.addEventListener("pointercancel", up);
  });
};
turning($("h1"), $(".means")); turning($(".last h2"));

// what the three numbers mean, each in a small drawing of what stands further down (the balance is in the page itself), and the numbers count along
const cell = (name: string, i = 0) => { const s = make("s", name); s.style.setProperty("--i", String(i)); return s; }, some = (n: number, name: string) => Array.from({ length: n }, (_, i) => cell(name, i)), group = (...c: HTMLElement[]) => { const e = make("em"); e.append(...c); return e; };
$(".gone").innerHTML = '<svg viewBox="0 0 20 20" aria-hidden="true"><path d="m3 10.5 4.8 4.8L17 5.2"/></svg>'; $(".gone").append(...loops.slice(1).map(([, m]) => group(...some(m.reduce((n, x) => n + x[3], 0), ""))));
const purse = threads($<HTMLCanvasElement>(".cents canvas"), true, () => {}); purse.set([newest.bills[0], newest.bills[2]]);
$('.why [href="#memory"]').addEventListener("click", () => $$(".memory .tabs button").find((b) => b.textContent === "Linux")!.click()); // (its number is Linux')
new IntersectionObserver((es, o) => es.forEach((e) => { if (!e.isIntersecting) return; o.disconnect(); e.target.classList.add("seen"); setTimeout(purse.play, 250); $$(".why b").forEach((b) => rise(b, 150, 1150)); }), { threshold: 0.2 }).observe($(".why"));

/** What stands above a picture: one after the other by itself, each as long as its ground takes to fill. A picked one starts from nothing and gets more
 *  time; then it goes on. It rests while nobody sees it, while the pointer is on the picture or the keyboard is in it, and for good (until another is
 *  picked) once the picture was used by hand: what someone works with must not change under them. */
function ways(part: Element, over: Element, ms: number | number[], pick: (i: number, picked: boolean) => void) {
  const list = $(".ways", part), row = $(".row", list), all = $$<HTMLButtonElement>("button", row), about = $$(".about p", list), on = make("span", "on"); let at = 0, near = false, held = false; row.prepend(on);
  const lay = () => { const b = all[at]; on.style.cssText = `width:${b.offsetWidth}px;transform:translateX(${b.offsetLeft}px)`; };
  const mark = () => { all.forEach((b, k) => { b.classList.toggle("now", k === at); b.ariaPressed = String(k === at); }); about.forEach((p, k) => p.classList.toggle("now", k === at)); lay(); if (row.scrollWidth > row.clientWidth) row.scrollTo({ left: all[at].offsetLeft - (row.clientWidth - all[at].offsetWidth) / 2, behavior: calm.matches ? "auto" : "smooth" }); };
  const go = (i: number, picked = false) => { at = i; list.style.setProperty("--ms", `${(typeof ms === "number" ? ms : ms[i]) * (picked ? 1.6 : 1)}ms`); list.classList.remove("mine"); all[i].classList.remove("now"); void row.offsetWidth; mark(); pick(i, picked); }, rest = () => list.classList.toggle("still", !near || held);
  all.forEach((b, i) => b.addEventListener("click", () => go(i, true))); list.addEventListener("animationend", (e) => { if (e.animationName === "pass") go((at + 1) % all.length); }); new ResizeObserver(lay).observe(row);
  new IntersectionObserver(([e]) => { near = e.isIntersecting; rest(); }, { threshold: 0.4 }).observe(over); over.addEventListener("pointerenter", (x) => { held = (x as PointerEvent).pointerType === "mouse"; rest(); }); over.addEventListener("pointerleave", () => { held = false; rest(); }); for (const e of [list, over]) { e.addEventListener("focusin", (x) => { if ((x.target as Element).matches(":focus-visible")) { held = true; rest(); } }); e.addEventListener("focusout", () => { held = over.matches(":hover"); rest(); }); }
  rest(); go(0); return { go, next: () => go((at + 1) % all.length, true), /** It was moved by other means: this one is it now. */ is(i: number) { at = i; list.classList.add("mine"); mark(); } };
}

// the terminal: a recording of the real one (film.mjs). It runs up to its question and waits; the visitor's answer decides how it ends
type Reel = number[][]; const reel = film as unknown as { ask: Reel; yes: Reel; no: Reel; lines: string[] }, pre = $(".glass pre"), ask = $(".ask"), saying = $(".ask p"), buttons = $(".ask span"); let take = 0, waits = false;
const draw = (f: number[], on: Element = pre, lines = reel.lines) => { for (let i = 1; i < f.length; i += 2) on.children[f[i]].innerHTML = lines[f[i + 1]]; };
const inSight = (e: Element) => { const r = e.getBoundingClientRect(); return !document.hidden && r.bottom > 80 && r.top < innerHeight - 60; }, seenNow = () => inSight(glass) && device.dataset.at === "0";
/** Plays a part; it stands still while nobody can see it, and stops when another part begins. */
const play = async (part: Reel) => { const me = ++take; if (calm.matches) { part.forEach((f) => draw(f)); return true; } let due = performance.now(); for (const f of part) { due += f[0]; const left = due - performance.now(); if (left > 3) await wait(left); while (me === take && !seenNow()) { await wait(250); due = performance.now(); } if (me !== take) return false; draw(f); } return me === take; };
const button = (name: string, key: string, words: string, go: () => void) => { const b = make("button", `btn ${name}`, words) as HTMLButtonElement; b.type = "button"; if (key) b.append(make("kbd", "", key)); b.addEventListener("click", go); return b; };
const question = () => { waits = true; saying.replaceChildren("It wants to rewrite your branch.", make("code", "", "git push --force-with-lease")); buttons.replaceChildren(button("line", "n", "Decline", () => void answer(false)), button("full", "y", "Allow", () => void answer(true))); ask.classList.add("on"); reins.send(-1); };
const answer = async (yes: boolean) => { if (!waits) return; waits = false; two.is(0); ask.classList.remove("on"); reins.send(1); if (!(await play(yes ? reel.yes : reel.no))) return; saying.textContent = yes ? "Pushed, because you said yes." : "Not pushed, because you said no."; buttons.replaceChildren(button("line", "", "Play it again", () => void begin()), button("line", "", "See the desktop app", () => two.go(1, true))); ask.classList.add("on"); };
const begin = async () => { waits = false; ask.classList.remove("on"); if (!calm.matches) pre.querySelectorAll("div").forEach((d) => (d.innerHTML = "")); if (await play(reel.ask)) { await wait(calm.matches ? 0 : 120); question(); } };
addEventListener("keydown", (e) => { if (waits && !e.metaKey && !e.ctrlKey && !e.altKey && (e.key === "y" || e.key === "n") && seenNow() && !(e.target as Element).closest?.("[role=listbox]")) void answer(e.key === "y"); });

// beside it the desktop app, for a quick look (the live one has its own part further down): three pictures, and a pointer that clicks its way through them.
// It takes the terminal's place when its name is pressed
const STILLS = { dark: [talkDark, reviewDark, usageDark], light: [talkLight, reviewLight, usageLight] }, device = $(".device"), still = $(".glance"), hand = $(".hand"), STEPS = [[1, 80.7, 29.1], [2, 7, 97.3], [0, 74.8, 7.2]]; let looks: HTMLImageElement[] = [], peeks = 0;
const load = () => { const set = STILLS[root.dataset.look === "light" ? "light" : "dark"]; if (!looks.length) { looks = set.map(() => Object.assign(document.createElement("img"), { alt: "", width: 2240, height: 1400 })); still.prepend(...looks); looks[0].className = "on"; } looks.forEach((im, i) => { if (im.src !== new URL(set[i], location.href).href) im.src = set[i]; }); };
const stand = (i: number) => looks.forEach((im, k) => im.classList.toggle("on", k === i)), reach = (x: number, y: number) => { hand.style.transform = `translate(${((x / 100) * still.clientWidth).toFixed(1)}px,${((y / 100) * still.clientHeight).toFixed(1)}px)`; };
const tour = async () => { const me = ++peeks, here2 = () => me === peeks; load(); stand(0); hand.classList.remove("on"); reach(56, 62); if (calm.matches) return; await wait(700); while (here2()) for (const [to, x, y] of STEPS) { while (here2() && !inSight(glass)) await wait(300); if (!here2()) return; hand.classList.add("on"); reach(x, y); await wait(950); if (!here2()) return; hand.classList.remove("tap"); void hand.offsetWidth; hand.classList.add("tap"); await wait(170); if (!here2()) return; stand(to); await wait(2150); } };
const two = ways(device, $(".stack"), 0, (i) => { if (device.dataset.at !== String(i)) { device.dataset.at = String(i); if (inSight(glass)) reins.send(1); } if (i) void tour(); else peeks++; });
new MutationObserver(() => { if (looks.length) load(); }).observe(root, { attributeFilter: ["data-look"] }); window.setTimeout(load, 4200);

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

// the desktop app. Where there is room it is the app itself, in a frame of its own, with a stand-in for what it talks to (window/core.ts): it comes once the
// page gets near, and lies over the first picture when it is ready. On a phone the pictures stay
type Live = Window & { tazuna?: { go(way: string): Promise<unknown>; look(look: string): void; moved: ((way: string) => void) | null; ready: Promise<unknown> } };
const WAY = ["talk", "side", "review", "automations", "models", "usage"], pane = $(".window"), pics = $$("figure", pane), roomy = matchMedia("(min-width: 761px)").matches && !(navigator as { connection?: { saveData?: boolean } }).connection?.saveData; let inner: Live["tazuna"], shown = 0; root.classList.toggle("live", roomy); if (!roomy) $(".peek a").textContent = "See more";
const shows = ways($(".app-part"), pane, 7200, (i) => { shown = i; if (roomy) void inner?.go(WAY[i]); else pics.forEach((p, k) => p.classList.toggle("on", k === i)); }); if (!roomy) pane.addEventListener("click", () => shows.next());
const mount = () => {
  const f = document.createElement("iframe"), WIDE = 1440; f.src = `./window/index.html?look=${root.dataset.look ?? "dark"}`; f.title = "tazuna's desktop app, live, with made-up work in it"; f.tabIndex = -1; pane.append(f); new ResizeObserver(() => { f.style.transform = `scale(${pane.clientWidth / WIDE})`; }).observe(pane);
  // scrolling the page past the window must not get caught in it: it takes the mouse once that moves by itself, and the wheel once something was clicked
  let last = 0, used = false; const open = (on: boolean) => { pane.classList.toggle("taken", on); if (!on) used = false; };
  addEventListener("scroll", () => { last = performance.now(); open(false); }, { passive: true }); pane.addEventListener("pointermove", (e) => { if (e.pointerType === "mouse" && performance.now() - last > 250) open(true); }); pane.addEventListener("pointerleave", () => open(false));
  f.addEventListener("load", async () => {
    const w = f.contentWindow as Live | null; if (!w?.tazuna) return void f.remove(); const t = w.tazuna, d = w.document;
    d.addEventListener("wheel", (e) => { if (used || e.ctrlKey) return; e.preventDefault(); scrollBy({ top: e.deltaMode ? e.deltaY * 18 : e.deltaY, behavior: "instant" }); }, { passive: false, capture: true });
    d.addEventListener("pointerdown", (e) => { if (e.isTrusted) { used = true; shows.is(shown); } }, true);
    // (a tap, or a click right after scrolling, while the window still lets everything through)
    pane.addEventListener("click", (e) => { if (e.target === f || !inner) return; const r = pane.getBoundingClientRect(), k = r.width / WIDE, at = d.elementFromPoint((e.clientX - r.left) / k, (e.clientY - r.top) / k) as HTMLElement | null; open(true); used = true; shows.is(shown); at?.closest<HTMLElement>("textarea, input")?.focus({ preventScroll: true }); at?.click(); });
    await t.ready; if (shown) await t.go(WAY[shown]); t.look(root.dataset.look ?? "dark"); inner = t; t.moved = (way) => { const i = WAY.indexOf(way); if (i >= 0 && i !== shown) shows.is(shown = i); }; pane.classList.add("ready");
    new MutationObserver(() => t.look(root.dataset.look ?? "dark")).observe(root, { attributeFilter: ["data-look"] });
  }, { once: true });
};
if (roomy) new IntersectionObserver((es, o) => { if (!es.some((e) => e.isIntersecting)) return; o.disconnect(); "requestIdleCallback" in window ? requestIdleCallback(mount, { timeout: 900 }) : setTimeout(mount, 200); }, { rootMargin: "700px" }).observe(pane);

// the three places
ways($(".trio"), set, 5200, (i) => { if (set.dataset.at === String(i)) return; set.dataset.at = String(i); if (inSight(set)) reins.send(1); });
const tilt = $(".tilt"), follow = () => { bar.classList.toggle("on", scrollY > innerHeight * 0.3); if (calm.matches) return; const top = tilt.getBoundingClientRect().top; if (top < innerHeight * 1.2 && top > -innerHeight) pane.style.setProperty("--lean", (1 - soft((innerHeight - top) / (innerHeight * 0.72))).toFixed(3)); };
addEventListener("scroll", follow, { passive: true }); follow();

// the bills: each one a thread that climbs task by task. The first drawing is tazuna's own agent beside others, on one model; the small ones are Claude Code
const all = (each: number[]) => each.reduce((n, v) => n + v, 0), off = (us: number, they: number) => Math.round((1 - us / they) * 100), dollars = (n: number) => `$${n.toFixed(n < 1 ? 3 : 2)}`;
const ROUNDS = [
  { ...newest, tail: "for the same twenty tasks", words: "Real issues from real projects, twice each, all on DeepSeek V4.1 Flash. All three solved 35 or 36 of 40. Next to pi, the whole bill is 16% less." },
  { ...before, tail: "for the same fourteen tasks", words: "The round before it: five agents, six runs of each task, all on DeepSeek V4.1 Flash. tazuna's bill was the lowest of the five. The next one, pi's, was 3% higher." },
];
const spun = $(".spun"), cloth = $<HTMLCanvasElement>("canvas", spun), ends = $(".ends", spun), leads = $("svg", spun); let round = ROUNDS[0], labels = new Map<string, HTMLElement>(), paths = new Map<string, SVGPathElement>();
/** The words at the ends of the threads: each as near to its own as the others leave room for, with a line across. */
const LEAD = innerWidth <= 760 ? 16 : 30, place = (at: End[]) => { const GAP = 27, list = [...at].sort((a, b) => a.y - b.y), ys = list.map((e) => e.y); for (let n = 0; n < 40; n++) for (let i = 1; i < ys.length; i++) { const by = GAP - (ys[i] - ys[i - 1]); if (by > 0.1) { ys[i - 1] -= by / 2; ys[i] += by / 2; } } list.forEach((e, i) => { const l = labels.get(e.who), p = paths.get(e.who); if (!l || !p) return; l.style.transform = `translateY(${ys[i].toFixed(1)}px)`; l.firstElementChild!.textContent = dollars(e.sum); p.setAttribute("d", `M0 ${e.y.toFixed(1)}C${(LEAD * 0.53).toFixed(1)} ${e.y.toFixed(1)} ${(LEAD * 0.47).toFixed(1)} ${ys[i].toFixed(1)} ${LEAD} ${ys[i].toFixed(1)}`); }); };
const weave = threads(cloth, false, place), number = $(".sum .off span");
tabs($(".sum .tabs"), (b) => {
  round = ROUNDS[b.textContent!.startsWith("20") ? 0 : 1]; const [[, us]] = round.bills, [most, they] = round.bills.reduce((a, b) => (all(b[1]) > all(a[1]) ? b : a)), n = round.tasks.length;
  labels = new Map(round.bills.map(([who]) => { const e = make("p"); e.append(make("b"), make("span", "", who)); return [who, e]; })); ends.replaceChildren(...labels.values()); paths = new Map(round.bills.map(([who]) => [who, document.createElementNS("http://www.w3.org/2000/svg", "path")])); leads.replaceChildren(...paths.values());
  weave.set(round.bills); say(number, String(off(all(us), all(they)))); $(".sum h3").replaceChildren(`less than ${most}, `, make("span", "", round.tail)); $(".sum .how").textContent = round.words; const [a, z] = $$(".span span", spun); a.textContent = "First task"; z.textContent = `All ${n}`; cloth.ariaLabel = `The bills of ${n} tasks: ${round.bills.map(([who, each]) => `${who} ${dollars(all(each))}`).join(", ")}.`;
}, (b) => b.textContent!.startsWith("20"));
let lastY = -1; cloth.addEventListener("pointermove", (e) => {
  if (e.pointerType === "mouse" && lastY >= 0) weave.brush(e.offsetX, lastY, e.offsetY); lastY = e.offsetY; const n = round.tasks.length, i = Math.min(n - 1, Math.max(0, Math.ceil((e.offsetX / cloth.clientWidth) * n) - 1)), sums = weave.sums((i + 1) / n).sort((a, b) => b.sum - a.sum);
  tag.replaceChildren(make("b", "", `After task ${i + 1} of ${n}, ${round.tasks[i]}`), ...sums.map((s) => { const p = make("span", s.who === "tazuna" ? "us" : ""); p.append(make("span", "", s.who), make("span", "", dollars(s.sum))); return p; })); tag.classList.add("sums"); spun.append(tag); const x = ((i + 1) / n) * cloth.clientWidth, half = tag.offsetWidth / 2; spun.style.setProperty("--at", `${x}px`); spun.classList.add("read"); tag.style.cssText = `left:${Math.min(Math.max(x, half), cloth.clientWidth - half)}px;top:${Math.min(...sums.map((s) => s.y)) + 2}px`;
}); cloth.addEventListener("pointerleave", () => { lastY = -1; tag.remove(); tag.classList.remove("sums"); spun.classList.remove("read"); });
const small = pairs.map(([what, us, cc, a, b], i) => {
  const p = make("article", "pair"), c = document.createElement("canvas"); p.innerHTML = `<h3>${what}</h3><p class="off"><span>${off(all(us), all(cc))}</span><small>%</small></p><dl><div><dt>Claude Code</dt><dd>$${all(cc).toFixed(2)}</dd></div><div><dt>tazuna</dt><dd>$${all(us).toFixed(2)}</dd></div></dl><p class="q">Judged <b>${a.toFixed(2)}</b> and ${b.toFixed(2)} of 10</p>`; c.ariaHidden = "true"; $(".off", p).after(c); $(".pairs").append(p);
  const t = threads(c, true, () => {}); t.set([["tazuna", us], ["Claude Code", cc]]); return () => setTimeout(t.play, i * 130);
});
plays.set(cloth, () => { weave.play(); rise(number, 200, 2600); }); plays.set($(".pairs"), () => { small.forEach((go) => go()); $$(".pair .off span").forEach((x, i) => rise(x, i * 130, 1700)); }); for (const e of [cloth, $(".pairs")]) once.observe(e);

// what happens in the cards, once each time they come into view
const WAYS = [["Claude plan", "Claude"], ["ChatGPT plan", "GPT"], ["OpenRouter", "Kimi"], ["DeepSeek", "DeepSeek"], ["Google", "Gemini"], ["Z.ai", "GLM"], ["xAI", "Grok"], ["Your computer", "Qwen"]], wheels = $$(".wheel ul"), N = WAYS.length;
wheels.forEach((w, k) => w.replaceChildren(...[...WAYS, ...WAYS, ...WAYS].map((p) => make("li", "", p[k]))));
/** Both wheels at one pair: where it comes from first, then the model. */
const turn = (i: number, ms: number) => wheels.forEach((w, n) => [...w.children].forEach((l, k) => { l.classList.toggle("on", k === i); (l as HTMLElement).style.cssText = `transform:translateY(${(w.clientHeight - 52) / 2 - i * 52}px);transition:${ms ? `transform ${ms}ms ${n * 170}ms cubic-bezier(.3,1.2,.4,1),color .4s ${n * 170}ms` : "none"}`; })); turn(N, 0);
const PLAY: Record<string, (c: HTMLElement, on: () => boolean) => Promise<void>> = {
  models: async (_, on) => { let i = N; while (on()) { await wait(1700); if (!on()) break; turn(++i, 560); if (i === 2 * N) { await wait(900); turn((i = N), 0); } } },
  checks: async (c) => { const p = $$(".show p", c); p.forEach((x) => x.classList.add("off-yet")); for (const [i, x] of p.entries()) { await wait(i === 1 || i === 3 ? 900 : 420); x.classList.remove("off-yet"); } },
  recall: async (c) => { const p = $$(".show p", c); p.forEach((x) => x.classList.add("off-yet")); for (const x of p) { await wait(500); x.classList.remove("off-yet"); await wait(500); } },
  // (a line takes as long as what stands on it: the stops light up as it passes them)
  goes: async (c) => { const l = $$(".goes li", c); l.forEach((x) => x.classList.add("yet")); for (const x of l) { const s = $$("s", x), ms = 420 + s.length * 380; await wait(260); x.style.setProperty("--ms", `${ms}ms`);
    s.forEach((e, i) => { e.style.transitionDelay = `${(ms * (i + 1)) / (s.length + 1)}ms`; }); ($("span", x) as HTMLElement).style.transitionDelay = `${ms - 80}ms`; x.classList.remove("yet"); await wait(ms); } },
  clock: async (c) => { const l = $$("li", c); l.forEach((x) => x.classList.remove("did")); for (const x of l.slice(0, 5)) { await wait(330); x.classList.add("did"); } },
};
const live = new Set<Element>(), stage = new IntersectionObserver((es) => es.forEach((e) => { const c = e.target as HTMLElement; if (!e.isIntersecting) return void live.delete(c); if (live.has(c)) return; live.add(c); void PLAY[c.dataset.play!](c, () => live.has(c)); }), { threshold: 0.5 });
if (calm.matches) $$(".auto li").slice(0, 5).forEach((l) => l.classList.add("did")); else $$("[data-play]").forEach((c) => stage.observe(c));
const MODE: Record<string, [string, string][]> = { plan: [["no", "Not yet, only a plan"], ["no", "Not yet, only a plan"]], ask: [["asks", "Asks you"], ["asks", "Asks you"]], auto: [["does", "Does it"], ["asks", "Asks you"]], full: [["does", "Does it"], ["does", "Does it"]] };
tabs($(".modes .tabs"), (b) => $$(".modes p b").forEach((e, i) => { [e.dataset.is, e.textContent] = MODE[b.dataset.mode!][i]; }), (b) => b.dataset.mode === "auto");
$(".grid").addEventListener("pointermove", (e) => $$(".card").forEach((c) => { const r = c.getBoundingClientRect(); c.style.setProperty("--x", `${(e as PointerEvent).clientX - r.left}px`); c.style.setProperty("--y", `${(e as PointerEvent).clientY - r.top}px`); }), { passive: true });

const seen = new IntersectionObserver((es) => es.forEach((e) => { if (!e.isIntersecting) return; const t = e.target; t.classList.add(t.classList.contains("come") ? "came" : "seen"); seen.unobserve(t); }), { threshold: 0.15 });
$$(".why li, .top > *, .both, .views .ways, .app-part .ways, .trio > *, .sum, .too > *, .pair, .card, .cost .fine, .tests .fine, .from h2, .notes, .last .lead, .last .get").forEach((e, i) => { if (e.getBoundingClientRect().top < innerHeight) return; e.classList.add("come"); if (e.matches(".pair, .card")) e.style.transitionDelay = `${(i % 4) * 60}ms`; seen.observe(e); });
void begin();
