import { Check, X } from "lucide-react";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { useDialog } from "../lib/dialog";
import { aloud, type Cell, type Row, type Said } from "../lib/picture";
import { core } from "../lib/tazuna";
import { accentButton, dialogShell, quietButton, Segmented, Switch } from "./Controls";
import { say } from "./Copied";
import { STROKES } from "./Mark";

// A receipt as a picture to share (review 55: none of the harnesses beside it shows what a reply cost at all). Drawn on a
// canvas, which every web view does the same way (a page's own elements in a picture taint it in WebKit), at three times its
// size, with the window's bundled faces, so it is one picture on every system. The preview is that picture, not a likeness.

const W = 560, SLIP = 448, LEFT = (W - SLIP) / 2, PAD = 32, IN = SLIP - 2 * PAD, TOP = 52, FOOT = 64, TOOTH = 14, SCALE = 3;
const X0 = LEFT + PAD, X1 = LEFT + SLIP - PAD;
type Look = Record<"ground" | "glow" | "slip" | "slipEnd" | "edge" | "lit" | "ink" | "ink2" | "muted" | "faint" | "line" | "dash" | "ok" | "live" | "shadow", string>;
/** The window's own colours (styles.css), the slip a step above its cards: it is the only thing on the ground. In dark a little
 * less yellow than there: over a whole picture the same ink read as olive. */
const LOOKS: Record<"dark" | "light", Look> = {
  dark: { ground: "#0b0a09", glow: "#f5ebdc15", slip: "#242221", slipEnd: "#1b1a18", edge: "#46433f", lit: "#ffffff2b", ink: "#f5f1e9", ink2: "#d8d3c9", muted: "#b0aa9e", faint: "#9a9489", line: "#35322f", dash: "#4e4a45", ok: "#7cc08f", live: "#86b9db", shadow: "#000000b8" },
  light: { ground: "#ebe6dc", glow: "#ffffff8f", slip: "#fffefb", slipEnd: "#fdfbf5", edge: "#d8d2c5", lit: "#ffffff00", ink: "#23221e", ink2: "#3f3c35", muted: "#5b574f", faint: "#69655d", line: "#e6e1d6", dash: "#cbc4b4", ok: "#347045", live: "#1d5f86", shadow: "#3a2f1838" },
};
const sans = (weight: number, size: number) => `${weight} ${size}px Geist, "Segoe UI", system-ui, sans-serif`;
const serif = (size: number) => `400 ${size}px "Source Serif 4 Variable", Georgia, serif`;
/** Its faces, loaded for these words (another script's part of a face is a file of its own). */
export const faces = (words = "tazuna $0.123") => Promise.all([sans(400, 13), sans(600, 13), serif(18)].map((f) => document.fonts.load(f, words))).then(() => {}, () => {});

const both = (c: Cell): [string, string] => (typeof c === "string" ? [c, ""] : c);
const day = (at: number) => new Date(at).toLocaleDateString("en-GB", { day: "numeric", month: "long", year: "numeric" });

