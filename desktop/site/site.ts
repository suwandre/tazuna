import { threads } from "./threads.ts";
import { idle, pairs } from "./numbers.ts";

const $ = <T extends Element = HTMLElement>(s: string, e: ParentNode = document) => e.querySelector<T>(s)!, $$ = <T extends Element = HTMLElement>(s: string, e: ParentNode = document) => [...e.querySelectorAll<T>(s)];
const calm = matchMedia("(prefers-reduced-motion: reduce)");

// light or dark: the system's, until one is picked
$(".look").addEventListener("click", () => { const r = document.documentElement, dark = r.dataset.look ? r.dataset.look === "dark" : matchMedia("(prefers-color-scheme: dark)").matches; r.dataset.look = dark ? "light" : "dark"; try { localStorage.setItem("look", r.dataset.look); } catch { /* not kept then */ } });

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

// the threads leave the end of "reins.", and the rein runs under the word
const top = $(".cloth"), end = $(".end"), word = $(".reins"), exit = () => (innerWidth < 1000 ? top.clientWidth * 0.5 : top.clientWidth * 0.66);
const under = (e: HTMLElement, c: HTMLElement, k: number) => { const r = e.getBoundingClientRect(), b = c.getBoundingClientRect(); return { x: r.right - b.left + 6, y: r.top - b.top + r.height * k, line: r.left - b.left + r.height * 0.02 }; };
threads(top, $("canvas", top), () => ({ ...under(word, top, 0.855), exit: exit() }));
threads(end, $("canvas", end), () => innerWidth < 621 ? { x: -10, y: end.clientHeight - 176, line: -10, up: 1 - 300 / end.clientHeight, down: 1 - 128 / end.clientHeight } : { x: -10, y: end.clientHeight * 0.86, line: -10 }, 46, -0.1, 0.96);

// the rein goes on down the page, behind what it links, as far as you have read
const line = $<SVGPathElement>(".rein path"), main = $("main");
let from = 0, to = 1;
const lead = () => {
  const m = main.getBoundingClientRect(), mid = (s: string, dx = 0.5, dy = 0.5) => { const r = $(s).getBoundingClientRect(); return [r.left - m.left + r.width * dx, r.top - m.top + r.height * dy]; }, phone = innerWidth < 1000;
  const pts = [[top.offsetLeft + exit(), -4], mid(".one .pic", phone ? 0.5 : 0.8), mid(".two .pic", phone ? 0.5 : 0.22), mid(".three .pic", 0.5, 0.4)];
  line.setAttribute("d", pts.slice(1).reduce((d, [x, y], i) => { const [a, b] = pts[i], k = (y - b) * 0.52; return `${d}C${a} ${b + k} ${x} ${y - k} ${x} ${y}`; }, `M${pts[0]}`)); from = 0; to = pts[3][1]; follow();
};
const follow = () => { const seen = innerHeight * 0.62 - main.getBoundingClientRect().top; line.style.strokeDashoffset = calm.matches ? "0" : String(1 - Math.min(1, Math.max(0, (seen - from) / (to - from)))); };
let asked = 0; addEventListener("scroll", () => { asked ||= requestAnimationFrame(() => { asked = 0; follow(); }); }, { passive: true });
new ResizeObserver(lead).observe(main); void document.fonts.ready.then(lead);

// one tile, one mebibyte: columns of five, the last tile as high as what is left of it
const seen = new IntersectionObserver((es) => es.forEach((e) => e.isIntersecting && (e.target.classList.add("seen"), seen.unobserve(e.target))), { threshold: 0.2 });
const COLS = Math.ceil(282 / 5) * 14 - 3, tile = (n: number) => { let d = ""; for (let i = 0; i < Math.ceil(n); i++) { const x = Math.floor(i / 5) * 14, y = (4 - (i % 5)) * 14, k = Math.max(2, Math.min(1, n - i) * 11); d += `M${x} ${(y + 11 - k).toFixed(1)}h11v${k.toFixed(1)}h-11z`; } return [Math.ceil(n / 5), d] as const; };
const rows = $(".rows");
tabs($(".weight .tabs"), (b) => {
  $(".weight .now").textContent = String(idle[b.dataset.on!][0][1]);
  rows.innerHTML = idle[b.dataset.on as "mac"].map(([who, n], i) => { const [cols, d] = tile(n); return `<div class="row${i ? "" : " us"}"><span class="who">${who}</span><span class="field"><svg viewBox="0 0 ${cols * 14 - 3} 67" style="width:calc((100% - 92px) * ${((cols * 14 - 3) / COLS).toFixed(4)});animation-delay:${i * 45}ms" aria-hidden="true"><path d="${d}"/></svg><span class="n">${n} MiB</span></span></div>`; }).join("");
}, (b) => b.dataset.on === "mac");
seen.observe(rows);

const x = (v: number) => `calc((100% - var(--room)) * ${(v / 23).toFixed(4)})`, usd = (v: number) => `$${v.toFixed(2)}`, box = $(".pairs");
box.innerHTML = `<div class="pair top"><span></span><span class="track"></span><span>Judge, of 10</span></div>` + pairs.map(([what, us, cc, a, b]) => `<div class="pair"><b>${what}</b><span class="track"><i class="join" style="left:${x(us)};width:${x(cc - us)}"></i><i class="dot cc" style="left:${x(cc)}"></i><i class="dot us" style="left:${x(us)}"></i><span class="usd l" style="left:${x(us)}">${usd(us)}</span><span class="less" style="left:${x((us + cc) / 2)}">${Math.round((1 - us / cc) * 100)}% less</span><span class="usd r" style="left:${x(cc)}">${usd(cc)}</span></span><span class="judge"><b>${a.toFixed(2)}</b> and ${b.toFixed(2)}</span></div>`).join("");
seen.observe(box);
