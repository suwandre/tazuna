// `/build`: a lead and up to three subagents, as the site's own threads. One cord leaves the lead, parts in three, and comes together again as a cord
// of three colours. Who does what can be picked; the part is then done once more.
import { $, $$, calm, fit, inSight, soft } from "../shared.ts";

/** From where on the three run apart, and from where on they run together (0 to 1 along the way). */
const APART = [0.17, 0.35], BACK = [0.69, 0.85], STRANDS = 17, LAST = [3.4, 2.5, 4.3];

export function braid() {
  const loom = $(".loom"), c = $<HTMLCanvasElement>("canvas", loom), g = c.getContext("2d")!, posts = $$(".post", loom), says = posts.map((p) => $(".state", p));
  let w = 0, h = 0, d = 1, t = calm.matches ? 99 : 0, going = false, frame = 0, before = 0, clock = 0, tall = false, ink = "", hues = ["", "", ""], ground = "", lanes = [0, 0.5, 1], middle = 0.5, knots: number[] = [];
  const again = [0, 0, 0]; /** When each part was given out (again). */
  const mouse = { x: -999, y: -999, pull: 0 };

  /** How far along the way each lane has come after `t` seconds. The lead waits for the slowest. */
  const all = () => Math.max(...LAST.map((n, k) => again[k] + n)) + 1.9, along = (k: number) => {
    if (t < 1.1) return APART[0] * soft(t / 1.1); const since = t - 1.1 - again[k];
    if (t < all()) return since < 0.8 ? APART[0] + (APART[1] - APART[0]) * soft(since / 0.8) : APART[1] + (BACK[0] - APART[1]) * fit((since - 0.8) / LAST[k]);
    return BACK[0] + (1 - BACK[0]) * soft((t - all()) / 1.7);
  };
  const tell = () => {
    const up = along(0), ready = [0, 1, 2].map((k) => along(k) >= BACK[0] - 0.001), over = t > all() + 1.6, set = (i: number, name: string, words: string) => { if (says[i].textContent !== words) says[i].textContent = words; posts[i].dataset.is = name; };
    set(0, t < 1.1 ? "busy" : "done", t < 1.1 ? "Writes the plan" : ready.every(Boolean) ? "Checked it all" : "Plan is ready");
    for (let k = 0; k < 3; k++) set(k + 1, ready[k] ? "done" : along(k) > APART[1] - 0.02 ? "busy" : "", ready[k] ? "Done" : along(k) > APART[1] - 0.02 ? "Works on it" : "Waits");
    set(4, over ? "done" : up > BACK[0] ? "busy" : "", over ? "Checked, and it runs" : up > BACK[0] ? "The lead checks it" : "Waits");
  };
  const look = () => { const s = getComputedStyle(loom); ink = s.getPropertyValue("--ink"); hues = ["--silk-1", "--silk-2", "--silk-3"].map((n) => s.getPropertyValue(n)); ground = s.getPropertyValue("--bg"); };
  const draw = () => {
    if (!w) return; g.setTransform(d, 0, 0, d, 0, 0); g.clearRect(0, 0, w, h); g.lineCap = "round"; g.lineJoin = "round"; const long = tall ? h : w, wide = tall ? w : h, N = Math.round(long / 9), loose = tall ? 4 : 13, rope = tall ? 4.5 : 10;
    for (let k = 0; k < 3; k++) {
      const end = along(k), hue = tall ? g.createLinearGradient(0, 0, 0, h) : g.createLinearGradient(0, 0, w, 0); hue.addColorStop(0, ink); hue.addColorStop(APART[0], ink); hue.addColorStop(APART[1] - 0.04, hues[k]); hue.addColorStop(1, hues[k]); g.strokeStyle = hue;
      const point = (u: number, s: number): [number, number] => {
        const side = s / (STRANDS - 1) - 0.5, apart = soft((u - APART[0]) / (APART[1] - APART[0])) * (1 - soft((u - BACK[0]) / (BACK[1] - BACK[0]))), cord = soft((u - BACK[1] + 0.05) / 0.07), from = 1 - soft(u / APART[0]);
        let v = (middle + (lanes[k] - middle) * apart) * wide + side * loose * (0.5 + apart) * Math.cos(u * 9 + k * 2 + clock * 0.3) * (1 - cord) * (1 - from * 0.55) + Math.sin(u * 13 + s * 1.9 + clock * 0.8) * 0.28 * loose * apart + Math.sin(u * (tall ? 30 : 46) + k * 2.094 + side * 1.5 - clock * 0.5) * rope * cord;
        const a = u * long, dx = a - (tall ? mouse.y : mouse.x), dy = v - (tall ? mouse.x : mouse.y), near = Math.exp(-(dx * dx) / 9800 - (dy * dy) / 5200); v += near * mouse.pull * (0.55 + 0.45 * Math.sin(s * 2.4)); return tall ? [v, a] : [a, v];
      };
      for (let s = 0; s < STRANDS; s++) { const side = Math.abs(s / (STRANDS - 1) - 0.5); g.globalAlpha = (0.9 - side * 0.8) * (s % 5 === 2 ? 1 : 0.7); g.lineWidth = s % 5 === 2 ? 1.5 : 0.95; g.beginPath(); for (let i = 0; i <= N; i++) { const u = Math.min(i / N, end), [x, y] = point(u, s); i ? g.lineTo(x, y) : g.moveTo(x, y); if (u >= end) break; } g.stroke(); }
      // where it has got to
      if (end > 0.01 && end < 0.999) { const [x, y] = point(end, (STRANDS - 1) / 2), r = tall ? 4 : 5.5; g.globalAlpha = 0.24; g.fillStyle = end > APART[1] - 0.05 ? hues[k] : ink; g.beginPath(); g.arc(x, y, r * 2.7 + Math.sin(clock * 4 + k) * 1.5, 0, 7); g.fill(); g.globalAlpha = 1; g.beginPath(); g.arc(x, y, r, 0, 7); g.fill(); }
      if (tall && knots.length) { const u = knots[k + 1] / h; if (end > u) { const [x, y] = point(u, (STRANDS - 1) / 2); g.globalAlpha = 1; g.fillStyle = ground; g.beginPath(); g.arc(x, y, 6, 0, 7); g.fill(); g.fillStyle = hues[k]; g.beginPath(); g.arc(x, y, 4, 0, 7); g.fill(); } }
    }
    g.globalAlpha = 1;
  };
  const run = (now: number) => { frame = 0; const dt = Math.min(0.25, (now - before) / 1000 || 0.016); if (now - before < 15) return void (frame = requestAnimationFrame(run)); before = now; clock += dt; if (going) t += dt; mouse.pull *= Math.exp(-dt * 2.6); tell(); draw(); if (inSight(loom) && !calm.matches) frame = requestAnimationFrame(run); }, wake = () => { if (!frame) { before = performance.now(); frame = requestAnimationFrame(run); } };
  const size = () => {
    w = loom.clientWidth; h = loom.clientHeight; d = Math.min(devicePixelRatio, 2); c.width = Math.round(w * d); c.height = Math.round(h * d); tall = innerWidth <= 760;
    // (the words stand on their lanes: where those run is read off the page. On a phone the three run side by side down the edge, each with a knot at its own)
    const top = loom.getBoundingClientRect().top, under = (p: HTMLElement) => (p.getBoundingClientRect().bottom - top + 20) / h; if (tall) { lanes = [12 / w, 26 / w, 40 / w]; middle = 26 / w; knots = posts.map((p) => { const r = p.getBoundingClientRect(); return r.top - top + 16; }); } else { lanes = [under(posts[1]), under(posts[2]), under(posts[3])]; middle = under(posts[0]); knots = []; } look(); draw();
  };
  new ResizeObserver(size).observe(loom); new MutationObserver(() => requestAnimationFrame(() => { look(); draw(); })).observe(document.documentElement, { attributeFilter: ["data-look"] });
  new IntersectionObserver(([e]) => { if (!e.isIntersecting) return; if (e.intersectionRatio > 0.4) going = true; wake(); }, { threshold: [0.01, 0.45] }).observe(loom); addEventListener("scroll", () => { if (!frame && inSight(loom)) wake(); }, { passive: true });
  loom.addEventListener("pointermove", (e) => { if (e.pointerType !== "mouse") return; const r = loom.getBoundingClientRect(); mouse.x = e.clientX - r.left; mouse.y = e.clientY - r.top; mouse.pull = Math.max(-26, Math.min(26, mouse.pull + (tall ? e.movementX : e.movementY) * 1.1)); wake(); });
  // somebody else does it: that part is given out again (a new lead plans anew)
  $$("select", loom).forEach((s, i) => s.addEventListener("change", () => { if (calm.matches) return; if (!i) { t = 0; again.fill(0); } else { if (t > all()) { const now = Math.max(...LAST) + 1.9 - 0.01; again.fill(0); t = Math.min(now, 1.1 + Math.max(...LAST) + 0.8); again[i - 1] = t - 1.1; } else again[i - 1] = Math.max(0, t - 1.1); } going = true; wake(); }));
  tell();
}
