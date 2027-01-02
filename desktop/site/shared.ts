// What the page for everybody and the page of its numbers share: the look, the header, and the ways to get tazuna.
import { app, type System } from "./numbers.ts";
import { tools } from "./tools.ts";

export const $ = <T extends Element = HTMLElement>(s: string, e: ParentNode = document) => e.querySelector<T>(s)!, $$ = <T extends Element = HTMLElement>(s: string, e: ParentNode = document) => [...e.querySelectorAll<T>(s)];
export const calm = matchMedia("(prefers-reduced-motion: reduce)"), root = document.documentElement, fit = (v: number) => Math.min(1, Math.max(0, v)), soft = (v: number) => { const t = fit(v); return t * t * (3 - 2 * t); };
$(".look").addEventListener("click", () => { if (root.dataset.look) delete root.dataset.look; else root.dataset.look = "light"; try { localStorage.setItem("look", root.dataset.look ?? "dark"); } catch { /* not kept then */ } bar1(); });
// (a phone's own bars take the page's ground)
export const bar1 = () => { $<HTMLMetaElement>("meta[name=theme-color]").content = getComputedStyle(root).getPropertyValue("--bg").trim(); }; bar1();

export const make = (tag: string, name = "", text = "") => Object.assign(document.createElement(tag), { className: name, textContent: text });
/** New words in the place of old ones; they roll in, unless they are the same. */
export const say = (e: Element, text: string) => { if (e.textContent === text) return; e.textContent = text; e.classList.remove("roll"); void (e as HTMLElement).offsetWidth; e.classList.add("roll"); };

export const wait = (ms: number) => new Promise((r) => setTimeout(r, ms)), /** How many times as much; from ten on the whole times only, never rounded up. */
  times = (n: number) => (n >= 9.95 ? String(Math.max(10, Math.floor(n))) : n.toFixed(1).replace(".0", ""));
/** The first number in some words counts up to what it is. */
export const rise = (e: Element, after = 0, ms = 1100) => { const [, a, n, b] = e.textContent!.match(/^(\D*)(\d+)(.*)$/)!; if (calm.matches) return; const from = performance.now() + after, step = (now: number) => { const t = fit((now - from) / ms); e.textContent = a + Math.round(+n * (1 - (1 - t) ** 3)) + b; if (t < 1) requestAnimationFrame(step); }; step(0); };

