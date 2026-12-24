import { CORD, RIBBON, silk, type View } from "./silk.ts";
import { from, idle, loops, newest, pairs, tasks, type Line } from "./numbers.ts";
import { dots, plan, tiles } from "./tiles.ts";

const $ = <T extends Element = HTMLElement>(s: string, e: ParentNode = document) => e.querySelector<T>(s)!, $$ = <T extends Element = HTMLElement>(s: string, e: ParentNode = document) => [...e.querySelectorAll<T>(s)];
const calm = matchMedia("(prefers-reduced-motion: reduce)"), root = document.documentElement, fit = (v: number) => Math.min(1, Math.max(0, v)), soft = (v: number) => { const t = fit(v); return t * t * (3 - 2 * t); };
$(".look").addEventListener("click", () => { if (root.dataset.look) delete root.dataset.look; else root.dataset.look = "light"; try { localStorage.setItem("look", root.dataset.look ?? "dark"); } catch { /* not kept then */ } });

/** One of a few. The chosen one's ground slides to it; the arrows move, as in any tab list. */
function tabs(list: HTMLElement, pick: (b: HTMLButtonElement) => void, first: (b: HTMLButtonElement) => boolean) {
  const all = $$<HTMLButtonElement>("button", list), on = document.createElement("span"); on.className = "on"; list.prepend(on);
  const lay = (b = all.find((x) => x.ariaSelected === "true")!) => { on.style.cssText = `top:0;width:${b.offsetWidth}px;height:${b.offsetHeight}px;transform:translate(${b.offsetLeft}px,${b.offsetTop}px)`; };
  const choose = (b: HTMLButtonElement) => { for (const x of all) { x.ariaSelected = String(x === b); x.tabIndex = x === b ? 0 : -1; } lay(b); pick(b); };
  for (const b of all) b.addEventListener("click", () => choose(b));
  list.addEventListener("keydown", (e) => { const d = { ArrowRight: 1, ArrowLeft: -1 }[e.key]; if (!d) return; e.preventDefault(); const b = all[(all.indexOf(document.activeElement as HTMLButtonElement) + d + all.length) % all.length]; b.focus(); choose(b); });
  choose(all.find(first) ?? all[0]); new ResizeObserver(() => lay()).observe(list);
}

const CMD: Record<string, string> = { unix: "curl -fsSL https://raw.githubusercontent.com/suwandre/tazuna/main/install.sh | sh", win: "irm https://raw.githubusercontent.com/suwandre/tazuna/main/install.ps1 | iex", app: "For macOS 13.3 or later, Windows and Linux" };
const HINT: Record<string, string> = { unix: "A 4.8 MB download. Nothing else runs until you start it.", win: "In PowerShell, with Git for Windows installed.", app: "The same conversations as in the terminal, with a window around them." };
for (const get of $$("[data-get]")) {
  const cmd = $(".cmd", get), code = $("code", cmd), copy = $<HTMLButtonElement>(".copy", cmd), page = Object.assign(document.createElement("a"), { href: "https://github.com/suwandre/tazuna/releases", textContent: "Download" }), hint = get.querySelector(".hint");
  let t = 0; const say = (w: string) => copy.replaceChildren(Object.assign(document.createElement("span"), { textContent: w }));
  tabs($(".tabs", get), (b) => { const os = b.dataset.os!; code.textContent = CMD[os]; if (hint) hint.textContent = HINT[os]; (os === "app" ? copy : page).replaceWith(os === "app" ? page : copy); }, (b) => b.dataset.os === (/Win/.test(navigator.platform) ? "win" : "unix"));
  copy.addEventListener("click", async () => { clearTimeout(t); try { await navigator.clipboard.writeText(code.textContent!); say("Copied"); } catch { getSelection()?.selectAllChildren(code); say("Selected"); } t = window.setTimeout(() => say("Copy"), 1800); });
}

