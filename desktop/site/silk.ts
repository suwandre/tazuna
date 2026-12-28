// The reins: some seven hundred threads, drawn on the graphics card and lit the way hair and silk are (along the thread, not across
// it). They are a loose sheet you can grab, or a cord pulled tight, on the page's own ground (`--bg`, `--ink`).
export const RIBBON = 0, CORD = 1;
export type View = { a: number; b: number; t: number; alpha: number; guide: number[]; wide: [number, number, number]; cord?: [number, number, number]; n?: number };
const SEG = 150;

const VERT = `#version 300 es
precision highp float;
uniform vec2 size; uniform float time, mixed, count, px; uniform int from, to; uniform vec2 guide[4]; uniform vec3 wide, cord, lamp; uniform vec4 pull; uniform vec2 pluck, beat;
in vec2 at; out vec3 lit; out float across; out float soft;
float gain = 1.;
float rnd(float n) { return fract(sin(n * 78.233) * 43758.5453); }
vec3 ribbon(float s, float a, float i) {
  float q = 1. - s; vec2 p = q*q*q*guide[0] + 3.*q*q*s*guide[1] + 3.*q*s*s*guide[2] + s*s*s*guide[3], d = 3.*q*q*(guide[1]-guide[0]) + 6.*q*s*(guide[2]-guide[1]) + 3.*s*s*(guide[3]-guide[2]);
  vec2 n = normalize(vec2(-d.y, d.x) + 1e-4); float w = s < .5 ? mix(wide.x, wide.y, smoothstep(0., .5, s)) : mix(wide.y, wide.z, smoothstep(.5, 1., s));
  gain = mix(.16, 1., smoothstep(.03, .46, w/size.y));
  float turn = 2.5*s - .5 + .22*sin(time*.21) + .34*a*sin(3.1*s + time*.17), fold = .30*sin(a*3.6 + s*5.2 + time*.33) + .15*sin(a*8.1 - s*8.7 - time*.27) + .05*sin(a*19. + s*13. + time*.4);
  float o = a*cos(turn) + fold, z = a*sin(turn) + .7*fold; o += (rnd(i) - .5)*.035;
  return vec3(p + n*o*w, z*w);
}
vec3 rope(float s, float a, float i) {
  float x = mix(-60., size.x + 60., s), r = sqrt(rnd(i + 3.))*cord.y, f = rnd(i + 9.)*6.2832 + x*.0125 + time*.25;
  gain = .13; float y = cord.x + r*sin(f) + sin(3.14159*s)*pluck.x*sin(pluck.y + s*2.) + cord.z*sin(x*.0021 + time*.3); return vec3(x, y, r*cos(f)*3.);
}
vec3 shape(int m, float s, float a, float i) { return m == ${RIBBON} ? ribbon(s, a, i) : rope(s, a, i); }
vec3 place(float s, float a, float i) {
  vec3 p = shape(from, s, a, i); float g0 = gain;
  if (mixed > 0.) { float t = clamp(mixed*1.5 - .5*rnd(i + 21.), 0., 1.); t = t*t*(3. - 2.*t); vec3 q = shape(to, s, a, i); p = mix(p, q, t); gain = mix(g0, gain, t); }
  vec2 d = p.xy - pull.xy; float g = exp(-dot(d, d)/52000.); p.xy += pull.zw*g; p.z += length(pull.zw)*g*.5; return p;
}
void main() {
  float i = float(gl_InstanceID), a = (i + .5)/count*2. - 1., s = at.x; vec3 p = place(s, a, i); float power = gain; vec3 q = place(s + .004, a, i), T = normalize(q - p + 1e-5);
  float r = rnd(i + 5.), deep = p.z/size.y, blur = clamp(abs(deep - .02)*3.4 - .25, 0., 4.), w = (.62 + .35*r + blur)*max(1., px*.5);
  vec3 L = normalize(vec3(lamp.xy - p.xy, lamp.z)), H = normalize(L + vec3(0., 0., 1.));
  vec3 c; for (int k = 0; k < 3; k++) { float f = float(k) - 1.; vec3 t = normalize(T + vec3(.028*f, -.02*f, .035*f)); float h = dot(t, H), l = dot(t, L); c[k] = .035 + .10*sqrt(max(0., 1. - l*l)) + 1.15*pow(max(0., 1. - h*h), 64.)+ .34*pow(max(0., 1. - h*h), 11.); }
  float seen = smoothstep(-.5, .25, deep); lit = c*(.3 + .7*r*r + step(.982, r)*1.6)*(.35 + .65*seen)*power*(1. + beat.y*exp(-pow((s - beat.x)*7., 2.)))/(1. + 1.5*blur); soft = blur; across = at.y;
  vec2 n = normalize(vec2(-T.y, T.x) + 1e-5); p.xy += n*at.y*w; vec2 v = p.xy/size*2. - 1.; gl_Position = vec4(v.x, -v.y, 0., 1.);
}`;
const FRAG = `#version 300 es
precision highp float; in vec3 lit; in float across, soft; out vec4 o; void main() { float e = 1. - abs(across); o = vec4(lit*mix(smoothstep(0., .75, e), e*e, min(1., soft)), 1.); }`;
const FULL = `#version 300 es
out vec2 uv; void main() { uv = vec2((gl_VertexID << 1) & 2, gl_VertexID & 2); gl_Position = vec4(uv*2. - 1., 0., 1.); }`;
const BLUR = `#version 300 es
precision highp float; in vec2 uv; out vec4 o; uniform sampler2D pic; uniform vec2 way; void main() { vec3 c = texture(pic, uv).rgb*.1964; for (int i = 1; i < 5; i++) { float w = i == 1 ? .1748 : i == 2 ? .1222 : i == 3 ? .0671 : .0377; c += (texture(pic, uv + way*float(i)*1.6).rgb + texture(pic, uv - way*float(i)*1.6).rgb)*w; } o = vec4(c, 1.); }`;
const LAST = `#version 300 es
precision highp float; in vec2 uv; out vec4 o; uniform sampler2D pic, glow; uniform float alpha, time; uniform vec3 ground, ink; float n(vec2 p) { return fract(sin(dot(p, vec2(12.9898, 78.233)) + time)*43758.5453); }
void main() { vec3 g = texture(glow, uv).rgb, c = texture(pic, uv).rgb + g*.55; c = (1. - exp(-c*1.5))*alpha; c += (n(gl_FragCoord.xy) - .5)/160.*step(.001, alpha); o = vec4(ground + (ink - ground)*c, 1.); }`;

