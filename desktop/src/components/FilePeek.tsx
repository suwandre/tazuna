import { SquareArrowOutUpRight, X } from "lucide-react";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { core } from "../lib/tazuna";
import { langOf } from "../lib/markdown";
import { useDialog } from "../lib/dialog";
import { CopyWords, useCopy } from "./Copied";
import { CodeRow, MAX_ROWS, More } from "./DiffView";
import { FindBar } from "./FindBar";
import { dialogShell, quietButton } from "./Controls";
import { SOUND } from "../lib/elsewhere";
import { clock, Sound } from "./Sound";

/** Event dispatched by clickable `PathLabel` and inline code file references (`src/engine.rs:915`; review 24, S1). */
export const PEEK_FILE = "tazuna-peek";
export type PeekRequest = { path: string; line?: number };

export function peekFile(path: string, line?: number) {
  window.dispatchEvent(new CustomEvent<PeekRequest>(PEEK_FILE, { detail: { path, line } }));
}

/** Quick File Peek sheet: read-only syntax-highlighted file preview centered on the target line (windowing around
 * lines past 1,000, supporting added folders, in-file ⌘F Find, Copy path, and 1-click Open in editor at exact line;
 * review 24 S1 + review 25 D3). */
export function FilePeek({ req, cwd, extraDirs, editor, onOpenEditor, onClose }: {
  req: PeekRequest; cwd: string; extraDirs?: string[]; editor?: string; onOpenEditor?: (abs: string, line?: number) => void; onClose: () => void;
}) {
  const dialog = useDialog();
  const [data, setData] = useState<{ path: string; abs: string; text: string; lines: number } | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [copied, copy] = useCopy("Could not copy the path. Select it and copy manually.");
  const targetRef = useRef<HTMLDivElement>(null);
  const [windowLine, setWindowLine] = useState<number>();
  // (a sound is played, not read)
  const sound = SOUND.test(req.path), [heard, setHeard] = useState<[number, number] | null>(null);

  useEffect(() => {
    let live = true;
    setData(null); setErr(null); setWindowLine(undefined); setHeard(null);
    if (sound) return;
    core.readFile(req.path, cwd, extraDirs).then((r) => { if (live) setData(r); }, (e) => { if (live) setErr(String(e).replace(/^Error:\s*/, "")); });
    return () => { live = false; };
  }, [req.path, cwd, extraDirs?.join("|")]);

  useEffect(() => {
    const esc = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      if (document.querySelector("[data-peek-dialog] [role=search]")) return;
      e.preventDefault(); e.stopPropagation(); onClose();
    };
    window.addEventListener("keydown", esc, true);
    return () => window.removeEventListener("keydown", esc, true);
  }, [onClose]);

  useLayoutEffect(() => {
    if (data && req.line && targetRef.current) {
      targetRef.current.scrollIntoView({ block: "center" });
    }
  }, [data, req.line]);

  // A link to a chart should show the chart, not just its XML. Use the project-checked text as an image, never inline markup.
  const chart = useMemo(() => data && !req.line && /\.svg$/i.test(data.path)
    ? `data:image/svg+xml,${encodeURIComponent(data.text)}` : null, [data, req.line]);
  const lines = useMemo(() => (data ? data.text.split(/\r?\n/, data.lines) : []), [data]);
  // Window around target line when a file exceeds MAX_ROWS so lines > 1,000 always render and highlight (review 25, D3).
  const startIdx = useMemo(() => {
    const line = windowLine ?? req.line;
    if (lines.length <= MAX_ROWS || !line || line <= MAX_ROWS - 50) return 0;
    return Math.min(lines.length - MAX_ROWS, line - Math.floor(MAX_ROWS / 3));
  }, [lines.length, req.line, windowLine]);
  const shown = lines.slice(startIdx, startIdx + MAX_ROWS);
  const lang = langOf(data?.path ?? req.path);
  const width = Math.max(3, String(startIdx + shown.length).length);

  return (
    <div onMouseDown={onClose} className="tz-fade fixed inset-0 z-30 grid place-items-center bg-scrim p-8">
      <div ref={dialog} data-peek-dialog role="dialog" aria-modal="true" aria-label={`Preview ${req.path}`} tabIndex={-1} onMouseDown={(e) => e.stopPropagation()}
        className={`${dialogShell(860)} max-h-[min(78vh,720px)] min-h-[160px] w-full! max-w-[min(860px,calc(100vw-4rem))]!`}>
        <div className="flex items-center gap-2 border-b border-line-soft px-4 py-2.5">
          <span className="min-w-0 flex-1 truncate font-mono text-[12.5px] text-ink" title={data?.abs ?? req.path}>
            {data?.path ?? req.path}{req.line ? <span className="text-accent-ink">:{req.line}</span> : null}
          </span>
          {data && <span className="flex-none text-[11.5px] tabular-nums text-faint">{lines.length > MAX_ROWS && `${startIdx + 1}–${startIdx + shown.length} of `}{data.lines} line{data.lines === 1 ? "" : "s"}</span>}
          {heard && <span className="flex-none text-[11.5px] tabular-nums text-faint">{clock(heard[0])}, {heard[1] < 1 << 20 ? `${Math.max(1, Math.round(heard[1] / 1024))} KB` : `${(heard[1] / 1048576).toFixed(1)} MB`}</span>}
          <button type="button" onClick={() => copy(data?.path ?? req.path)} title="Copy path" className={quietButton}><CopyWords done={copied != null}>Copy path</CopyWords></button>
          {editor && data && onOpenEditor && (
            <button type="button" onClick={() => { onOpenEditor(data.abs, req.line); onClose(); }} className={`flex items-center gap-1 ${quietButton}`}>
              <SquareArrowOutUpRight size={12} strokeWidth={1.5} />Open in {editor}
            </button>
          )}
          <button type="button" onClick={onClose} aria-label="Close" title="Close (Esc)" className="grid size-6 flex-none place-items-center rounded text-muted hover:bg-hover"><X size={15} strokeWidth={1.5} /></button>
        </div>
        {/* (as tall as the file: fifteen lines stood in a window of 700 px, review 55) */}
        {sound ? <Sound name={req.path} load={() => core.soundData(req.path, cwd, extraDirs)} onReady={(secs, bytes) => setHeard([secs, bytes])} onOpen={() => { void core.openLocal(req.path, cwd, extraDirs).catch(() => {}); }} /> :
        <div className="relative flex min-h-0 flex-auto flex-col">
        <FindBar rootSelector="[data-peek-find-root]" placeholder="Find in this file" activeWhen={() => true}
          file={{ lines, start: startIdx, reveal: setWindowLine }} />
        <div data-peek-find-root="" className="min-h-0 flex-auto overflow-auto bg-card py-2 font-mono text-[12px] leading-[1.55] select-text">
          {!data && !err && <div className="px-4 py-2 text-faint">Reading file…</div>}
          {err && <div className="px-4 py-2 text-muted">Couldn’t preview <span className="font-mono text-ink-2">{req.path}</span>: {err}.</div>}
          {chart && <img src={chart} alt={req.path} className="mx-auto mb-3 max-h-full max-w-full object-contain" />}
          {data && startIdx > 0 && <div className="px-4 py-0.5 font-sans text-[11px] text-faint select-none">… {startIdx} earlier line{startIdx === 1 ? "" : "s"}</div>}
          {data && shown.map((l, i) => {
            const ln = startIdx + i + 1, hit = req.line === ln;
            return (
              <div key={ln} data-source-line={ln} ref={hit ? targetRef : undefined} className={hit ? "bg-[color-mix(in_srgb,var(--accent)_14%,transparent)] shadow-[inset_2.5px_0_0_var(--accent)]" : undefined}>
                <CodeRow text={l} language={lang} nums={[ln]} width={width} className="pl-2" />
              </div>
            );
          })}
          {data && <More n={lines.length - (startIdx + shown.length)} />}
        </div>
        </div>}
      </div>
    </div>
  );
}
