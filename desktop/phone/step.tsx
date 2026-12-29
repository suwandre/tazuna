// One step of a reply, whole: what it was given and what came back, fetched when it is opened.
import { useEffect, useState } from "react";
import { code } from "../src/lib/markdown";
import { editPiece, numbered, wordMarks, type Piece } from "../src/lib/unidiff";
import { editStart, resultCode, saysDone, stripCd } from "../src/lib/steps";
import { actionsOf, browsedParts, browsedSaid, isBrowser, saidOf } from "../src/lib/onpage";
import { isHear, PAGE_SOUND, pageSound } from "../src/lib/hearing";
import { app } from "./app";
import { nameOf, Path } from "./bits";

type Input = Record<string, unknown> | null | undefined;
const own = (n: string) => n.replace(/^mcp__\w+?__/, ""), str = (i: Input, k: string) => (typeof i?.[k] === "string" ? (i[k] as string) : null);
/** As much as a phone draws of one step: more is read on the computer. */
const LINES = 1500;

/** A piece of a diff: each line with its number, what changed inside it marked. `on`: a line can be tapped. */
export function Lines({ p, on, under, bare }: { p: Piece; on?: (i: number) => void; under?: (i: number) => React.ReactNode; /** its place in the file is not known */ bare?: boolean }) {
  const marks = wordMarks(p);
  return <>{numbered(p).map((r, i) => {
    if (r.line[0] === "\\") return null;
    const k = r.line[0] === "+" ? "a" : r.line[0] === "-" ? "d" : "", t = r.line.slice(1), m = marks.get(i);
    const words = !m?.length ? t : m.reduce<{ at: number; out: React.ReactNode[] }>((s, [a, b]) => ({ at: b, out: [...s.out, t.slice(s.at, a), <mark key={a}>{t.slice(a, b)}</mark>] }), { at: 0, out: [] });
    const line = <><i>{bare ? r.line[0].trim() : r.new ?? r.old}</i><span>{Array.isArray(words) || typeof words === "string" ? words || "\u00a0" : <>{words.out}{t.slice(words.at)}</>}</span></>;
    return <div key={i}>{on ? <button className={`dl ${k}`} onClick={() => on(i)} aria-label={`Line ${r.new ?? r.old}: note`}>{line}</button> : <div className={`dl ${k}`}>{line}</div>}{under?.(i)}</div>;
  })}</>;
}

/** What an edit or a write puts into its file. */
export function Given({ name, input, result }: { name: string; input: Input; result?: string }) {
  const n = own(name), text = str(input, "content"), edits = Array.isArray(input?.edits) ? (input!.edits as Input[]) : [input];
  if (/^write$/i.test(n) && text != null) return <div className="diff"><Lines p={cutTo(editPiece("", text))} /></div>;
  const pieces = edits.flatMap((e) => { const a = str(e, "old_string") ?? str(e, "old"), b = str(e, "new_string") ?? str(e, "new"); const at = b == null ? null : editStart(result, b); return a == null || b == null ? [] : [{ p: editPiece(a, b, at ?? 1), bare: at == null }]; });
  return pieces.length ? <div className="diff">{pieces.map((e, i) => <Lines key={i} p={cutTo(e.p)} bare={e.bare} />)}</div> : <pre className="cmd">{JSON.stringify(input, null, 1)}</pre>;
}
const cutTo = (p: Piece): Piece => (p.lines.length > LINES ? { ...p, lines: p.lines.slice(0, LINES) } : p);

/** A step on a page: what was done there, and what the page said. */
function OnPage({ s }: { s: Whole }) {
  const all = actionsOf(s.input), { verb, target } = browsedSaid(s.input, s.result), { text } = browsedParts(s.result!, all.length), said = saidOf(s.result, all.length).filter(Boolean);
  return <div className="step-of"><h3>{all.length > 1 ? target || "On the page" : `${verb} ${target}`.trim()}</h3><pre className={`out ${s.error ? "bad" : ""}`}>{said.join("\n")}</pre>{text && <><h4>The page</h4><pre className="out">{text}</pre></>}</div>;
}

export type Whole = { name: string; input: Input; result?: string; error?: boolean; declined?: boolean; refused?: boolean; unclear?: boolean; running?: boolean; secs?: number };
export function StepSheet({ c, i }: { c: string; i: number }) {
  const [s, set] = useState<Whole | null>(null), [failed, setFailed] = useState("");
  useEffect(() => { app.ask<Whole>({ op: "step", c, i }).then(set, (e) => setFailed((e as Error).message)); }, [c, i]);
  if (!s) return <><h3>Step</h3><p className="us sub">{failed || "Reading it from your computer"}</p></>;
  if (isBrowser(s.name) && !s.running && s.result != null && !s.declined) return <OnPage s={s} />;
  const n = own(s.name), cwd = app.talks.get(c)?.top.cwd, cmd = str(s.input, "command"), heard = isHear(s.name), page = heard && pageSound(s.input?.path), file = page ? null : str(s.input, "file_path") ?? str(s.input, "path"), edit = /^(multi_?edit|edit|write)$/i.test(n);
  const result = s.declined && !s.refused ? "You declined it." : edit && !s.error && saysDone(s.result) ? undefined : s.result?.trimEnd(), rows = result && !s.error ? resultCode(s.name, s.input, result) : null, lines = result?.split("\n") ?? [];
  return (
    <div className="step-of"><h3>{cmd ? "Command" : file ? nameOf(file) : page ? PAGE_SOUND[0].toUpperCase() + PAGE_SOUND.slice(1) : n}</h3>
      {file && file !== nameOf(file) && <p className="sub"><Path of={file} /></p>}
      {heard && str(s.input, "question") && <p className="sub">Asked: {str(s.input, "question")}</p>}
      {cmd ? <pre className="cmd">{stripCd(cmd, cwd).cmd}</pre> : edit ? <div className="given all"><Given name={s.name} input={s.input} result={s.result} /></div> : !file && !heard && s.input && Object.keys(s.input).length > 0 && <pre className="cmd">{Object.entries(s.input).map(([k, v]) => `${k}: ${typeof v === "string" ? v : JSON.stringify(v)}`).join("\n")}</pre>}
      {s.running ? <p className="sub live pulse">Still running</p> : result == null ? !edit && <p className="sub">It gave nothing back.</p>
        : <><h4>{s.refused ? "It was refused" : s.declined ? "" : s.error ? "It failed" : "Result"}</h4>{s.unclear && <p className="sub">Its output went through a pipe, which hides whether it failed.</p>}<pre className={`out ${s.error ? "bad" : ""}`}>{rows ? rows.rows.slice(0, LINES).map((r, k) => <span key={k} className="r"><i>{r.n ?? ""}</i>{code(r.code, 0, true, rows.lang)}</span>) : lines.slice(0, LINES).join("\n")}</pre>
          {(rows?.rows.length ?? lines.length) > LINES && <p className="sub">The first {LINES.toLocaleString()} lines. The rest is on your computer.</p>}</>}
    </div>
  );
}
