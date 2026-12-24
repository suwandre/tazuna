// Two pictures drawn from small pieces. `tiles`: memory in tazuna's own icon, one icon for each tazuna that would fit; they stand
// together as the mark first, then go to the tool they count for. `dots`: every hidden test of a round, one dot each.
import type { Miss } from "./numbers.ts";

const MARK = "M5.5 5h3V4h3v1h-3v1h-3zM5.5 7h3v1h-3zM4.5 9h4v1h-4zM9.5 6h1v6h-4v-1h3z";
/** The mark's own squares, in its 16 by 16 grid. */
const CELLS = [[5.5, 5], [6.5, 5], [7.5, 5], [8.5, 4], [9.5, 4], [10.5, 4], [5.5, 7], [6.5, 7], [7.5, 7], [4.5, 9], [5.5, 9], [6.5, 9], [7.5, 9], [9.5, 6], [9.5, 7], [9.5, 8], [9.5, 9], [9.5, 10], [9.5, 11], [8.5, 11], [7.5, 11], [6.5, 11]];
const calm = matchMedia("(prefers-reduced-motion: reduce)");
type Tile = { x: number; y: number; s: number; vx: number; vy: number; vs: number; p: number; l: number; o: number; pile: number; row: number; full: number; hx: number; hy: number; hs: number; tx: number; ty: number; ts: number; wait: number };

function paint(size: number, ground: [string, string], glyph: string, edge: string) {
  const c = document.createElement("canvas"), g = c.getContext("2d")!; c.width = c.height = Math.max(4, Math.ceil(size)); const n = c.width, r = n * 0.225, f = g.createLinearGradient(0, 0, 0, n); f.addColorStop(0, ground[0]); f.addColorStop(1, ground[1]);
  g.fillStyle = f; g.beginPath(); g.roundRect(0, 0, n, n, r); g.fill(); if (n > 24) { const e = Math.max(1, n / 44); g.strokeStyle = edge; g.lineWidth = e; g.beginPath(); g.roundRect(e / 2, e / 2, n - e, n - e, r - e / 2); g.stroke(); }
  g.save(); g.scale(n / 16, n / 16); g.translate(8, 8); g.scale(1.16, 1.16); g.translate(-8, -8); g.fillStyle = glyph; g.fill(new Path2D(MARK)); g.restore(); return c;
}

