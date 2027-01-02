// The browser the agent works in: a made-up shop, on which it does what it was asked for. It stops before it orders; the visitor's answer decides.
// A click into the page takes the page away from it, as in the app, and what the visitor chose there stays chosen.
import { $, $$, calm, inSight, make, soft, wait } from "../shared.ts";

const GLAZE: Record<string, string> = { persimmon: "Persimmon", celadon: "Green", night: "Night", rice: "Rice" }, PRICE = 24;

export function shop() {
  const kiln = $(".kiln"), asked = $(".asked", kiln), list = $(".steps", kiln), verdict = $(".verdict", kiln), nib = $(".nib", kiln), holds = $(".who-has b", kiln), swap = $<HTMLButtonElement>(".swap", kiln);
  const swatches = $$<HTMLButtonElement>(".glazes button", kiln), [less, more] = $$<HTMLButtonElement>(".count button", kiln), out = $("output", kiln), place = $<HTMLButtonElement>(".place", kiln), lines = $$<SVGPathElement & HTMLElement>(".lead-line path", kiln);
  /** What the visitor has set by hand, which the agent then leaves alone. */
  let own: { glaze?: boolean; many?: boolean } = {}, glaze = "persimmon", many = 1, run = 0, state: "agent" | "visitor" | "asks" | "over" = "agent";

  const paint = () => { kiln.dataset.glaze = glaze; swatches.forEach((s) => { s.ariaChecked = String(s.dataset.glaze === glaze); s.tabIndex = s.dataset.glaze === glaze ? 0 : -1; }); $(".glaze-name", kiln).textContent = GLAZE[glaze]; out.textContent = String(many); less.disabled = many < 2; more.disabled = many > 8; $("b", place).textContent = `$${many * PRICE}`; };
  const step = (...what: (string | HTMLElement)[]) => { const l = make("li"); l.append(...what); list.append(l); while (list.children.length > 5) list.firstElementChild!.remove(); }, strong = (t: string) => make("b", "", t);
  const hold = (who: typeof state) => { state = who; kiln.dataset.state = who; holds.textContent = who === "visitor" ? "It is yours. tazuna waits." : who === "asks" ? "Waits for your answer" : who === "over" ? "Done here" : "tazuna works here"; swap.textContent = who === "visitor" ? "Give it back" : "Take over"; swap.hidden = who === "over"; };

  // the line from the words to the pointer: slack while it works, taut while it waits for an answer, gone while the page is the visitor's
  const tip = { x: 0, y: 0 }, mid = (e: Element) => { const k = kiln.getBoundingClientRect(), r = e.getBoundingClientRect(); return { x: r.left - k.left + r.width * 0.55, y: r.top - k.top + r.height * 0.6 }; }; let slack = 1, at: Element | null = null;
  const line = () => {
    const k = kiln.getBoundingClientRect(), r = asked.getBoundingClientRect(), a = { x: r.right - k.left - 3, y: r.top - k.top + r.height / 2 }, dx = tip.x - a.x, dy = tip.y - a.y, far = Math.hypot(dx, dy);
    nib.style.transform = `translate(${tip.x.toFixed(1)}px,${tip.y.toFixed(1)}px)`;
    lines.forEach((p, i) => { const s = (i - 2) * 3.4, sag = slack * (far * 0.2 + i * 7) + s * 0.5; p.setAttribute("d", `M${a.x} ${(a.y + s * 0.5).toFixed(1)}C${(a.x + dx * 0.42).toFixed(1)} ${(a.y + dy * 0.18 + sag).toFixed(1)} ${(a.x + dx * 0.72).toFixed(1)} ${(a.y + dy * 0.82 + sag).toFixed(1)} ${tip.x.toFixed(1)} ${tip.y.toFixed(1)}`); });
  };
  const ease = (ms: number, each: (t: number) => void) => calm.matches ? (each(1), Promise.resolve()) : new Promise<void>((done) => { const from = performance.now(), go = (now: number) => { const t = Math.min(1, (now - from) / ms); each(soft(t)); line(); t < 1 ? requestAnimationFrame(go) : done(); }; requestAnimationFrame(go); });
  const glide = (to: Element, ms = 950) => { const a = { ...tip }; at = to; return ease(ms, (t) => { const b = mid(to); tip.x = a.x + (b.x - a.x) * t; tip.y = a.y + (b.y - a.y) * t - Math.sin(t * Math.PI) * 26; }); };
  const press = () => { nib.classList.remove("press"); void nib.offsetWidth; nib.classList.add("press"); };
  const rest = async (ms: number, me: number) => { await wait(calm.matches ? 0 : ms); while (me === run && !inSight(kiln)) await wait(300); return me === run; };

  const answer = (words: string, ...all: HTMLElement[]) => { $("p", verdict).textContent = words; $("span", verdict).replaceChildren(...all); verdict.hidden = false; verdict.classList.remove("came-up"); void verdict.offsetWidth; verdict.classList.add("came-up"); };
  const button = (name: string, words: string, go: () => void) => { const b = make("button", `btn ${name}`, words) as HTMLButtonElement; b.type = "button"; b.addEventListener("click", go); return b; };
  const mugs = () => `${many} ${GLAZE[glaze].toLowerCase()} mug${many > 1 ? "s" : ""}`;
  const ask = () => { hold("asks"); place.classList.add("marked"); void ease(420, (t) => { slack = 1 - t; }); answer(`Order ${mugs()} for $${many * PRICE}?`, button("line", "Decline", () => void end(false)), button("full", "Allow", () => void end(true))); };
  const end = async (yes: boolean) => {
    const me = ++run; verdict.hidden = true; place.classList.remove("marked"); hold(yes ? "agent" : "over");
    if (yes) { press(); await wait(calm.matches ? 0 : 420); if (me !== run) return; hold("over"); place.classList.add("bought"); $("span", place).textContent = "Ordered"; step("Ordered ", strong(mugs())); }
    void ease(600, (t) => { slack = t; }); answer(yes ? "Ordered, because you said yes." : "Not ordered, because you said no.", button("line", "Play it again", again));
  };
  const work = async (fresh: boolean) => {
    const me = ++run; hold("agent"); verdict.hidden = true; slack = 1;
    if (!(await rest(fresh ? 500 : 350, me))) return; if (fresh) step("Opened ", strong("tsuchi.example")); else step("Looked at the page again");
    if (!(await rest(fresh ? 700 : 500, me))) return;
    if (!own.glaze && glaze !== "celadon") { await glide(swatches[1]); if (me !== run) return; press(); await wait(120); glaze = "celadon"; paint(); step("Clicked ", strong("Green")); if (!(await rest(1000, me))) return; } else if (own.glaze && !fresh) step("Kept your ", strong(GLAZE[glaze].toLowerCase()));
    if (!own.many && many < 2) { await glide(more, 800); if (me !== run) return; press(); await wait(120); many = 2; paint(); step("Set it to ", strong("2")); if (!(await rest(800, me))) return; }
    await glide(place, 800); if (me !== run) return; ask();
  };
  const again = () => { own = {}; glaze = "persimmon"; many = 1; list.replaceChildren(); place.classList.remove("bought"); $("span", place).textContent = "Order"; paint(); void work(true); };
  /** The visitor clicked into the page: tazuna lets go of it at once. */
  const take = () => { if (state === "over" || state === "visitor") return; run++; verdict.hidden = true; place.classList.remove("marked"); hold("visitor"); };

  swap.addEventListener("click", () => { if (state === "visitor") void work(false); else take(); });
  const set = (s: HTMLButtonElement) => { take(); own.glaze = true; glaze = s.dataset.glaze!; paint(); };
  swatches.forEach((s) => s.addEventListener("click", () => set(s))); $(".glazes", kiln).addEventListener("keydown", (e) => { const d = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[(e as KeyboardEvent).key]; if (!d) return; e.preventDefault(); const s = swatches[(swatches.findIndex((x) => x.dataset.glaze === glaze) + d + swatches.length) % swatches.length]; set(s); s.focus(); });
  for (const [b, by] of [[less, -1], [more, 1]] as const) b.addEventListener("click", () => { take(); own.many = true; many += by; paint(); });
  place.addEventListener("click", () => { if (state === "over") return; take(); hold("over"); place.classList.add("bought"); $("span", place).textContent = "Ordered"; step("You ordered ", strong(mugs())); answer("You ordered it yourself.", button("line", "Play it again", again)); });

  paint(); hold("agent"); const first = () => { const k = kiln.getBoundingClientRect(); tip.x = k.width * 0.6; tip.y = k.height * 0.9; line(); }; first();
  new ResizeObserver(() => { if (at) Object.assign(tip, mid(at)); else first(); line(); }).observe(kiln);
  new IntersectionObserver((es, o) => { if (!es.some((e) => e.isIntersecting)) return; o.disconnect(); void work(true); }, { threshold: 0.45 }).observe(kiln);
}
