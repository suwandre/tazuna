import { RIBBON, silk, type View } from "./silk.ts";
import film from "./film.json";
import { bill } from "./figures.ts";
import { loops, newest, weighs } from "./numbers.ts";
import { $, $$, OS, calm, comes, fit, inSight, make, picked, pocket, rise, root, soft, tabs, wait } from "./shared.ts";
import { threads } from "./threads.ts";
import { braid } from "./scenes/braid.ts"; import { makes } from "./scenes/makes.ts"; import { recall } from "./scenes/recall.ts"; import { shop } from "./scenes/shop.ts"; import { sky } from "./scenes/sky.ts";
import talkDark from "./img/talk-dark.avif"; import talkLight from "./img/talk-light.avif"; import reviewDark from "./img/review-dark.avif"; import reviewLight from "./img/review-light.avif"; import usageDark from "./img/usage-dark.avif"; import usageLight from "./img/usage-light.avif";

// (the figures had their place on this page until 2027; links to them from elsewhere still find them)
if (/^#(cost|tests|memory|from)$/.test(location.hash)) location.replace(`./numbers/${location.hash}`);

// (in the opening the line stays away until it is asked for; then it is copied already. What to know about the file comes with the file)
const slip = $(".slip"), way = $(".line-way"), tellIt = (of: "app" | "line" | "") => {
  const os = picked, o = OS[os], text = of === "app" ? o.app : `${o.line ?? "Paste it into your terminal."} It is a ${weighs[os]} MB download.`; slip.hidden = !of || !text; way.ariaExpanded = String(of === "line"); if (slip.hidden) return; slip.dataset.of = of; $(".hint", slip).innerHTML = text!; if (of === "line") $(".copy", slip).click();
};
slip.hidden = true; way.addEventListener("click", () => tellIt(way.ariaExpanded === "true" ? "" : "line")); $(".brief a.app").addEventListener("click", () => { if (!pocket) tellIt("app"); });
addEventListener("keydown", (e) => { if (e.key === "Escape" && !slip.hidden) { const inside = slip.contains(document.activeElement); tellIt(""); if (inside) way.focus({ preventScroll: true }); } }); addEventListener("pointerdown", (e) => { const t = e.target as Element; if (!slip.hidden && !t.closest(".slip, .line-way")) tellIt(""); });

// what the threads are doing, from where the page is: a loose sheet gathered at the terminal, then behind the three places, and loose again at the end
const ride = $(".ride"), glass = $(".stack"), set = $(".set"), last = $(".last");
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
const seenNow = () => inSight(glass) && device.dataset.at === "0";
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
const tilt = $(".tilt"), follow = () => { if (calm.matches) return; const top = tilt.getBoundingClientRect().top; if (top < innerHeight * 1.2 && top > -innerHeight) pane.style.setProperty("--lean", (1 - soft((innerHeight - top) / (innerHeight * 0.72))).toFixed(3)); };
addEventListener("scroll", follow, { passive: true }); follow();

// what it does besides: each a small scene to try, with its own file (scenes/)
shop(); braid(); makes(); recall(); sky();

// what it cost beside two others; the rest of the figures has a page of its own
bill();

// what happens in the cards, once each time they come into view
const WAYS = [["Claude plan", "Claude"], ["ChatGPT plan", "GPT"], ["OpenRouter", "Kimi"], ["DeepSeek", "DeepSeek"], ["Google", "Gemini"], ["Z.ai", "GLM"], ["xAI", "Grok"], ["Your computer", "Qwen"]], wheels = $$(".wheel ul"), N = WAYS.length;
wheels.forEach((w, k) => w.replaceChildren(...[...WAYS, ...WAYS, ...WAYS].map((p) => make("li", "", p[k]))));
/** Both wheels at one pair: where it comes from first, then the model. */
const turn = (i: number, ms: number) => wheels.forEach((w, n) => [...w.children].forEach((l, k) => { l.classList.toggle("on", k === i); (l as HTMLElement).style.cssText = `transform:translateY(${(w.clientHeight - 52) / 2 - i * 52}px);transition:${ms ? `transform ${ms}ms ${n * 170}ms cubic-bezier(.3,1.2,.4,1),color .4s ${n * 170}ms` : "none"}`; })); turn(N, 0);
const PLAY: Record<string, (c: HTMLElement, on: () => boolean) => Promise<void>> = {
  models: async (_, on) => { let i = N; while (on()) { await wait(1700); if (!on()) break; turn(++i, 560); if (i === 2 * N) { await wait(900); turn((i = N), 0); } } },
};
const live = new Set<Element>(), stage = new IntersectionObserver((es) => es.forEach((e) => { const c = e.target as HTMLElement; if (!e.isIntersecting) return void live.delete(c); if (live.has(c)) return; live.add(c); void PLAY[c.dataset.play!](c, () => live.has(c)); }), { threshold: 0.5 });
if (!calm.matches) $$("[data-play]").forEach((c) => stage.observe(c));
const MODE: Record<string, [string, string][]> = { plan: [["no", "Not yet, only a plan"], ["no", "Not yet, only a plan"]], ask: [["asks", "Asks you"], ["asks", "Asks you"]], auto: [["does", "Does it"], ["asks", "Asks you"]], full: [["does", "Does it"], ["does", "Does it"]] };
tabs($(".modes .tabs"), (b) => $$(".modes p b").forEach((e, i) => { [e.dataset.is, e.textContent] = MODE[b.dataset.mode!][i]; }), (b) => b.dataset.mode === "auto");
$(".grid").addEventListener("pointermove", (e) => $$(".card").forEach((c) => { const r = c.getBoundingClientRect(); c.style.setProperty("--x", `${(e as PointerEvent).clientX - r.left}px`); c.style.setProperty("--y", `${(e as PointerEvent).clientY - r.top}px`); }), { passive: true });

comes(".why li, .top > *, .both, .views .ways, .app-part .ways, .trio > *, .sum, .card, .cost .fine, .last .lead, .last .get");
void begin();
