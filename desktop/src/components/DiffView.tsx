import { X } from "lucide-react";
import { Fragment, useEffect, useMemo, type HTMLAttributes, type ReactNode } from "react";
import type { Diff } from "../lib/tazuna";
import { code, langOf } from "../lib/markdown";
import { numbered, parse, wordMarks } from "../lib/unidiff";
import { useDialog } from "../lib/dialog";
import { dialogShell } from "./Controls";

// One file's diff for a turn, over the transcript; Esc or a click outside closes it.
// Uses shared CodeRow (line numbers, syntax tint, word marks, clean copy) matching Steps and Review (DESIGN.md; review 24, D11).
/** `plain`: any text, shown as numbered syntax-coloured code (a plugin's code), not as a diff. */
export function DiffView({ diff, onClose, plain }: { diff: Diff; onClose: () => void; plain?: boolean }) {
  const dialog = useDialog();
  useEffect(() => {
    const esc = (e: KeyboardEvent) => { if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); onClose(); } };
    window.addEventListener("keydown", esc, true);
    return () => window.removeEventListener("keydown", esc, true);
  }, [onClose]);
  const lang = langOf(diff.path);
  const parsed = useMemo(() => (plain ? [] : parse(diff.text)), [diff.text, plain]);
  const plainLines = useMemo(() => (plain ? diff.text.split("\n") : []), [diff.text, plain]);
  return (
    <div onMouseDown={onClose} className="tz-fade fixed inset-0 z-30 grid place-items-center bg-scrim p-10">
      <div ref={dialog} role="dialog" aria-modal="true" aria-label="Changes" tabIndex={-1} onMouseDown={(e) => e.stopPropagation()} className={`${dialogShell(860)} w-full! max-w-[min(860px,calc(100vw-5rem))]!`}>
        <div className="flex items-center gap-2 border-b border-line-soft px-4 py-2.5">
          <span className="flex-1 truncate font-mono text-[12.5px] text-ink">{diff.path}</span>
          <button onClick={onClose} aria-label="Close" title="Close (Esc)" className="grid size-6 place-items-center rounded text-muted hover:bg-hover"><X size={15} strokeWidth={1.5} /></button>
        </div>
        <div className="overflow-auto bg-card py-2 font-mono text-[12px] leading-[1.55] select-text">
          {diff.text.trim() === "" ? <div className="px-4 text-faint">No text diff (a binary file, or nothing left to compare).</div>
            : plain ? (() => {
              const shown = plainLines.slice(0, MAX_ROWS), w = Math.max(3, String(plainLines.length).length);
              return <>{shown.map((l, i) => <CodeRow key={i} text={l} language={lang} nums={[i + 1]} width={w} className="pl-2" />)}<More n={plainLines.length - shown.length} /></>;
            })()
            : parsed.length > 0 ? parsed.map((f, fi) => f.pieces.map((p, pi) => {
              const nums = numbered(p), marks = wordMarks(p), w = Math.max(3.5, String(Math.max(p.oldStart, p.newStart) + p.lines.length).length);
              return (
                <div key={`${fi}:${pi}`} className={fi + pi > 0 ? "mt-1 border-t border-line-soft pt-1" : ""}>
                  <div className="bg-accent-soft/40 px-4 py-0.5 text-[11.5px] text-faint">{p.header}</div>
                  {nums.slice(0, MAX_ROWS).map((l, i) => (
                    <CodeRow key={i} text={l.line.slice(1)} kind={l.line[0]} mark={marks.get(i)} language={langOf(f.path) ?? lang} nums={[l.old, l.new]} width={w} className="pl-2" />
                  ))}
                  <More n={nums.length - MAX_ROWS} />
                </div>
              );
            }))
            : diff.text.split("\n").slice(0, MAX_ROWS).map((l, i) => <CodeRow key={i} text={l} kind={l.startsWith("+") || l.startsWith("-") ? l[0] : " "} language={lang} className="pl-2" />)}
        </div>
      </div>
    </div>
  );
}

/** Lines longer than this are drawn plain: no colours, no word marks (a 200 KB line of minified JS was thousands of spans and
 * froze an approval for 12 s). */
export const LONG = 2000;
/** At most this many rows of a step's code are drawn; the rest is said in one line ("… 400 more lines"). */
export const MAX_ROWS = 1000;

/** One row of code, the review's and a step's alike: its line numbers in a gutter (`nums`, `width` digits wide), a diff's
 * +/− in a narrow column of its own (`kind`; none for a file's text), the code coloured by its language with the changed
 * words marked (`mark`: in ink, no syntax colours, on the stronger tint), and a wrapped line hanging under its own indent in
 * the code's column, never under the gutter. A + or − row is tinted whole (--diff-add, --diff-del). The gutter is drawn by
 * CSS (`tz-gut`): a copy takes the code alone. */
export function CodeRow({ text, kind, nums, width = 3, mark, language, plain, className = "", before, children, ...rest }: {
  text: string; kind?: string; nums?: (number | null)[]; width?: number; mark?: [number, number][]; language?: string | null;
  /** a note among the lines (a search's "--", a read's "[lines …]"): no colours */ plain?: boolean; before?: ReactNode; children?: ReactNode;
} & HTMLAttributes<HTMLDivElement>) {
  const add = kind === "+", del = kind === "-", long = text.length > LONG, lang = long ? "text" : language;
  // an empty line is a <br>: its height, and one blank line in a copy (a space was copied; an empty cell was dropped)
  const body: ReactNode = !text ? <br /> : plain ? text : mark?.length && !long
    ? <>{mark.map(([a, b], i) => <Fragment key={i}>{code(text.slice(mark[i - 1]?.[1] ?? 0, a), 0, false, lang)}
      <mark className={`rounded-sm text-ink ${add ? "bg-diff-add-word" : "bg-diff-del-word"}`}>{text.slice(a, b)}</mark></Fragment>)}{code(text.slice(mark[mark.length - 1][1]), 0, false, lang)}</>
    : code(text, 0, false, lang);
  // a wrapped line hangs under its own indent, two columns in (design review 10: it went back to the code's first column)
  const lead = (text.match(/^[ \t]*/)?.[0] ?? "").replace(/\t/g, "    ").length + 2;
  return (
    <div {...rest} className={`flex min-w-0 ${add ? "bg-diff-add" : del ? "bg-diff-del" : ""} ${className}`}>
      {before}
      {nums?.map((n, i) => <span key={i} data-n={n ?? ""} className="tz-gut flex-none pr-2 text-right tabular-nums text-faint" style={{ width: `calc(${width}ch + 0.5rem)` }} />)}
      {kind != null && <span data-n={kind === " " ? "" : del ? "−" : kind} className={`tz-gut w-4 flex-none ${add ? "text-ok" : del ? "text-bad" : "text-faint"}`} />}
      <span className={`min-w-0 flex-1 whitespace-pre-wrap pr-3 [overflow-wrap:anywhere] [tab-size:4] ${plain ? "text-faint" : "text-ink-2"}`} style={{ paddingLeft: `${lead}ch`, textIndent: `-${lead}ch` }}>{body}</span>
      {children}
    </div>
  );
}

/** "… 400 more lines": what a step leaves undrawn past MAX_ROWS. */
export const More = ({ n }: { n: number }) => n > 0 ? <div className="px-2.5 py-0.5 font-sans text-[11px] text-faint select-none">… {n} more line{n === 1 ? "" : "s"}</div> : null;
