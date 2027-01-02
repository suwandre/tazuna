// The drawings of what was measured (numbers.ts has the figures): the bills as threads, the tests as dots, the memory as tiles, and the table beside
// another tool. The first page shows the newest bills, the page of the numbers all of them.
import { beside, before, from, idle, loops, NEEDS, newest, pairs, pc, tasks, type Line, type System } from "./numbers.ts";
import { $, $$, calm, make, mine, onSight, rise, say, tabs, times } from "./shared.ts";
import { threads, type End } from "./threads.ts";
import { dots, plan, tiles } from "./tiles.ts";

const tag = make("div", "tag");

/** `first`: the system it opens with. */
export function memory(first: string = mine) {
  // memory: a pile of tiles for each tool, one tile for each tazuna
  const piles = $(".piles"); let list = idle.macOS.list, chosen = "OpenCode";
  const heap = tiles($("canvas", piles), () => $$(".in", piles).map((e) => ({ box: e.getBoundingClientRect(), flat: innerWidth <= 760 })), (px) => $$(".in", piles).forEach((e, i) => e.style.setProperty("--tall", `${px[i].toFixed(1)}px`)));
  const choose = (who: string) => { chosen = who; const i = list.findIndex(([w]) => w === who), [a, b] = $$(".says b"); $$("button", piles).forEach((b, k) => b.setAttribute("aria-pressed", String(k === i))); say(a, who); say(b, times(list[i][1] / list[0][1])); heap.choose(i); };
  const pile = (system: System) => {
    ({ list } = idle[system]); piles.style.setProperty("--n", String(list.length)); if (!list.some(([w]) => w === chosen)) chosen = "OpenCode"; $(".lowest").textContent = `Lowest in ${idle[system].first} of 17 measurements on ${system}.`; $(".which").textContent = system === "Windows" ? "tazuna 0.9.0, December 2026" : "tazuna 0.4.24, December 2026"; $<HTMLAnchorElement>(".memory .fine a").href = `https://github.com/suwandre/tazuna/blob/main/${system === "Windows" ? "bench/PC.md#090-round-windows-2026-12-23" : "docs/PC-0424.md"}`; const one = list[0][1]; say($(".memory .now"), String(one)); piles.querySelectorAll("button").forEach((b) => b.remove());
    piles.append(...list.map(([who, n]) => { const b = make("button") as HTMLButtonElement, box = make("span", "in"), name = make("span", "who", who); box.append(make("span", "x", times(n / one))); name.append(make("small", "", `${n} MiB`)); b.type = "button"; b.append(box, name); b.ariaLabel = `${who}: ${n} MiB, ${times(n / one)} tazunas`; for (const k of ["pointerenter", "focus", "click"]) b.addEventListener(k, () => choose(who)); return b; }));
    heap.count(list.map(([, n]) => n / one)); choose(chosen);
  };
  tabs($(".memory .tabs"), (b) => pile(b.textContent as System), (b) => b.textContent === first);
  piles.addEventListener("pointermove", (e) => { const r = piles.getBoundingClientRect(); if (e.pointerType === "mouse") heap.mouse(e.clientX - r.left, e.clientY - r.top); }); piles.addEventListener("pointerleave", () => heap.mouse(-999, -999));
  // the mark is there whole as it comes into sight; as soon as the piles have their room on the screen it comes apart into them. Half in sight it waits a little for the rest
  let soon = 0, when = Infinity; const stay = () => { clearTimeout(soon); when = Infinity; }, build = () => { stay(); piles.classList.add("up"); heap.build(); }, within = (ms: number) => { const at = performance.now() + ms; if (at >= when || piles.classList.contains("up")) return; stay(); when = at; soon = window.setTimeout(build, ms); };
  if (calm.matches) piles.classList.add("up"); else new IntersectionObserver(([e]) => { const part = e.intersectionRect.height / Math.min(e.boundingClientRect.height, innerHeight - 64); if (part > 0.1) heap.show(true); if (part > 0.8 || (part > 0.1 && e.boundingClientRect.top < 0)) within(260); else if (part > 0.5) within(900); if (!e.isIntersecting && e.boundingClientRect.top > 0) { stay(); piles.classList.remove("up"); heap.show(false); } }, { threshold: [0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 0.95, 1] }).observe(piles);
}