const make = (tag: string, name = "", text = "") => Object.assign(document.createElement(tag), { className: name, textContent: text });
/** New words in the place of old ones; they roll in, unless they are the same. */
const say = (e: Element, text: string) => { if (e.textContent === text) return; e.textContent = text; e.classList.remove("roll"); void (e as HTMLElement).offsetWidth; e.classList.add("roll"); };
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

// what the threads are doing, from where the page is: loose behind the first screen, pulled into a cord behind the device, loose again at the end
const places = $(".places"), device = $(".device"), glass = $(".glass"), bar = $("header"), last = $(".last");
const view = (): View => {
  const w = innerWidth, h = innerHeight, small = w < 621, g = (p: number[], dy: number) => p.map((v, i) => (i % 2 ? v * h + dy : v * w)), at = glass.getBoundingClientRect(), stage = places.getBoundingClientRect(), base = { wide: [h * 0.4, h * 0.1, h * 0.6] as [number, number, number], cord: [at.top + at.height / 2, small ? 9 : 14, 5] as [number, number, number] };
  const loose = small ? [-0.3, -0.04, 0.5, -0.08, 0.5, 0.5, 1.4, 0.24] : [-0.12, 0.05, 0.4, -0.2, 0.56, 0.66, 1.12, 0.3], end = last.getBoundingClientRect().top;
  if (end < h) return { ...base, a: RIBBON, b: RIBBON, t: 0, alpha: soft((h - end) / (h * 0.7)), guide: g(small ? [1.4, 0.0, 0.5, 0.05, 0.6, 0.5, -0.4, 0.3] : [1.12, -0.1, 0.62, -0.1, 0.58, 0.72, -0.12, 0.34], end * 0.5) };
  const tight = soft((h * 0.5 - stage.top) / (h * 0.55)); if (stage.top < h * 0.6) return { ...base, a: RIBBON, b: CORD, t: tight, alpha: soft((h * 0.55 - stage.top) / (h * 0.35)) * soft(stage.bottom / (h * 0.5)) * (1 - 0.4 * Math.sin(Math.PI * tight)), guide: g(loose, stage.top * 0.4) };
  return { ...base, a: RIBBON, b: RIBBON, t: 0, alpha: 1 - soft((scrollY - h * 0.25) / (h * 0.6)), guide: g(loose, -scrollY * 0.55) };
};
const free = (e: PointerEvent) => e.button === 0 && e.pointerType === "mouse" && !(e.target as Element).closest?.("a, button, code, p, .get, .glass, header") && !!(e.target as Element).closest?.(".hero, .last, .stage");
const reins = silk($("canvas"), view, (e) => { if (!free(e)) return false; root.classList.add("pulled"); return true; }); if (!reins.ok) root.classList.add("plain");

// the conversation: which place it is at, by how far the stage has been scrolled
const steps = $$(".told li"); let at = 0;
const follow = () => { bar.classList.toggle("on", scrollY > innerHeight * 0.6); const r = places.getBoundingClientRect(), k = fit(-r.top / (r.height - innerHeight)) * 3, n = Math.min(2, Math.floor(k)); steps[n].style.setProperty("--gone", String(fit(k - n))); if (n !== at) { at = n; device.dataset.at = String(n); steps.forEach((s, i) => s.classList.toggle("now", i === n)); reins.pluck(innerHeight * 0.07); } };
addEventListener("scroll", follow, { passive: true }); follow();
steps.forEach((s, i) => s.addEventListener("click", () => scrollTo({ top: places.offsetTop + (places.offsetHeight - innerHeight) * ((i + 0.4) / 3) })));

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

// only while it is worked on: the same page on black, to compare
if (import.meta.env.DEV) { const p = make("div", "ground", "Ground"), t = make("div", "tabs"); t.role = "tablist"; t.append(...["tazuna's dark", "Black"].map((n) => Object.assign(make("button", "", n), { role: "tab" }))); p.append(t); document.body.append(p); tabs(t, (b) => { if (b.textContent === "Black") root.dataset.ground = "black"; else delete root.dataset.ground; }, (b) => b.textContent !== "Black"); }
