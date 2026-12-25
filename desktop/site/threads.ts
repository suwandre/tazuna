// A bill that grows task by task, drawn as a thread. Every tool's starts from the same hand; how high it ends is what it cost. The fine lines
// between the dearest one and tazuna's are the money that stayed with you.
export type Bill = [who: string, each: number[]];
export type End = { who: string; y: number; sum: number };

const calm = matchMedia("(prefers-reduced-motion: reduce)"), fit = (v: number) => Math.min(1, Math.max(0, v)), soft = (v: number) => { const t = fit(v); return t * t * (3 - 2 * t); };
/** The sum after `u` of the tasks (0 to 1), on a curve through every task's own sum that never falls (tangents: the harmonic mean of both sides). */
function climb(each: number[]) {
  const n = each.length, sums = [0]; for (const v of each) sums.push(sums[sums.length - 1] + v); const lean = sums.map((_, i) => (i === 0 ? each[0] : i === n ? each[n - 1] : (2 * each[i - 1] * each[i]) / (each[i - 1] + each[i])));
  return (u: number) => { const x = fit(u) * n, i = Math.min(n - 1, Math.floor(x)), t = x - i, q = t * t, c = q * t; return (2 * c - 3 * q + 1) * sums[i] + (c - 2 * q + t) * lean[i] + (3 * q - 2 * c) * sums[i + 1] + (c - q) * lean[i + 1]; };
}
type Thread = { who: string; at: (u: number) => number; was: Float64Array; to: Float64Array; seen: number; want: number };