export function tests() {
  // the tests: a dot for each, and which run it was under the pointer
  const seenBy = plan(tasks);
  $(".five").append(...loops.map(([who, missed], i) => {
    const a = make("article"), c = document.createElement("canvas"), gone = seenBy.set(missed), n = gone.size; a.append(make("h3", "", who), make("p", "off", String(seenBy.total - n)), c, make("p", "q", n ? `missed ${n}` : "missed none")); c.role = "img"; c.ariaLabel = `${who}: ${seenBy.total - n} of ${seenBy.total} hidden tests passed.`;
    const d = dots(c, gone, !i); onSight(c, () => { setTimeout(d.play, i * 90); rise($(".off", a), i * 90, 1300); });
    c.addEventListener("pointermove", (e) => { const at = d.at(e.offsetX, e.offsetY); if (at < 0) return void tag.remove(); const r = seenBy.of(at), out = Array.from({ length: r.tests }, (_, k) => gone.has(r.from + k)).filter(Boolean).length; tag.replaceChildren(make("b", "", `${r.task}, ${r.low ? "low" : "high"} effort`), `run ${r.run + 1}: ${r.tests - out} of ${r.tests} passed`); a.append(tag); tag.style.cssText = `left:${Math.min(Math.max(e.offsetX, 70), c.clientWidth - 70)}px;top:${c.offsetTop + e.offsetY}px`; }); c.addEventListener("pointerleave", () => tag.remove());
    return a;
  }));
}

export function table() {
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
}

const all = (each: number[]) => each.reduce((n, v) => n + v, 0), off = (us: number, they: number) => Math.round((1 - us / they) * 100), dollars = (n: number) => `$${n.toFixed(n < 1 ? 3 : 2)}`;

