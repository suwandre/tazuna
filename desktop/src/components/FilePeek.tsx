import { Check, Copy, SquareArrowOutUpRight, X } from "lucide-react";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { core } from "../lib/tazuna";
import { langOf } from "../lib/markdown";
import { useDialog } from "../lib/dialog";
import { CodeRow, MAX_ROWS, More } from "./DiffView";
import { dialogShell, quietButton } from "./Controls";

/** Event dispatched by clickable `PathLabel` and inline code file references (`src/engine.rs:915`; review 24, S1). */
export const PEEK_FILE = "tazuna-peek";
export type PeekRequest = { path: string; line?: number };

export function peekFile(path: string, line?: number) {
  window.dispatchEvent(new CustomEvent<PeekRequest>(PEEK_FILE, { detail: { path, line } }));
}

/** Quick File Peek sheet: read-only syntax-highlighted file preview centered on the target line,
 * with Copy path and 1-click Open in editor (reuses shared CodeRow; review 24, S1). */
export function FilePeek({ req, cwd, editor, onOpenEditor, onClose }: {
  req: PeekRequest; cwd: string; editor?: string; onOpenEditor?: (abs: string) => void; onClose: () => void;
}) {
  const dialog = useDialog();
  const [data, setData] = useState<{ path: string; abs: string; text: string; lines: number } | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const targetRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    let live = true;
    setData(null); setErr(null);
    core.readFile(req.path, cwd).then((r) => { if (live) setData(r); }, (e) => { if (live) setErr(String(e).replace(/^Error:\s*/, "")); });
    return () => { live = false; };
  }, [req.path, cwd]);

  useEffect(() => {
    const esc = (e: KeyboardEvent) => { if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); onClose(); } };
    window.addEventListener("keydown", esc, true);
    return () => window.removeEventListener("keydown", esc, true);
  }, [onClose]);

  useLayoutEffect(() => {
    if (data && req.line && targetRef.current) {
      targetRef.current.scrollIntoView({ block: "center" });
    }
  }, [data, req.line]);

  const lines = useMemo(() => (data ? data.text.split("\n") : []), [data]);
  const shown = lines.slice(0, MAX_ROWS);
  const lang = langOf(data?.path ?? req.path);
  const width = Math.max(3, String(shown.length).length);

  const copy = () => {
    navigator.clipboard?.writeText(data?.path ?? req.path).then(() => { setCopied(true); setTimeout(() => setCopied(false), 1400); }, () => {});
  };

  return (
    <div onMouseDown={onClose} className="tz-fade fixed inset-0 z-30 grid place-items-center bg-scrim p-8">
      <div ref={dialog} role="dialog" aria-modal="true" aria-label={`Preview ${req.path}`} tabIndex={-1} onMouseDown={(e) => e.stopPropagation()}
        className={`${dialogShell(860)} h-[min(78vh,720px)] w-full! max-w-[min(860px,calc(100vw-4rem))]!`}>
        <div className="flex items-center gap-2 border-b border-line-soft px-4 py-2.5">
          <span className="min-w-0 flex-1 truncate font-mono text-[12.5px] text-ink" title={data?.abs ?? req.path}>
            {data?.path ?? req.path}{req.line ? <span className="text-accent-ink">:{req.line}</span> : null}
          </span>
          {data && <span className="flex-none text-[11.5px] tabular-nums text-faint">{data.lines} line{data.lines === 1 ? "" : "s"}</span>}
          <button type="button" onClick={copy} title="Copy path" className={`flex items-center gap-1 ${quietButton}`}>
            {copied ? <Check size={12} strokeWidth={1.75} className="text-ok" /> : <Copy size={12} strokeWidth={1.5} />}{copied ? "Copied" : "Copy path"}
          </button>
          {editor && data && onOpenEditor && (
            <button type="button" onClick={() => { onOpenEditor(data.abs); onClose(); }} className={`flex items-center gap-1 ${quietButton}`}>
              <SquareArrowOutUpRight size={12} strokeWidth={1.5} />Open in {editor}
            </button>
          )}
          <button type="button" onClick={onClose} aria-label="Close" title="Close (Esc)" className="grid size-6 flex-none place-items-center rounded text-muted hover:bg-hover"><X size={15} strokeWidth={1.5} /></button>
        </div>
        <div className="min-h-0 flex-1 overflow-auto bg-card py-2 font-mono text-[12px] leading-[1.55] select-text">
          {!data && !err && <div className="px-4 py-2 text-faint">Reading file…</div>}
          {err && <div className="px-4 py-2 text-muted">Couldn’t preview <span className="font-mono text-ink-2">{req.path}</span>: {err}.</div>}
          {data && shown.map((l, i) => {
            const ln = i + 1, hit = req.line === ln;
            return (
              <div key={i} ref={hit ? targetRef : undefined} className={hit ? "bg-[color-mix(in_srgb,var(--accent)_14%,transparent)] shadow-[inset_2.5px_0_0_var(--accent)]" : undefined}>
                <CodeRow text={l} language={lang} nums={[ln]} width={width} className="pl-2" />
              </div>
            );
          })}
          {data && <More n={lines.length - shown.length} />}
        </div>
      </div>
    </div>
  );
}