/** `place` hears, with each picture, where every thread stands and what it has come to (the page's own words stand there). */
export function threads(canvas: HTMLCanvasElement, small: boolean, place: (ends: End[]) => void) {
  const g = canvas.getContext("2d")!, M = small ? 70 : 220, STRANDS = small ? 9 : 26, WIDE = small ? 4 : 12.5, TIME = small ? 1.7 : 3.1; let all: Thread[] = [], w = 0, h = 0, d = 1, p = calm.matches ? 1 : 0, going = false, k = 1, rest = 0, clock = 0, frame = 0, before = 0, us = "", other = "", ground = "";
  const plucks: { who: string; u: number; t: number; up: number }[] = [], top = small ? 10 : 18, foot = small ? 6 : 12;
  const ink = () => { const c = getComputedStyle(canvas); us = c.getPropertyValue("--win"); other = c.getPropertyValue("--thread"); ground = c.getPropertyValue("--bg"); };
  const high = (t: Thread, u: number) => { const x = fit(u) * M, i = Math.min(M - 1, Math.floor(x)), f = x - i, e = soft(k), v = (a: Float64Array) => a[i] + (a[i + 1] - a[i]) * f; return h - foot - (h - top - foot) * (v(t.was) + (v(t.to) - v(t.was)) * e); };
  const bend = (t: Thread, u: number) => { let y = 0; for (const o of plucks) if (o.who === t.who) y += o.up * Math.exp(-4.2 * o.t) * Math.cos(27 * o.t) * Math.exp(-((((u - o.u) * w) / (small ? 46 : 105)) ** 2)); return y; };
  const draw = () => {
    if (!w || !all.length) return; g.setTransform(d, 0, 0, d, 0, 0); g.clearRect(0, 0, w, h); g.lineCap = "round"; g.lineJoin = "round"; const mine = all[0], dear = all.filter((t) => t.want).reduce((a, b) => (b.to[M] > a.to[M] ? b : a)), last = Math.floor(p * M), wide = WIDE * (all.length > 3 ? 0.6 : 1) * Math.min(1, w / (small ? 100 : 520));
    // what stayed
    g.strokeStyle = us; g.lineWidth = 1; const pitch = small ? 5 : 7; for (let x = pitch; x <= p * w - 1; x += pitch) { const u = x / w, a = high(dear, u) + bend(dear, u), b = high(mine, u) + bend(mine, u); if (b - a < 3) continue; g.globalAlpha = (0.1 + 0.3 * u) * soft((p * w - x) / 60); g.beginPath(); g.moveTo(x, a); g.lineTo(x, b); g.stroke(); }
    for (const t of [...all].reverse()) {
      if (t.seen < 0.01) continue; const own = t === mine, ys = Array.from({ length: last + 2 }, (_, i) => { const u = Math.min(i / M, p); return high(t, u) + bend(t, u); }), turn = t.who.length * 1.7; g.strokeStyle = own ? us : other; g.lineWidth = small ? 0.8 : 0.9;
      for (let s = 0; s < STRANDS; s++) { const side = s / (STRANDS - 1) - 0.5; g.globalAlpha = t.seen * (own ? 0.62 : 0.5) * (1 - Math.abs(side) * 0.9); g.beginPath();
        for (let i = 0; i <= last + 1; i++) { const u = Math.min(i / M, p), loose = wide * soft(u / 0.3) * (1 - 0.8 * soft((u - 0.86) / 0.14)) * (0.62 + 0.38 * Math.sin(u * 11 + turn + clock * 0.7)), y = ys[i] + loose * (side * 1.7 * Math.cos(u * 7 + turn) + 0.42 * Math.sin(u * 15 + s * 1.9 + clock)); i ? g.lineTo(u * w, y) : g.moveTo(0, y); } g.stroke(); }
      // its end, held together again
      const y = ys[last + 1], r = small ? 3.2 : 4.5; g.globalAlpha = t.seen; g.fillStyle = ground; g.beginPath(); g.arc(p * w - r, y, r + 2, 0, 7); g.fill(); g.fillStyle = own ? us : other; g.beginPath(); g.arc(p * w - r, y, r, 0, 7); g.fill();
    }
    g.globalAlpha = 1; place(all.filter((t) => t.want).map((t) => ({ who: t.who, y: high(t, p), sum: t.at(p) })));
  };
  const run = (now: number) => {
    frame = 0; const dt = Math.min(0.05, Math.max(0, now - before) / 1000); before = now; let busy = false; if (going && p < 1) { p = Math.min(1, p + dt / TIME); busy = true; if (p === 1) rest = 1.4; } if (k < 1) { k = Math.min(1, k + dt / 0.9); busy = true; }
    for (const t of all) { const by = t.want - t.seen; t.seen = Math.abs(by) < 0.02 ? t.want : t.seen + by * Math.min(1, dt * 7); if (t.seen !== t.want) busy = true; } for (const o of plucks) o.t += dt; while (plucks.length && plucks[0].t > 1.3) plucks.shift();
    if (plucks.length) rest = Math.max(rest, 0.5); rest = Math.max(0, rest - dt); clock += dt * (busy ? 1 : Math.min(1, rest)); all = all.filter((t) => t.want || t.seen > 0); draw(); if (busy || rest || plucks.length) wake(false); };
  const wake = (fresh = true) => { if (frame) return; if (fresh) before = performance.now(); frame = requestAnimationFrame(run); };
  new ResizeObserver(() => { w = canvas.clientWidth; h = canvas.clientHeight; d = Math.min(devicePixelRatio, 2.5); canvas.width = Math.round(w * d); canvas.height = Math.round(h * d); ink(); draw(); }).observe(canvas);
  new MutationObserver(() => requestAnimationFrame(() => { ink(); draw(); })).observe(document.documentElement, { attributeFilter: ["data-look"] });
  return {
    /** The bills to show, tazuna's first. Others than before: the threads go over into them. */
    set(bills: Bill[]) {
      const up = bills.map(([, each]) => climb(each)), most = Math.max(...up.map((f) => f(1))), shape = (f: (u: number) => number) => Float64Array.from({ length: M + 1 }, (_, i) => f(i / M) / most), now = (t: Thread) => t.was.map((v, i) => v + (t.to[i] - v) * soft(k));
      const next = bills.map(([who], i): Thread => { const old = all.find((t) => t.who === who), to = shape(up[i]); return { who, at: up[i], to, was: old ? now(old) : to, seen: old?.seen ?? (all.length && !calm.matches ? 0 : 1), want: 1 }; }), gone = all.filter((t) => !bills.some(([who]) => who === t.who)).map((t) => ({ ...t, was: now(t), to: now(t), want: 0, seen: calm.matches ? 0 : t.seen }));
      k = all.length && !calm.matches ? 0 : 1; all = [...next, ...gone]; if (k < 1) wake(); else draw();
    },
    play() { if (going) return; going = true; wake(); },
    /** The pointer came by, from `y0` to `y1` at `x`: a thread it crossed swings. */
    brush(x: number, y0: number, y1: number) { if (calm.matches || p < 1) return; for (const t of all) { const u = x / w, y = high(t, u); if ((y0 - y) * (y1 - y) < 0 && u > 0.04 && plucks.filter((o) => o.who === t.who && o.t < 0.12).length === 0) plucks.push({ who: t.who, u, t: 0, up: Math.sign(y1 - y0) * (small ? 7 : 15) }); } if (plucks.length) wake(); },
    /** The sums after so many tasks. */
    sums: (u: number) => all.filter((t) => t.want).map((t) => ({ who: t.who, y: high(t, u), sum: t.at(u) })),
  };
}