export function silk(canvas: HTMLCanvasElement, view: (now: number) => View, grab: (e: PointerEvent) => boolean) {
  const calm = matchMedia("(prefers-reduced-motion: reduce)"), gl = canvas.getContext("webgl2", { alpha: false, antialias: false, powerPreference: "low-power" });
  if (!gl) { canvas.remove(); return { send() {}, pluck() {}, stop() {}, ok: false, ms: () => 0 }; }
  const hdr = !!gl.getExtension("EXT_color_buffer_float") && !!gl.getExtension("EXT_float_blend"), program = (v: string, f: string) => { const p = gl.createProgram()!; for (const [t, s] of [[gl.VERTEX_SHADER, v], [gl.FRAGMENT_SHADER, f]] as const) { const x = gl.createShader(t)!; gl.shaderSource(x, s); gl.compileShader(x); if (!gl.getShaderParameter(x, gl.COMPILE_STATUS)) console.error(gl.getShaderInfoLog(x)); gl.attachShader(p, x); } gl.bindAttribLocation(p, 0, "at"); gl.linkProgram(p); const u: Record<string, WebGLUniformLocation | null> = {}; return { p, u: (n: string) => (u[n] ??= gl.getUniformLocation(p, n)) }; };
  const threads = program(VERT, FRAG), blur = program(FULL, BLUR), last = program(FULL, LAST), strip = new Float32Array((SEG + 1) * 4); for (let i = 0; i <= SEG; i++) strip.set([i / SEG, -1, i / SEG, 1], i * 4);
  const vao = gl.createVertexArray(), none = gl.createVertexArray(); gl.bindVertexArray(vao); gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer()); gl.bufferData(gl.ARRAY_BUFFER, strip, gl.STATIC_DRAW); gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
  const target = () => ({ f: gl.createFramebuffer()!, t: gl.createTexture()!, w: 0, h: 0 }), full = target(), half = [target(), target()];
  const fit = (x: typeof full, w: number, h: number) => { x.w = w; x.h = h; gl.bindTexture(gl.TEXTURE_2D, x.t); gl.texImage2D(gl.TEXTURE_2D, 0, hdr ? gl.RGBA16F : gl.RGBA8, w, h, 0, gl.RGBA, hdr ? gl.HALF_FLOAT : gl.UNSIGNED_BYTE, null); for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, k, v); gl.bindFramebuffer(gl.FRAMEBUFFER, x.f); gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, x.t, 0); };
  let w = 0, h = 0, d = 1, ground = [0, 0, 0], ink = [1, 1, 1], frame = 0, before = 0, clock = 40, spent = 0, gone = false, blank = false;
  // where it is held, how far it has been pulled (on a spring), the lamp that follows the pointer, and a cord that was plucked
  const hold = { x: 0, y: 0, dx: 0, dy: 0, vx: 0, vy: 0, tx: 0, ty: 0, on: false }, lamp = { x: 0, y: 0, tx: 0, ty: 0, moved: false }, cord = { a: 0, p: 0 }, beat = { at: 9, way: 1 };
  const draw = (now: number) => {
    const dt = Math.min(0.04, (now - before) / 1000 || 0.016), v = view(now), t0 = performance.now(); before = now; clock += dt;
    if (!lamp.moved) { lamp.tx = w * (0.56 + 0.26 * Math.sin(clock * 0.23)); lamp.ty = h * (0.34 + 0.2 * Math.cos(clock * 0.19)); } lamp.x += (lamp.tx - lamp.x) * Math.min(1, dt * 3); lamp.y += (lamp.ty - lamp.y) * Math.min(1, dt * 3);
    const k = hold.on ? 190 : 62, c = hold.on ? 24 : 3.4; for (let i = 0; i < 2; i++) { const e = dt / 2; hold.vx += ((hold.tx - hold.dx) * k - hold.vx * c) * e; hold.vy += ((hold.ty - hold.dy) * k - hold.vy * c) * e; hold.dx += hold.vx * e; hold.dy += hold.vy * e; } if (!hold.on) { hold.tx *= 1 - Math.min(1, dt * 7); hold.ty *= 1 - Math.min(1, dt * 7); }
    beat.at += dt * 1.25 * beat.way; cord.p += dt * 26; cord.a *= Math.exp(-dt * 3.1); if (v.alpha <= 0.002) { if (!blank) { gl.bindFramebuffer(gl.FRAMEBUFFER, null); gl.clearColor(ground[0], ground[1], ground[2], 1); gl.clear(gl.COLOR_BUFFER_BIT); blank = true; } return; } blank = false;
    const n = v.n ?? 720, P = threads.u; gl.useProgram(threads.p); gl.bindVertexArray(vao); gl.bindFramebuffer(gl.FRAMEBUFFER, full.f); gl.viewport(0, 0, full.w, full.h); gl.clearColor(0, 0, 0, 1); gl.clear(gl.COLOR_BUFFER_BIT); gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE);
    gl.uniform2f(P("size"), w, h); gl.uniform1f(P("time"), clock); gl.uniform1f(P("mixed"), v.t); gl.uniform1f(P("count"), n); gl.uniform1f(P("px"), d); gl.uniform1i(P("from"), v.a); gl.uniform1i(P("to"), v.b); gl.uniform2fv(P("guide"), v.guide); gl.uniform3fv(P("wide"), v.wide); gl.uniform3fv(P("cord"), v.cord ?? [0, 0, 0]); gl.uniform3f(P("lamp"), lamp.x, lamp.y, h * 0.42); gl.uniform4f(P("pull"), hold.x, hold.y, hold.dx, hold.dy); gl.uniform2f(P("pluck"), cord.a, cord.p); gl.uniform2f(P("beat"), beat.at, beat.at > -0.5 && beat.at < 1.5 ? 5 : 0);
    gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, (SEG + 1) * 2, n); gl.disable(gl.BLEND); gl.bindVertexArray(none);
    gl.useProgram(blur.p); gl.uniform1i(blur.u("pic"), 0); for (const [i, from, x, y] of [[0, full, 1, 0], [1, half[0], 0, 1], [0, half[1], 2.6, 0], [1, half[0], 0, 2.6]] as [number, typeof full, number, number][]) { const to = half[i]; gl.bindFramebuffer(gl.FRAMEBUFFER, to.f); gl.viewport(0, 0, to.w, to.h); gl.bindTexture(gl.TEXTURE_2D, from.t); gl.uniform2f(blur.u("way"), x / to.w, y / to.h); gl.drawArrays(gl.TRIANGLES, 0, 3); }
    gl.useProgram(last.p); gl.bindFramebuffer(gl.FRAMEBUFFER, null); gl.viewport(0, 0, canvas.width, canvas.height); gl.uniform1i(last.u("pic"), 0); gl.uniform1i(last.u("glow"), 1); gl.uniform1f(last.u("alpha"), v.alpha); gl.uniform3fv(last.u("ground"), ground); gl.uniform3fv(last.u("ink"), ink); gl.uniform1f(last.u("time"), clock % 7); gl.activeTexture(gl.TEXTURE1); gl.bindTexture(gl.TEXTURE_2D, half[1].t); gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, full.t); gl.drawArrays(gl.TRIANGLES, 0, 3); spent = performance.now() - t0;
  };
  // drifting by itself it is drawn 30 times a second (its slow waves look the same, and a screen of 120 asked four times that of the graphics
  // card for as long as the page was open); moved, pulled, plucked or scrolled as often as the screen shows
  let stirred = 0; const drifts = (now: number) => now - stirred > 1500 && !hold.on && Math.abs(hold.dx) + Math.abs(hold.dy) + Math.abs(hold.vx) + Math.abs(hold.vy) < 0.5 && cord.a < 0.2 && !(beat.at > -0.5 && beat.at < 1.5);
  const run = (now: number) => { frame = 0; if (gone) return; if (!drifts(now) || now - before > 29) draw(now); if (!calm.matches && !document.hidden && !blank) frame = requestAnimationFrame(run); }, wake = () => { if (!frame && !gone) frame = requestAnimationFrame(run); }, stir = () => { stirred = performance.now(); wake(); };
  // the page's own two colours; what glows goes a little past the ink in dark, never past black in light
  const tint = () => { const c = getComputedStyle(document.documentElement), hex = (n: string) => { const v = c.getPropertyValue(n).trim(), f = v.length < 5 ? v.replace(/[0-9a-f]/gi, "$&$&") : v; return [1, 3, 5].map((i) => parseInt(f.slice(i, i + 2), 16) / 255); }; ground = hex("--bg"); ink = hex("--ink"); if (ink[0] > ground[0]) ink = ink.map((x) => Math.min(1, x * 1.08)); blank = false; stir(); };
  const size = () => { const r = canvas.getBoundingClientRect(); w = r.width; h = r.height; d = Math.min(devicePixelRatio, w > 1000 ? 1.75 : 2); if (!w) return; canvas.width = Math.round(w * d); canvas.height = Math.round(h * d); fit(full, canvas.width, canvas.height); for (const x of half) fit(x, Math.round(canvas.width / 4), Math.round(canvas.height / 4)); blank = false; stir(); };
  tint(); const o = new ResizeObserver(size), look = new MutationObserver(tint), off = new AbortController(), on = { signal: off.signal, passive: true } as const; o.observe(canvas); look.observe(document.documentElement, { attributeFilter: ["data-look"] }); size(); lamp.x = lamp.tx = w * 0.6; lamp.y = lamp.ty = h * 0.3;
  addEventListener("pointermove", (e) => { if (calm.matches) return; stirred = performance.now(); if (e.pointerType === "mouse") { lamp.moved = true; lamp.tx = e.clientX; lamp.ty = e.clientY; } if (hold.on) { hold.tx = e.clientX - hold.x; hold.ty = e.clientY - hold.y; } else if (e.pointerType === "mouse" && Math.hypot(hold.dx, hold.dy) < 60) { hold.x = e.clientX; hold.y = e.clientY; hold.tx = Math.max(-46, Math.min(46, hold.tx + e.movementX * 0.9)); hold.ty = Math.max(-46, Math.min(46, hold.ty + e.movementY * 0.9)); } }, on);
  addEventListener("pointerdown", (e) => { if (calm.matches || !grab(e)) return; hold.on = true; hold.x = e.clientX; hold.y = e.clientY; hold.dx = hold.dy = hold.vx = hold.vy = hold.tx = hold.ty = 0; document.documentElement.classList.add("held"); }, on);
  for (const k of ["pointerup", "pointercancel", "blur"]) addEventListener(k, () => { if (!hold.on) return; hold.on = false; hold.tx = hold.ty = 0; document.documentElement.classList.remove("held"); }, on);
  document.addEventListener("visibilitychange", stir, on); addEventListener("scroll", stir, on); calm.addEventListener("change", wake, on);
  return { /** A light that runs along the threads: 1 from the hand, -1 back to it. */ send: (way: 1 | -1) => { beat.way = way; beat.at = way > 0 ? -0.2 : 1.2; wake(); }, pluck: (n: number) => { cord.a = n; cord.p = 0; wake(); }, stop: () => { gone = true; o.disconnect(); look.disconnect(); off.abort(); cancelAnimationFrame(frame); gl.getExtension("WEBGL_lose_context")?.loseContext(); }, ok: true, ms: () => spent };
}
