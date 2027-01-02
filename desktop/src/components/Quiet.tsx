import { useEffect, useRef, type CSSProperties, type ReactNode } from "react";
import { FileDiff } from "lucide-react";
import { GROUND_PICTURE, groundPicture } from "../lib/ground";

// The window on one ground (2027-01-01, lib/chrome.ts GROUND): no sheet and no edges. The sidebar is a slim rail (Sidebar.tsx `slim`)
// with what runs or waits in it; this conversation's subagents stand at the right where there is room.

export type RailChat = { key: string; title: string; place: string; state: "working" | "asking" | "stopped" | "paused" | "idle" | "news"; active: boolean; go: () => void };
const SAID = { working: "Working", asking: "Needs you", stopped: "Stopped", paused: "Paused", news: "Done", idle: "" };

/** What runs, waits or ended unread, in the slim sidebar while its list is shut (Sidebar.tsx `slim`): a dot each. */
export function RailChats({ chats }: { chats: RailChat[] }) {
  return <div className="tz-qpart tz-qchats">{chats.map((c) => (
    <button key={c.key} className="tz-qrow" onClick={c.go} aria-current={c.active || undefined} aria-label={`${c.title}${SAID[c.state] ? `: ${SAID[c.state]}` : ""}`}>
      <i><b className={`tz-qdot ${c.state}`} /></i>
      <span className="tz-qword"><span className="tz-qtitle">{c.title}</span><small className={c.state}>{SAID[c.state] || c.place}</small></span>
    </button>))}</div>;
}

/** The subagents of the latest message, and above them what changed. Only while there are some: the figures alone here looked lost
 * (the user, 2027-01-01), they are the message box's; as tall as what it says. */
export function QuietCard({ files, onReview, subs }: { files: { added: number | null; removed: number | null }[]; onReview?: () => void; subs: ReactNode }) {
  const add = files.reduce((n, f) => n + (f.added ?? 0), 0), del = files.reduce((n, f) => n + (f.removed ?? 0), 0);
  return (
    <aside aria-label="This conversation" className="tz-quiet-card [--ring:var(--card)]">
      {files.length > 0 && <button onClick={onReview} className="tz-qline" title="Review the changes"><FileDiff size={15} strokeWidth={1.5} className="text-faint" /><span className="text-ink">{files.length} {files.length === 1 ? "file" : "files"} changed</span>
        <span className="ml-auto tabular-nums"><span className="text-ok">+{add}</span> <span className="text-bad">−{del}</span></span></button>}
      <section>{subs}</section>
    </aside>
  );
}

/** The picture: reins as cloth, in dots, still; or one's own (lib/ground.ts), in the same dots or as it is. One for the whole
 * window, under everything on it; what has words on it dims it there (styles.css, "haze"), so it runs on behind the sidebar and
 * the card and ends at no edge. Drawn once per size and look. On a sharp screen a dot is one pixel of the picture, shown 2.5 px
 * wide: 1 MB for a window of 1600 by 1000 where its full size takes 26. A background, so it is no layer of its own. `left`: a
 * sidebar that is a column. */
const BAYER = [0, 32, 8, 40, 2, 34, 10, 42, 48, 16, 56, 24, 50, 18, 58, 26, 12, 44, 4, 36, 14, 46, 6, 38, 60, 28, 52, 20, 62, 30, 54, 22, 3, 35, 11, 43, 1, 33, 9, 41, 51, 19, 59, 27, 49, 17, 57, 25, 15, 47, 7, 39, 13, 45, 5, 37, 63, 31, 55, 23, 61, 29, 53, 21];
const CELL = 5, ease = (k: number) => { const c = Math.min(1, Math.max(0, k)); return c * c * (3 - 2 * c); };
// folds of cloth: one wave bent by two slower ones, inside a band that falls from the upper right to the lower left
const cloth = (px: number, py: number) => {
  const x = px / 900, y = py / 900, bend = 0.34 * Math.sin(2.1 * x + 0.7) + 0.16 * Math.sin(4.3 * x - 2.2 * y + 1.9), v = y + 0.42 * x + bend;
  return Math.pow(0.5 + 0.5 * Math.sin(17 * v + 2.6 * Math.sin(1.7 * x + 3.1 * y)), 2.2) * Math.exp(-Math.pow((v - 0.98) / 0.36, 2));
};
/** One's own picture as light, one value a dot: as large as covers the window, its darkest and lightest parts pulled apart (a
 * grey photo was one even field), and turned over on the light ground, where the dots are the dark parts. */