/** `areas` are the boxes the piles stand in (tall ones stack up from the ground, flat ones run to the right). */
export function tiles(canvas: HTMLCanvasElement, areas: () => { box: DOMRect; flat: boolean }[], heights: (px: number[]) => void) {
  const g = canvas.getContext("2d")!; let all: Tile[] = [], counts: number[] = [], pick = 0, up = calm.matches, there = calm.matches, w = 0, h = 0, d = 1, frame = 0, before = 0, big = 1, cx = 0, cy = 0, dim: HTMLCanvasElement, lit: HTMLCanvasElement; const mouse = { x: -999, y: -999 };
  const sprites = () => { const light = document.documentElement.dataset.look === "light"; dim = light ? paint(big * d, ["#d9d4c9", "#cfc9bd"], "#8d877b", "#23221e14") : paint(big * d, ["#2b2925", "#24221f"], "#8a847a", "#ffffff17"); lit = paint(big * d, ["#34322d", "#1d1c19"], "#f3efe6", light ? "#00000000" : "#ffffff3d"); };
  /** Where every tile stands: in the mark, and in its pile. */
  const aim = () => {
    const at = canvas.getBoundingClientRect(), boxes = areas(), top = Math.max(...counts) - 0.08, flat = boxes[0].flat; w = at.width; h = at.height; let pitch: number, per = 1;
    if (flat) { const { width } = boxes[0].box, height = 48; while ((width / Math.ceil(top / (per + 1))) * (per + 1) <= height) per++; pitch = Math.min(height / per, width / Math.ceil(top / per)); }
    else { const { width, height } = boxes[0].box; while (Math.ceil(top / per) * (width / per) > height) per++; pitch = width / per; }
    const want: { pile: number; row: number; x: number; y: number; part: number }[] = [], tall: number[] = [];
    counts.forEach((n, i) => { const b = boxes[i].box, x0 = b.left - at.left, y0 = flat ? b.top - at.top : b.bottom - at.top; let k = 0; for (let left = n; left > 0.08; left--, k++) { const a = k % per, r = Math.floor(k / per); want.push({ pile: i, row: r, part: left > 0.92 ? 1 : left, x: x0 + (flat ? r : a) * pitch, y: flat ? y0 + a * pitch : y0 - (r + 1) * pitch }); } tall.push(flat ? per * pitch : Math.ceil(k / per) * pitch); }); heights(tall);
    let sub = 1; while (CELLS.length * sub * sub < want.length) sub++; const cell = flat ? w / 9 : Math.min(h * 0.84, w * 0.42) / 8, step = cell / sub; cx = flat ? w / 2 : w * 0.74; cy = flat ? h * 0.3 : h * 0.45; const ox = cx - 8 * cell, oy = cy - 8 * cell;
    const spots = CELLS.flatMap(([a, b]) => Array.from({ length: sub * sub }, (_, k) => [ox + (a + (k % sub) / sub) * cell, oy + (b + Math.floor(k / sub) / sub) * cell])).sort((a, b) => a[0] - b[0] || a[1] - b[1]);
    const S = spots.length, more = S - want.length, last = Math.max(1, ...want.map((t) => t.row)); let next = 0, was = all; big = Math.max(pitch, step) * 0.9;
    all = spots.map(([hx, hy], i) => { const spare = Math.floor(((i + 1) * more) / S) > Math.floor((i * more) / S), t = spare ? want[(i * 7) % want.length] : want[next++], o = was.length ? was[Math.floor((i * was.length) / S)] : null;
      const n: Tile = { x: hx, y: hy, s: 0, vx: 0, vy: 0, vs: 0, p: 1, l: 1, o: 0, ...(o && { x: o.x, y: o.y, s: o.s, l: o.l, o: o.o }), pile: spare ? -1 : t.pile, row: t.row, full: t.part, hx, hy, hs: step * 0.9, tx: t.x + pitch * 0.05, ty: t.y + pitch * 0.05, ts: spare ? 0 : pitch * 0.9, wait: 0 };
      n.wait = up ? Math.random() * 0.12 + (t.row / last) * 0.3 : 0; return n; });
    sprites();
  };
  const step = (dt: number) => {
    let busy = false; for (const t of all) {
      if (t.wait > 0) { t.wait -= dt; busy = true; continue; }
      const X = up ? t.tx : t.hx, Y = up ? t.ty : t.hy, Z = up ? t.ts : t.hs, k = 74, c = 12.6; t.vx += ((X - t.x) * k - t.vx * c) * dt; t.vy += ((Y - t.y) * k - t.vy * c) * dt; t.vs += ((Z - t.s) * k - t.vs * 16) * dt; t.x += t.vx * dt; t.y += t.vy * dt; t.s += t.vs * dt;
      const near = Math.hypot(t.x + t.s / 2 - mouse.x, t.y + t.s / 2 - mouse.y), L = !up || t.pile === pick || t.pile === 0 ? 1 : Math.max(0, 0.75 - near / 150), P = up ? t.full : 1, O = there ? 1 : 0; t.l += (L - t.l) * Math.min(1, dt * 9); t.p += (P - t.p) * Math.min(1, dt * 7); t.o += (O - t.o) * Math.min(1, dt * 5);
      if (Math.abs(X - t.x) + Math.abs(Y - t.y) + Math.abs(Z - t.s) > 0.08 || Math.abs(t.vx) + Math.abs(t.vy) > 0.6 || Math.abs(L - t.l) + Math.abs(P - t.p) + Math.abs(O - t.o) > 0.012) busy = true; else { t.x = X; t.y = Y; t.s = Z; t.vx = t.vy = t.vs = 0; t.l = L; t.p = P; t.o = O; }
    } return busy;
  };
  const draw = () => { g.setTransform(d, 0, 0, d, 0, 0); g.clearRect(0, 0, w, h); for (const t of all) { if (t.s < 0.5 || t.o < 0.01) continue; const cut = 1 - t.p, y = t.y + t.s * cut; for (const [pic, a] of [[dim, 1], [lit, t.l]] as const) { if (a < 0.02) continue; g.globalAlpha = a * t.o; g.drawImage(pic, 0, pic.height * cut, pic.width, Math.max(1, pic.height * t.p), t.x, y, t.s, t.s * t.p); } } };
  const run = (now: number) => { frame = 0; let left = Math.min(0.05, Math.max(0.008, (now - before) / 1000)), busy = false; // (a frame can be dated before the wake that asked for it)
    before = now; while (left > 0) { busy = step(Math.min(left, 0.009)); left -= 0.009; } draw(); if (busy) frame = requestAnimationFrame(run); }, wake = () => { if (frame || !all.length) return; before = performance.now(); frame = requestAnimationFrame(run); };
  const settle = () => { for (const t of all) { t.wait = 0; Object.assign(t, up ? { x: t.tx, y: t.ty, s: t.ts, p: t.full } : { x: t.hx, y: t.hy, s: t.hs, p: 1 }); } };
  const size = () => { const r = canvas.getBoundingClientRect(); if (!r.width || !counts.length) return; d = Math.min(devicePixelRatio, 2.5); canvas.width = Math.round(r.width * d); canvas.height = Math.round(r.height * d); aim(); settle(); wake(); };
  new ResizeObserver(size).observe(canvas); new MutationObserver(() => { sprites(); wake(); }).observe(document.documentElement, { attributeFilter: ["data-look", "data-ground"] });
  return {
    /** Other numbers: the tiles walk from the old piles to the new. */
    count(n: number[]) { const first = !counts.length; counts = n; if (first) return size(); aim(); if (calm.matches) settle(); wake(); },
    /** In sight: the mark comes; then `build` sends the tiles off to their piles. Out of sight below, it starts over. */
    show(on: boolean) { if (calm.matches || there === on) return; there = on; if (!on) { up = false; settle(); for (const t of all) t.o = 0; } wake(); },
    build() { if (up) return; up = true; const last = Math.max(1, ...all.map((t) => t.row)); for (const t of all) { t.wait = Math.random() * 0.22 + (t.row / last) * 0.5; const a = Math.atan2(t.y - cy, t.x - cx), f = 90 + Math.random() * 160; t.vx = Math.cos(a) * f; t.vy = Math.sin(a) * f - 60; } wake(); },
    choose(i: number) { if (i === pick) return; pick = i; if (up && !calm.matches) for (const t of all) if (t.pile === i && !t.wait) t.vy -= 52 + t.row * 5; wake(); },
    mouse(x: number, y: number) { mouse.x = x; mouse.y = y; wake(); },
  };
}