/** `said` on the canvas, as tall as it needs; `mine`: with the user's own words. */
export function draw(canvas: HTMLCanvasElement, said: Said, dark: boolean, mine: boolean) {
  const c = canvas.getContext("2d")!, k = LOOKS[dark ? "dark" : "light"], ops: (() => void)[] = [];
  const wide = (t: string, font: string) => { c.font = font; return c.measureText(t).width; };
  const put = (t: string, x: number, y: number, font: string, ink: string, right = false) => ops.push(() => { c.font = font; c.fillStyle = ink; c.textAlign = right ? "right" : "left"; c.fillText(t, x, y); });
  // figures under each other line up: each digit has the room of a nought (a canvas has no tabular figures)
  const figures = (t: string, font: string) => { const zero = wide("0", font); return [...t].map((ch): [string, number] => [ch, /\d/.test(ch) ? zero : c.measureText(ch).width]); };
  const long = (t: string, font: string) => figures(t, font).reduce((a, [, w]) => a + w, 0);
  const count = (t: string, right: number, y: number, font: string, ink: string) => ops.push(() => {
    let x = right - long(t, font);
    c.fillStyle = ink; c.textAlign = "center";
    for (const [ch, w] of figures(t, font)) { c.fillText(ch, x + w / 2, y); x += w; }
  });
  const cut = (t: string, font: string, most: number) => {
    if (wide(t, font) <= most) return t;
    let n = t.length;
    while (n > 1 && c.measureText(`${t.slice(0, n).trimEnd()}…`).width > most) n--;
    return `${t.slice(0, n).trimEnd()}…`;
  };
  /** In lines, broken where its language breaks them; the last one cut where there is more. As even as they go: no word is
   * left alone on the last one. */
  const lines = (t: string, font: string, most: number) => {
    let out = broken(t, font, IN);
    if (out.length > most) return [...out.slice(0, most - 1), cut(`${out[most - 1].trimEnd()} ${out[most]}`, font, IN)];
    for (let room = IN - 12; out.length > 1 && room > IN / 2; room -= 12) { const next = broken(t, font, room); if (next.length > out.length) break; out = next; }
    return out;
  };
  const broken = (t: string, font: string, room: number) => {
    const out: string[] = [""];
    for (const { segment } of new Intl.Segmenter(undefined, { granularity: "word" }).segment(t)) {
      const last = out[out.length - 1];
      // (punctuation stays with the word before it, and a hard space holds two together)
      if (last && segment.trim() && !last.endsWith("\u00a0") && !/^\p{P}+$/u.test(segment) && wide(last + segment, font) > room) { out[out.length - 1] = last.trimEnd(); out.push(segment); } else out[out.length - 1] = last + segment;
    }
    return out;
  };
  // (its dashes end with a whole one)
  const dashes = Math.round((IN + 3.5) / 6.5), rule = (y: number, dashed = false) => ops.push(() => { c.strokeStyle = dashed ? k.dash : k.line; c.lineWidth = 1; c.setLineDash(dashed ? [3, (IN - 3 * dashes) / (dashes - 1)] : []); c.beginPath(); c.moveTo(X0, y); c.lineTo(X1, y); c.stroke(); c.setLineDash([]); });
  const bar = (x: number, y: number, w: number, h: number, ink: string, alpha = 1) => ops.push(() => { c.globalAlpha = alpha; c.fillStyle = ink; c.beginPath(); c.roundRect(x, y, Math.max(w, h), h, h / 2); c.fill(); c.globalAlpha = 1; });

  let y = TOP + 30;
  // whose it is, and the day
  ops.push(() => {
    const g = c.createLinearGradient(0, y0, 0, y0 + 24); g.addColorStop(0, "#2a2824"); g.addColorStop(1, "#1d1c19");
    c.fillStyle = g; c.beginPath(); c.roundRect(X0, y0, 24, 24, 5.3); c.fill();
    if (dark) { c.strokeStyle = "#ffffff29"; c.lineWidth = 1; c.beginPath(); c.roundRect(X0 + 0.5, y0 + 0.5, 23, 23, 4.8); c.stroke(); }
    c.save(); c.translate(X0, y0); c.scale(1.5, 1.5); c.translate(0.5, 0); c.fillStyle = "#ece8df"; for (const d of STROKES) c.fill(new Path2D(d)); c.restore();
  });
  const y0 = y;
  put("tazuna", X0 + 33, y + 17, sans(600, 15), k.ink);
  if (said.at) put(day(said.at), X1, y + 16.5, sans(400, 12.5), k.faint, true);
  y += 24;
  if (mine && said.asked) {
    y += 24;
    for (const l of lines(`“${said.asked}”`, serif(18), 4)) { put(l, X0, y + 18, serif(18), k.ink2); y += 26; }
    y -= 6;
  }
  // the amount is the headline
  const words = !/^[<$]/.test(said.amount), big = serif(words ? 40 : 66);
  y += 40;
  put(said.of, X0, y, sans(500, 13), k.muted);
  y += words ? 46 : 62;
  let x = X0 - (words ? 0 : 2);
  if (said.near) { put(said.near, X0, y, serif(25), k.muted); x = X0 + wide(said.near, serif(25)) + 9; }
  put(said.amount, x, y, big, k.ink);
  y += 13;
  said.said.forEach((s, i) => { for (const l of lines(s, sans(400, 13.5), 2)) { y += 21; put(l, X0, y, sans(400, 13.5), i ? k.muted : k.ink2); } });

  if (said.rows.length) {
    const f = sans(400, 12.5), bold = sans(500, 12.5), head = sans(500, 11), small = sans(400, 10.5);
    const all: Row[] = [...said.rows, ...(said.total ? [said.total] : [])], cols = said.heads.slice(1);
    // each column as wide as it needs, the names have the rest; a share has a column of its own beside its figure
    const more = cols.map((_, i) => Math.max(0, ...all.map((r) => { const m = both(r.cells[i])[1]; return m ? long(m, small) + 5 : 0; })));
    const room = cols.map((h, i) => Math.max(wide(h, head), ...all.map((r) => long(both(r.cells[i])[0], bold) + more[i])));
    const edge: number[] = [];
    let e = X1;
    for (let i = cols.length - 1; i >= 0; i--) { edge[i] = e; e -= room[i] + 17; }
    const gutter = Math.max(0, ...all.map((r) => (r.n ? long(r.n, f) + 10 : 0))), names = e - X0 - gutter;
    y += 24; rule(y, true); y += 23;
    put(said.heads[0], X0, y, head, k.faint);
    cols.forEach((h, i) => put(h, edge[i], y, head, k.faint, true));
    y += 9; rule(y); y += 4;
    const row = (r: Row, font: string, ink: string) => {
      y += 18;
      if (r.n) count(r.n, X0 + gutter - 10, y, f, k.faint);
      if (r.own && !mine) bar(X0 + gutter, y - 7.5, names * (r.part ?? 0), 6, k.live, 0.9);
      else put(cut(r.name, font, names), X0 + gutter, y, font, ink);
      r.cells.forEach((cell, i) => { const [a, b] = both(cell); if (b) count(b, edge[i], y, small, k.faint); count(a, edge[i] - more[i], y, font, r.faint ? k.faint : a === "0" || a === "–" ? k.faint : ink); });
      y += 6;
    };
    for (const r of said.rows) row(r, f, r.faint ? k.faint : k.ink2);
    if (said.total) { y += 5; rule(y); y += 3; row(said.total, bold, k.ink); }
  }
  if (said.sums.length) {
    y += 16; rule(y, true); y += 4;
    for (const [what, amount] of said.sums) { y += 19; put(what, X0, y, sans(400, 12.5), k.ink2); count(amount, X1, y, sans(400, 12.5), k.ink2); y += 2; }
  }
  if (said.saved) {
    y += 18; rule(y, true); y += 24;
    put(said.saved.said, X0, y, sans(500, 12.5), k.ok);
    put(said.saved.bare, X1, y, sans(400, 12.5), k.faint, true);
    y += 11;
    const paid = IN * Math.max(0.02, Math.min(0.98, said.saved.part)), top = y;
    ops.push(() => { c.save(); c.beginPath(); c.roundRect(X0, top, IN, 7, 3.5); c.clip(); c.fillStyle = k.ok; c.globalAlpha = 0.42; c.fillRect(X0, top, IN, 7); c.globalAlpha = 1; c.fillStyle = k.live; c.fillRect(X0, top, paid, 7); c.restore(); });
    y += 7;
  }
  if (said.notes.length) {
    y += 8;
    for (const n of said.notes) for (const l of lines(n, sans(400, 11), 3)) { y += 16; put(l, X0, y, sans(400, 11), k.faint); }
  }
  y += 34;

  // now its height is known: the ground, the slip with its torn edge, then everything on it
  const foot = y, height = Math.ceil(foot + FOOT);
  canvas.width = W * SCALE; canvas.height = height * SCALE;
  c.scale(SCALE, SCALE);
  c.fillStyle = k.ground; c.fillRect(0, 0, W, height);
  // light from above, gone before the sides: beside a tall one the preview's own ground goes on without a seam
  const light = c.createRadialGradient(0, 0, 0, 0, 0, 1);
  light.addColorStop(0, k.glow); light.addColorStop(0.5, `${k.glow.slice(0, 7)}${Math.round(parseInt(k.glow.slice(7), 16) * 0.42).toString(16).padStart(2, "0")}`); light.addColorStop(1, `${k.glow.slice(0, 7)}00`);
  c.save(); c.translate(W / 2, -30); c.scale(W / 2 - 2, 520); c.fillStyle = light; c.fillRect(-1, 0, 2, 1); c.restore();
  const slip = new Path2D(), up = foot - TOOTH / 2, right = LEFT + SLIP;
  slip.moveTo(LEFT + 8, TOP); slip.lineTo(right - 8, TOP); slip.arcTo(right, TOP, right, TOP + 8, 8); slip.lineTo(right, up);
  for (let at = right; at > LEFT; at -= TOOTH) { slip.lineTo(at - TOOTH / 2, foot); slip.lineTo(at - TOOTH, up); }
  slip.lineTo(LEFT, TOP + 8); slip.arcTo(LEFT, TOP, LEFT + 8, TOP, 8); slip.closePath();
  const paper = c.createLinearGradient(0, TOP, 0, foot);
  paper.addColorStop(0, k.slip); paper.addColorStop(1, k.slipEnd);
  // (a shadow keeps to the canvas's own pixels, whatever its scale)
  c.save(); c.shadowColor = k.shadow; c.shadowBlur = 36 * SCALE; c.shadowOffsetY = 18 * SCALE; c.fillStyle = paper; c.fill(slip); c.restore();
  c.strokeStyle = k.edge; c.lineWidth = 0.75; c.stroke(slip);
  // the light on its upper edge, gone before the corners
  const lit = c.createLinearGradient(LEFT, 0, right, 0);
  for (const [at, ink] of [[0.03, `${k.lit.slice(0, 7)}00`], [0.3, k.lit], [0.7, k.lit], [0.97, `${k.lit.slice(0, 7)}00`]] as const) lit.addColorStop(at, ink);
  c.fillStyle = lit; c.fillRect(LEFT, TOP + 0.4, SLIP, 0.8);
  c.textBaseline = "alphabetic";
  for (const op of ops) op();
}

