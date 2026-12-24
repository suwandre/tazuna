import { BANDS, CORD, RIBBON, silk, type Band, type View } from "./silk.ts";
import { idle, pairs } from "./numbers.ts";

const $ = <T extends Element = HTMLElement>(s: string, e: ParentNode = document) => e.querySelector<T>(s)!, $$ = <T extends Element = HTMLElement>(s: string, e: ParentNode = document) => [...e.querySelectorAll<T>(s)];
const calm = matchMedia("(prefers-reduced-motion: reduce)"), root = document.documentElement, fit = (v: number) => Math.min(1, Math.max(0, v)), soft = (v: number) => { const t = fit(v); return t * t * (3 - 2 * t); };
$(".look").addEventListener("click", () => { if (root.dataset.look) delete root.dataset.look; else root.dataset.look = "light"; try { localStorage.setItem("look", root.dataset.look ?? "dark"); } catch { /* not kept then */ } dispatchEvent(new Event("scroll")); });

/** One of a few. The chosen one's ground slides to it; the arrows move, as in any tab list. */
function tabs(list: HTMLElement, pick: (b: HTMLButtonElement) => void, first: (b: HTMLButtonElement) => boolean) {
  const all = $$<HTMLButtonElement>("button", list), on = document.createElement("span"); on.className = "on"; list.prepend(on);
  const lay = (b = all.find((x) => x.ariaSelected === "true")!) => { on.style.width = `${b.offsetWidth}px`; on.style.transform = `translateX(${b.offsetLeft}px)`; };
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

// memory: a row for each tool, as high as it has threads; the canvas lays its threads into them
const rows = $(".rows"), thick = () => (innerWidth < 621 ? 0.42 : 0.62); let list = idle.mac;
const lay = () => { const k = thick(); rows.style.setProperty("--air", innerWidth < 621 ? "20px" : "22px"); rows.replaceChildren(...list.map(([who, n], i) => { const d = document.createElement("div"), p = document.createElement("p"), s = document.createElement("span"), b = document.createElement("b"), t = document.createElement("i"); b.textContent = `${n} MiB`; p.append(who, b); t.textContent = `${Math.round(n / list[0][1])} times tazuna`; s.style.cssText = `display:grid;align-items:center;height:${(n * k).toFixed(2)}px`; if (i) s.append(t); d.append(p, s); return d; })); };
tabs($(".memory .tabs"), (b) => { list = idle[b.dataset.on!]; $(".memory .now").textContent = String(list[0][1]); lay(); }, (b) => b.dataset.on === "mac"); addEventListener("resize", lay);
const bands = (): Band[] => { const k = thick(); return [...rows.children].map((d, i) => { const r = d.lastElementChild!.getBoundingClientRect(); return { y: r.top + r.height / 2, h: list[i][1] * k, n: list[i][1], lit: i ? 0.8 : 2.4, x: r.left }; }); };

// what the threads are doing, from where the page is
const places = $(".places"), device = $(".device"), glass = $(".glass"), bar = $("header"), last = $(".last");
const calmer = (t: number) => 1 - 0.5 * Math.sin(Math.PI * t); // (dimmer on the way from one shape to the next, where they cross the words)
const view = (): View => {
  const w = innerWidth, h = innerHeight, small = w < 621, light = root.dataset.look === "light", g = (p: number[], dy: number) => p.map((v, i) => (i % 2 ? v * h + dy : v * w)), at = glass.getBoundingClientRect(), base = { light, wide: [h * 0.4, h * 0.1, h * 0.6] as [number, number, number], cord: [at.top + at.height / 2, small ? 9 : 14, 5] as [number, number, number], bands: bands() };
  const guide = g(small ? [-0.3, -0.04, 0.5, -0.08, 0.5, 0.5, 1.4, 0.24] : [-0.12, 0.05, 0.4, -0.2, 0.56, 0.66, 1.12, 0.3], -scrollY * 0.55), end = last.getBoundingClientRect().top;
  if (end < h) return { ...base, a: RIBBON, b: RIBBON, t: 0, alpha: soft((h - end) / (h * 0.7)), guide: g(small ? [1.4, 0.0, 0.5, 0.05, 0.6, 0.5, -0.4, 0.3] : [1.12, -0.1, 0.62, -0.1, 0.58, 0.72, -0.12, 0.34], end * 0.5) };
  const cord = soft((h * 0.95 - places.getBoundingClientRect().top) / (h * 0.85)), chart = soft((h * 1.56 - rows.getBoundingClientRect().top) / (h * 0.8)), out = soft(rows.getBoundingClientRect().bottom / (h * 0.3));
  return chart > 0 ? { ...base, a: CORD, b: BANDS, t: chart, alpha: out * calmer(chart), guide } : { ...base, a: RIBBON, b: CORD, t: cord, alpha: calmer(cord), guide };
};
const free = (e: PointerEvent) => e.button === 0 && e.pointerType === "mouse" && !(e.target as Element).closest?.("a, button, code, p, .get, .glass, header") && !!(e.target as Element).closest?.(".hero, .last, .memory, .stage");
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
$$(".top > *, .pair, .card, .fine, .last .lead, .last .get").forEach((e, i) => { if (e.getBoundingClientRect().top < innerHeight) return; e.classList.add("come"); if (e.matches(".pair, .card")) e.style.transitionDelay = `${(i % 4) * 60}ms`; seen.observe(e); }); seen.observe($(".pairs"));