function lightOf(pic: HTMLImageElement, W: number, H: number, dark: boolean) {
  const w = Math.ceil(W / CELL), h = Math.ceil(H / CELL), c = document.createElement("canvas"), g = c.getContext("2d", { willReadFrequently: true })!, k = Math.max(w / pic.naturalWidth, h / pic.naturalHeight);
  c.width = w; c.height = h; g.fillStyle = dark ? "#000" : "#fff"; g.fillRect(0, 0, w, h); g.imageSmoothingQuality = "high";
  g.drawImage(pic, (w - pic.naturalWidth * k) / 2, (h - pic.naturalHeight * k) / 2, pic.naturalWidth * k, pic.naturalHeight * k);
  const d = g.getImageData(0, 0, w, h).data, lum = new Float32Array(w * h);
  for (let i = 0; i < lum.length; i++) lum[i] = (0.2126 * d[4 * i] + 0.7152 * d[4 * i + 1] + 0.0722 * d[4 * i + 2]) / 255;
  const sorted = Float32Array.from(lum).sort(), lo = sorted[Math.floor(lum.length * 0.04)], hi = Math.max(lo + 0.08, sorted[Math.floor(lum.length * 0.97)]);
  return (px: number, py: number) => { const v = Math.min(1, Math.max(0, (lum[Math.floor(py / CELL) * w + Math.floor(px / CELL)] - lo) / (hi - lo))); return 0.82 * Math.pow(dark ? v : 1 - v, 1.5); };
}
export function QuietDots({ left, own }: { left: number; /** one's own picture: how it is shown, and how much of it */ own?: { as: "dots" | "photo"; at: "soft" | "medium" | "strong" } }) {
  const box = useRef<HTMLDivElement>(null), mine = !!own, photo = own?.as === "photo";
  useEffect(() => {
    const el = box.current!;
    let timer = 0, gone = false, pic: HTMLImageElement | null = null;
    const draw = () => {
      const W = el.clientWidth, H = el.clientHeight, unit = devicePixelRatio >= 2 ? 2.5 : 1; if (!W || !H) return;
      if (mine && !pic) { el.style.backgroundImage = "none"; return; }
      if (photo) { el.style.backgroundImage = `url(${pic!.src})`; el.style.backgroundSize = "cover"; return; }
      const c = document.createElement("canvas"); c.width = Math.ceil(W / unit); c.height = Math.ceil(H / unit);
      const g = c.getContext("2d")!, dark = document.documentElement.classList.contains("dark"), at = pic ? lightOf(pic, W, H, dark) : cloth; g.fillStyle = dark ? "#f5f1e9" : "#4a453a";
      for (let j = 0; j * CELL < H; j++) for (let i = 0; i * CELL < W; i++) {
        // (none under the window's top row and its status bar)
        const px = i * CELL, py = j * CELL, lum = at(px, py) * ease((py - 40) / 110) * ease((H - 30 - py) / 70);
        if (lum * 64 > BAYER[(j & 7) * 8 + (i & 7)] + 2) { g.globalAlpha = 0.11 + 0.32 * lum; g.fillRect(px / unit, py / unit, 2.5 / unit, 2.5 / unit); }
      }
      // (as data: the app's content policy takes no blob: for a picture, and says so only in its console)
      el.style.backgroundImage = `url(${c.toDataURL()})`; el.style.backgroundSize = `${c.width * unit}px ${c.height * unit}px`;
    };
    const read = () => void groundPicture().then((src) => { if (gone) return; if (!src) { pic = null; draw(); return; } const i = new Image(); i.onload = () => { if (!gone) { pic = i; draw(); } }; i.src = src; });
    if (mine) read(); else draw();
    const again = () => { clearTimeout(timer); timer = window.setTimeout(draw, 160); }, size = new ResizeObserver(again), look = new MutationObserver(again);
    size.observe(el); look.observe(document.documentElement, { attributeFilter: ["class"] }); window.addEventListener(GROUND_PICTURE, read);
    return () => { gone = true; size.disconnect(); look.disconnect(); window.removeEventListener(GROUND_PICTURE, read); clearTimeout(timer); };
  }, [mine, photo]);
  return <div ref={box} aria-hidden="true" data-photo={photo || undefined} data-at={own?.at} className="tz-quiet-dots" style={{ "--ql": `${left}px` } as CSSProperties} />;
}