const MINE = "tazuna.receipt.asked";
/** The canvas as a PNG, at once (some 60 ms): `toBlob` waits for the page to be idle in Chromium, which took seconds here
 * while the button said nothing. */
const pngOf = (canvas: HTMLCanvasElement) => new Blob([Uint8Array.from(atob(canvas.toDataURL("image/png").split(",")[1]), (c) => c.charCodeAt(0))], { type: "image/png" });

/** The picture as it will be, and what to do with it. Your own words stay off it until you pick them. */
export default function ReceiptPicture({ said, onClose }: { said: Said; onClose: () => void }) {
  const dialog = useDialog(), sheet = useRef<HTMLCanvasElement>(null), timer = useRef(0);
  const [dark, setDark] = useState(() => document.documentElement.classList.contains("dark"));
  const [mine, setMine] = useState(() => localStorage.getItem(MINE) === "1"), own = !!said.asked || said.rows.some((r) => r.own);
  const [done, setDone] = useState<"copied" | "saved" | null>(null), [failed, setFailed] = useState("");
  useLayoutEffect(() => {
    let gone = false;
    const paint = () => { if (!gone && sheet.current) draw(sheet.current, said, dark, mine && own); };
    paint();
    // (another script's letters: their part of the face comes now)
    void faces([said.asked, ...said.rows.map((r) => r.name)].join(" ") || undefined).then(paint);
    return () => { gone = true; };
  }, [said, dark, mine, own]);
  useEffect(() => () => clearTimeout(timer.current), []);
  const take = async (how: "copied" | "saved") => {
    setFailed("");
    try {
      const png = pngOf(sheet.current!);
      if (how === "copied") await core.copyPicture(png);
      // (null: the save dialog was closed without a place)
      else if (!(await core.savePicture(png, `tazuna-receipt-${new Date(said.at ?? Date.now()).toLocaleDateString("sv-SE")}.png`))) return;
      setDone(how);
      say(how === "copied" ? "Copied" : "Saved");
      clearTimeout(timer.current);
      timer.current = window.setTimeout(() => setDone(null), 1800);
    } catch { setDone(null); setFailed(how === "copied" ? "Couldn’t copy the picture. Save it instead." : "Couldn’t save the picture there. Try another folder."); }
  };
  useEffect(() => {
    const keys = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
      else if (e.key.toLowerCase() === "c" && (e.metaKey || e.ctrlKey) && !e.altKey && !e.shiftKey) void take("copied");
      else return;
      e.preventDefault(); e.stopImmediatePropagation();
    };
    window.addEventListener("keydown", keys, true);
    return () => window.removeEventListener("keydown", keys, true);
  });
  // both words hold their room: the button keeps its width
  const words = (what: string, then: string, on: boolean) => <span className="grid justify-items-center *:[grid-area:1/1]"><span className={on ? "invisible" : ""}>{what}</span><span className={`inline-flex items-center gap-1 ${on ? "" : "invisible"}`}><Check size={13} strokeWidth={2} aria-hidden="true" />{then}</span></span>;
  return createPortal(
    <div onMouseDown={onClose} className="tz-fade fixed inset-0 z-50 grid place-items-center bg-scrim">
      <div ref={dialog} role="dialog" aria-modal="true" aria-label="Receipt as a picture" tabIndex={-1} onMouseDown={(e) => e.stopPropagation()} className={dialogShell(600)}>
        <div className="flex flex-none items-center gap-2 border-b border-line-soft px-4 py-2.5">
          <h2 className="min-w-0 flex-1 text-[13px] font-medium text-ink">Receipt as a picture</h2>
          <button type="button" tabIndex={0} onClick={onClose} aria-label="Close" title="Close (Esc)" className="grid size-6 flex-none place-items-center rounded text-muted hover:bg-hover hover:text-ink"><X size={15} strokeWidth={1.5} /></button>
        </div>
        {/* it comes out under the bar as a till prints one (styles.css); a tall one is drawn smaller, all of it in sight */}
        <div className="flex min-h-0 flex-1 flex-col overflow-hidden" style={{ background: LOOKS[dark ? "dark" : "light"].ground }}>
          <canvas ref={sheet} role="img" aria-label={aloud(said, mine)} className="tz-prints block min-h-0 w-full shrink object-contain" />
        </div>
        <div className="flex flex-none flex-wrap items-center gap-x-4 gap-y-2 border-t border-line-soft px-4 py-3">
          <Segmented label="Its colours" value={dark ? "dark" : "light"} options={[["dark", "Dark"], ["light", "Light"]]} onChange={(v) => setDark(v === "dark")} />
          {own && <label className="flex items-center gap-2 text-[12.5px] text-ink-2">
            <Switch on={mine} label="Show what you asked" onChange={(on) => { localStorage.setItem(MINE, on ? "1" : "0"); setMine(on); }} />What you asked</label>}
          <span className="ml-auto flex flex-none gap-2">
            <button type="button" tabIndex={0} onClick={() => void take("saved")} className={quietButton}>{words("Save…", "Saved", done === "saved")}</button>
            <button type="button" tabIndex={0} autoFocus onClick={() => void take("copied")} className={accentButton}>{words("Copy picture", "Copied", done === "copied")}</button>
          </span>
          {failed && <p role="alert" className="basis-full text-right text-[12px] text-bad">{failed}</p>}
        </div>
      </div>
    </div>, document.body);
}