/** One dot for each hidden test, 24 across and 17 down for each effort; what was missed comes last, in its own colour. */
export function dots(canvas: HTMLCanvasElement, missed: Set<number>, ours: boolean) {
  const g = canvas.getContext("2d")!, W = 24, H = 34, n = W * H; let t = calm.matches ? 9 : 0, frame = 0, before = 0, on = calm.matches;
  const draw = () => {
    const c = getComputedStyle(canvas), d = Math.min(devicePixelRatio, 2.5), w = canvas.clientWidth, h = canvas.clientHeight, k = w / W, gap = h - k * H; if (!w) return; if (canvas.width !== Math.round(w * d)) { canvas.width = Math.round(w * d); canvas.height = Math.round(h * d); } g.setTransform(d, 0, 0, d, 0, 0); g.clearRect(0, 0, w, h); const ink = c.getPropertyValue(ours ? "--ink" : "--dot"), bad = c.getPropertyValue("--bad");
    for (let i = 0; i < n; i++) { const half = i < n / 2 ? 0 : 1, j = i - (half * n) / 2, x = Math.floor(j / 17), y = (j % 17) + half * 17, gone = missed.has(i), s = Math.min(1, Math.max(0, (t - (x / W) * 0.55 - (y / H) * 0.5 - (gone ? 0.75 : 0)) / 0.32)); if (!s) continue; const pop = s < 1 ? 1 - Math.pow(1 - s, 3) * Math.cos(s * 7) : 1; g.fillStyle = gone ? bad : ink; g.beginPath(); g.arc((x + 0.5) * k, (y + 0.5) * k + half * gap, Math.max(0, k * (gone ? 0.42 : 0.3) * pop), 0, 7); g.fill(); }
  };
  const run = (now: number) => { frame = 0; t += Math.min(0.05, Math.max(0, now - before) / 1000); before = now; draw(); if (t < 2.4) frame = requestAnimationFrame(run); };
  new ResizeObserver(draw).observe(canvas); new MutationObserver(() => requestAnimationFrame(draw)).observe(document.documentElement, { attributeFilter: ["data-look", "data-ground"] });
  return { play() { if (on) return; on = true; before = performance.now(); if (!frame) frame = requestAnimationFrame(run); }, at(x: number, y: number) { const k = canvas.clientWidth / W, gap = canvas.clientHeight - k * H, half = y > canvas.clientHeight / 2 ? 1 : 0, r = Math.floor((y - half * gap) / k) - half * 17, c = Math.floor(x / k); return r < 0 || r > 16 || c < 0 || c >= W ? -1 : (half * n) / 2 + c * 17 + r; } };
}

/** The eight tasks and their hidden tests: three runs of each, at high effort and then at low. */
export function plan(tasks: [string, number][]) {
  const runs = [0, 1].flatMap((low) => tasks.flatMap(([task, tests], i) => [0, 1, 2].map((run) => ({ low, task, i, run, tests })))); let at = 0; const placed = runs.map((r) => { const from = at; at += r.tests; return { ...r, from }; });
  return { total: at, of: (i: number) => placed.find((r) => i >= r.from && i < r.from + r.tests)!, set: (m: Miss[]) => new Set(m.flatMap(([low, i, run, n]) => { const r = placed.find((r) => r.low === low && r.i === i && r.run === run)!; return Array.from({ length: n }, (_, k) => r.from + r.tests - n + k); })) };
}