/** One of a few. The chosen one's ground slides to it; the arrows move, as in any tab list. */
export function tabs(list: HTMLElement, pick: (b: HTMLButtonElement) => void, first: (b: HTMLButtonElement) => boolean) {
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
export const OS: Record<string, { cmd: string; file: string; app?: string; line?: string }> = {
  macOS: { cmd: `curl -fsSL ${RAW}install.sh | sh`, file: "aarch64.dmg", app: `For Macs with Apple silicon. Apple has not signed it yet: <a href="${GUIDE}#desktop">how to open it</a>` },
  Windows: { cmd: `irm ${RAW}install.ps1 | iex`, file: "x64-setup.exe", line: "The command is for PowerShell and needs Git for Windows." },
  Linux: { cmd: `curl -fsSL ${RAW}install.sh | sh`, file: "amd64.AppImage", app: 'As an AppImage. <a href="https://github.com/suwandre/tazuna/releases">Packages for Debian and Fedora</a>' },
}, gets = $$(".get:not(.small)"), apps = $$<HTMLAnchorElement>(".get .app"), agent = navigator.userAgent;
/** The chosen system, as the page names it. */
export let picked: System = "macOS";
export const system = (os: System) => { picked = os; apps.forEach((a) => { a.href = APP + OS[os].file; if (a.closest(".bar")) a.ariaLabel = `Download for ${os}`; else if (a.closest(".small")) say($("span", a), `Download for ${os}`); }); gets.forEach((g) => { const o = OS[os], brief = g.matches(".brief"); say($(brief ? ".app span" : ".os span", g), brief ? `Desktop app for ${os}` : os); say($("code", g), o.cmd); if (!brief) $(".hint", g).innerHTML = (o.app ?? o.line)!; $$(".pick li", g).forEach((l) => (l.ariaSelected = String(l.textContent === os))); }); };
for (const g of gets) {
  const open = $<HTMLButtonElement>(".os", g), list = $(".pick", g), copy = $<HTMLButtonElement>(".copy", g); list.append(...Object.keys(OS).map((os) => Object.assign(document.createElement("li"), { role: "option", tabIndex: -1, textContent: os })));
  const show = (on: boolean, back = true) => { list.hidden = !on; open.ariaExpanded = String(on); if (on) ($("[aria-selected=true]", list) as HTMLElement).focus({ preventScroll: true }); else if (back) open.focus({ preventScroll: true }); };
  open.addEventListener("click", () => show(list.hidden)); open.addEventListener("keydown", (e) => { if (e.key === "ArrowDown") { e.preventDefault(); show(true); } });
  list.addEventListener("click", (e) => { const l = (e.target as Element).closest("li"); if (l) { system(l.textContent as System); show(false); } });
  list.addEventListener("keydown", (e) => { const all = $$("li", list), i = all.indexOf(document.activeElement as HTMLElement), to = { ArrowDown: (i + 1) % all.length, ArrowUp: (i + all.length - 1) % all.length, Home: 0, End: all.length - 1 }[e.key]; if (to !== undefined) all[to].focus(); else if (e.key === "Enter" || e.key === " ") all[i]?.click(); else if (e.key === "Escape") show(false); else if (e.key === "Tab") return show(false, false); else return; e.preventDefault(); });
  addEventListener("pointerdown", (e) => { if (!list.hidden && !list.contains(e.target as Node) && !open.contains(e.target as Node)) show(false, false); });
  let t = 0; const word = (w: string) => copy.replaceChildren(Object.assign(document.createElement("span"), { textContent: w }));
  copy.addEventListener("click", async () => { clearTimeout(t); const code = $("code", g); try { await navigator.clipboard.writeText(code.textContent!); word("Copied"); } catch { getSelection()?.selectAllChildren(code); word("Selected"); } t = window.setTimeout(() => word("Copy"), 1800); });
}
// (the two other buttons, in the header and above the window, start the same download: what to know about the file comes with it there too)
for (const g of $$(".get.small")) {
  const note = Object.assign(make("p", "hint note"), { role: "status", hidden: true }), shut = () => { note.hidden = true; }; g.append(note);
  $(".app", g).addEventListener("click", () => { const { app } = OS[picked]; note.hidden = !app; note.innerHTML = app ?? ""; }); addEventListener("pointerdown", (e) => { if (!g.contains(e.target as Node)) shut(); }); addEventListener("keydown", (e) => { if (e.key === "Escape") shut(); });
}
// where there is no room for the header's links they are behind a button
const more = $<HTMLButtonElement>(".more"), menu = $("#menu"), unfold = (on: boolean) => { menu.classList.toggle("shown", on); more.ariaExpanded = String(on); };
more.addEventListener("click", () => unfold(more.ariaExpanded !== "true")); menu.addEventListener("click", () => unfold(false)); addEventListener("pointerdown", (e) => { const t = e.target as Node; if (!menu.contains(t) && !more.contains(t)) unfold(false); });
addEventListener("keydown", (e) => { if (e.key !== "Escape" || more.ariaExpanded !== "true") return; unfold(false); more.focus({ preventScroll: true }); });
export const mine: System = /Windows/.test(agent) ? "Windows" : /Linux/.test(agent) && !/Android/.test(agent) ? "Linux" : "macOS"; system(mine);
tools(Object.keys(OS), mine, (os) => ({ terminal: OS[os].cmd, desktop: APP + OS[os].file, note: OS[os].line, guide: GUIDE }));
// (nobody installs it on a phone: there the page is sent to the computer instead)
export const pocket = /iPhone|Android.*Mobile/.test(agent) && !!navigator.share; root.classList.toggle("pocket", pocket);
if (pocket) apps.forEach((a) => { say($("span", a), "Send it to your computer"); $("path", a).setAttribute("d", "M8 10V2M4.5 5.5 8 2l3.5 3.5M3 8.5v5h10v-5"); a.href = "#top"; a.addEventListener("click", (e) => { e.preventDefault(); navigator.share({ title: "tazuna", url: location.origin + location.pathname }).catch(() => {}); }); });

// the header gets a ground of its own once the page is under way
const bar = $("header"), lift = () => bar.classList.toggle("on", scrollY > innerHeight * (bar.dataset.soon ? 0.02 : 0.3)); addEventListener("scroll", lift, { passive: true }); lift();

/** Each thing once, when a third of it is in sight. */
const plays = new Map<Element, () => void>(), once = new IntersectionObserver((es) => es.forEach((e) => { if (e.isIntersecting) { once.unobserve(e.target); plays.get(e.target)?.(); } }), { threshold: 0.35 });
export const onSight = (e: Element, go: () => void) => { plays.set(e, go); once.observe(e); };
/** What stands below the first screen comes up softly, once. */
const seen = new IntersectionObserver((es) => es.forEach((e) => { if (!e.isIntersecting) return; const t = e.target; t.classList.add(t.classList.contains("come") ? "came" : "seen"); seen.unobserve(t); }), { threshold: 0.15 });
export const comes = (what: string) => $$(what).forEach((e, i) => { if (e.getBoundingClientRect().top < innerHeight) return; e.classList.add("come"); if (e.matches(".pair, .card")) (e as HTMLElement).style.transitionDelay = `${(i % 4) * 60}ms`; seen.observe(e); });
export const inSight = (e: Element) => { const r = e.getBoundingClientRect(); return !document.hidden && r.bottom > 80 && r.top < innerHeight - 60; };