export function bill() {
  // the bills: each one a thread that climbs task by task. The first drawing is tazuna's own agent beside others, on one model; the small ones are Claude Code
  const ROUNDS = [
    { ...newest, tail: "for the same twenty tasks", words: "Real issues from real projects, twice each, all on DeepSeek V4.1 Flash. All three solved 35 or 36 of 40. Next to pi, the whole bill is 16% less." },
    { ...before, tail: "for the same fourteen tasks", words: "The round before it: five agents, six runs of each task, all on DeepSeek V4.1 Flash. tazuna's bill was the lowest of the five. The next one, pi's, was 3% higher." },
  ];
  const spun = $(".spun"), cloth = $<HTMLCanvasElement>("canvas", spun), ends = $(".ends", spun), leads = $("svg", spun); let round = ROUNDS[0], labels = new Map<string, HTMLElement>(), paths = new Map<string, SVGPathElement>();
  /** The words at the ends of the threads: each as near to its own as the others leave room for, with a line across. */
  const LEAD = innerWidth <= 760 ? 16 : 30, place = (at: End[]) => { const GAP = 27, list = [...at].sort((a, b) => a.y - b.y), ys = list.map((e) => e.y); for (let n = 0; n < 40; n++) for (let i = 1; i < ys.length; i++) { const by = GAP - (ys[i] - ys[i - 1]); if (by > 0.1) { ys[i - 1] -= by / 2; ys[i] += by / 2; } } list.forEach((e, i) => { const l = labels.get(e.who), p = paths.get(e.who); if (!l || !p) return; l.style.transform = `translateY(${ys[i].toFixed(1)}px)`; l.firstElementChild!.textContent = dollars(e.sum); p.setAttribute("d", `M0 ${e.y.toFixed(1)}C${(LEAD * 0.53).toFixed(1)} ${e.y.toFixed(1)} ${(LEAD * 0.47).toFixed(1)} ${ys[i].toFixed(1)} ${LEAD} ${ys[i].toFixed(1)}`); }); };
  const weave = threads(cloth, false, place), number = $(".sum .off span");
  const lay = (i: number) => {
    round = ROUNDS[i]; const [[, us]] = round.bills, [most, they] = round.bills.reduce((a, b) => (all(b[1]) > all(a[1]) ? b : a)), n = round.tasks.length;
    labels = new Map(round.bills.map(([who]) => { const e = make("p"); e.append(make("b"), make("span", "", who)); return [who, e]; })); ends.replaceChildren(...labels.values()); paths = new Map(round.bills.map(([who]) => [who, document.createElementNS("http://www.w3.org/2000/svg", "path")])); leads.replaceChildren(...paths.values());
    weave.set(round.bills); say(number, String(off(all(us), all(they)))); $(".sum h3").replaceChildren(`less than ${most}, `, make("span", "", round.tail)); $(".sum .how").textContent = round.words; const [a, z] = $$(".span span", spun); a.textContent = "First task"; z.textContent = `All ${n}`; cloth.ariaLabel = `The bills of ${n} tasks: ${round.bills.map(([who, each]) => `${who} ${dollars(all(each))}`).join(", ")}.`;
  }, both = spun.parentElement!.querySelector<HTMLElement>(".sum .tabs"); if (both) tabs(both, (b) => lay(b.textContent!.startsWith("20") ? 0 : 1), (b) => b.textContent!.startsWith("20")); else lay(0);
  let lastY = -1; cloth.addEventListener("pointermove", (e) => {
    if (e.pointerType === "mouse" && lastY >= 0) weave.brush(e.offsetX, lastY, e.offsetY); lastY = e.offsetY; const n = round.tasks.length, i = Math.min(n - 1, Math.max(0, Math.ceil((e.offsetX / cloth.clientWidth) * n) - 1)), sums = weave.sums((i + 1) / n).sort((a, b) => b.sum - a.sum);
    tag.replaceChildren(make("b", "", `After task ${i + 1} of ${n}, ${round.tasks[i]}`), ...sums.map((s) => { const p = make("span", s.who === "tazuna" ? "us" : ""); p.append(make("span", "", s.who), make("span", "", dollars(s.sum))); return p; })); tag.classList.add("sums"); spun.append(tag); const x = ((i + 1) / n) * cloth.clientWidth, half = tag.offsetWidth / 2; spun.style.setProperty("--at", `${x}px`); spun.classList.add("read"); tag.style.cssText = `left:${Math.min(Math.max(x, half), cloth.clientWidth - half)}px;top:${Math.min(...sums.map((s) => s.y)) + 2}px`;
  }); cloth.addEventListener("pointerleave", () => { lastY = -1; tag.remove(); tag.classList.remove("sums"); spun.classList.remove("read"); });
  onSight(cloth, () => { weave.play(); rise(number, 200, 2600); });
}

/** The same work beside Claude Code, once for each model and effort. */
export function couples() {
  const small = pairs.map(([what, us, cc, a, b], i) => {
    const p = make("article", "pair"), c = document.createElement("canvas"); p.innerHTML = `<h3>${what}</h3><p class="off"><span>${off(all(us), all(cc))}</span><small>%</small></p><dl><div><dt>Claude Code</dt><dd>$${all(cc).toFixed(2)}</dd></div><div><dt>tazuna</dt><dd>$${all(us).toFixed(2)}</dd></div></dl><p class="q">Judged <b>${a.toFixed(2)}</b> and ${b.toFixed(2)} of 10</p>`; c.ariaHidden = "true"; $(".off", p).after(c); $(".pairs").append(p);
    const t = threads(c, true, () => {}); t.set([["tazuna", us], ["Claude Code", cc]]); return () => setTimeout(t.play, i * 130);
  });
  onSight($(".pairs"), () => { small.forEach((go) => go()); $$(".pair .off span").forEach((x, i) => rise(x, i * 130, 1700)); });
}
