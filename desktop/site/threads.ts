// The threads in the cloth: they leave one point (the end of a word) and fan out over it. Drawn once, still while nobody touches
// them; a pointer that passes plucks them, and once they have come to rest nothing runs.
const calm = matchMedia("(prefers-reduced-motion: reduce)"), smooth = (a: number, b: number, x: number) => { const t = Math.min(1, Math.max(0, (x - a) / (b - a))); return t * t * (3 - 2 * t); };
type From = { x: number; y: number; line: number; exit?: number; up?: number; down?: number };

export function threads(cloth: HTMLElement, canvas: HTMLCanvasElement, from: () => From, n = 72, up = -0.06, down = 1.12): () => void {
  const c = canvas.getContext("2d")!;
  let w = 0, h = 0, o: From, born = 0, px = 0, py = 0, vy = 0, force = 0, phase = 0, frame = 0, last = 0;
  // where thread `t` (0 the top one, 1 the last) is at `x`: spread by the way it has gone, with folds that grow along it
  const at = (t: number, x: number) => {
    const s = (x - o.x) / (w * 1.02 - o.x), open = Math.pow(smooth(0, 1.05, s), 0.86), a = o.up ?? up, b = o.down ?? down, end = h * (a + (b - a) * t), fold = open * h * Math.min(1, (b - a) * 1.6);
    let y = o.y + (end - o.y) * open + fold * (0.052 * Math.sin(5.2 * s + t * 3.4) + 0.03 * Math.sin(11 * s - t * 6.2 + 1.3) + 0.012 * Math.sin(23 * s + t * 13));
    if (force) { const d = y - py; y += force * Math.exp(-((x - px) ** 2) / 26000) * Math.exp(-(d * d) / 9000) * Math.cos(phase - Math.abs(d) / 60) * 26; }
    return y;
  };
  const draw = (now: number) => {
    const grown = calm.matches ? 1 : Math.min(1, (now - born) / 1500), ease = 1 - Math.pow(1 - grown, 3), reach = o.x + (w + 20 - o.x) * ease;
    c.clearRect(0, 0, w, h); c.lineCap = "round"; c.lineJoin = "round";
    for (let i = 0; i < n; i++) {
      const t = i / (n - 1), near = 0.5 + 0.5 * Math.sin(t * 17 + 0.6); c.beginPath(); c.moveTo(o.x, o.y);
      for (let x = o.x + 6; x < reach; x += 9) c.lineTo(x, at(t, x));
      c.strokeStyle = `rgb(243 236 220 / ${(0.13 + 0.3 * near * near).toFixed(3)})`; c.lineWidth = 0.7 + 0.5 * near; c.stroke();
    }
    // the rein: under the word, then with the threads, then down and out of the cloth where the page's line takes it up
    const p = new Path2D(), long = w - o.line + h * 1.4, wide = w - o.x, turn = o.x + wide * 0.62; p.moveTo(o.line, o.y); p.lineTo(o.x, o.y);
    if (o.exit == null) for (let x = o.x; x < w + 20; x += 9) p.lineTo(x, at(0.42, x));
    else { p.bezierCurveTo(o.x + wide * 0.34, o.y, turn, o.y + h * 0.03, turn, o.y + h * 0.27); p.bezierCurveTo(turn, o.y + h * 0.48, o.exit, h * 0.78, o.exit, h); }
    c.setLineDash([long]); c.lineDashOffset = long * (1 - ease); c.strokeStyle = "rgb(250 245 232)"; c.lineWidth = 3; c.stroke(p); c.setLineDash([]);
  };
  const run = (now: number) => {
    const dt = Math.min(0.05, (now - last) / 1000); last = now; phase += dt * 15; force *= Math.exp(-dt * 2.6); if (Math.abs(force) < 0.02) force = 0;
    draw(now); frame = force || now - born < 1500 ? requestAnimationFrame(run) : 0;
  };
  const go = () => { if (!frame) { last = performance.now(); frame = requestAnimationFrame(run); } };
  const size = () => { const r = cloth.getBoundingClientRect(), d = Math.min(2, devicePixelRatio); w = r.width; h = r.height; canvas.width = Math.round(w * d); canvas.height = Math.round(h * d); c.setTransform(d, 0, 0, d, 0, 0); o = from(); if (!frame) draw(performance.now()); };
  let gone = false; const wide = new ResizeObserver(size), met = new IntersectionObserver((e) => { if (!e[0].isIntersecting) return; met.disconnect(); born = performance.now(); size(); go(); }, { threshold: 0.05 });
  wide.observe(cloth); met.observe(cloth); void document.fonts.ready.then(() => gone || size());
  cloth.addEventListener("pointermove", (e) => {
    if (calm.matches || e.pointerType === "touch") return;
    const r = cloth.getBoundingClientRect(), y = e.clientY - r.top; vy = Math.abs(y - py) + Math.abs(e.clientX - r.left - px); px = e.clientX - r.left; py = y;
    if (vy > 2 && vy < 400 && px > o.x) { if (force < 0.15) phase = 0; force = Math.min(1, force + vy / 220); go(); }
  }, { passive: true });
  return () => { gone = true; wide.disconnect(); met.disconnect(); cancelAnimationFrame(frame); };
}
