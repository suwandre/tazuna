// All uncommitted changes, and notes on their lines that go to the agent as one message.
import { useEffect, useRef, useState } from "react";
import { folds, letter, rowsOf, said, shown, statusOf, type Note, type Shown } from "../src/lib/review";
import type { Review as Data } from "../src/lib/tazuna";
import { app, useApp } from "./app";
import { Icon, nameOf, Parts } from "./bits";
import { In, Stay, Swap } from "./move";
import { Lines } from "./step";

type Line = { path: string; line: number; quote: string };
type Notes = { kept: Note[]; drafts: (Line & { text: string })[] };
const saved = <T,>(key: string, empty: T): T => { try { return JSON.parse(localStorage.getItem(key) ?? "null") ?? empty; } catch { return empty; } };

export function Review({ c, pc, dir }: { c: string; pc: string; dir: string | null }) {
  const a = useApp(), key = `notes:${pc}:uncommitted:${c}`, diff = `diff:${pc}`;
  const [r, set] = useState<Data | null>(() => { const last = saved<{ c: string; patch: Data } | null>(diff, null); return last?.c === c ? last.patch : null; }), [failed, setFailed] = useState(""), [notes, setNotes] = useState<Notes>(() => saved(key, { kept: [], drafts: [] }));
  const [open, setOpen] = useState<Record<string, boolean>>({}), [at, setAt] = useState<Line | null>(null), [text, setText] = useState(""), request = useRef(0);
  const read = () => {
    if (app.pc?.id !== pc) return;
    const n = ++request.current;
    void a.ask<Data>({ op: "changes", c }).then((v) => {
      if (n !== request.current || app.pc?.id !== pc) return;
      setFailed(v.error ?? "");
      if (!v.error) {
        set(v);
        // Only the most recently viewed patch per computer is kept for notes offline.
        try { localStorage.setItem(diff, JSON.stringify({ c, patch: v })); } catch { /* large patches need the computer */ }
      }
    }, (e) => { if (n === request.current && app.pc?.id === pc) setFailed((e as Error).message); });
  };
  useEffect(() => { if (a.state === "on") read(); return () => { request.current++; }; }, [c, pc, a.state]);
  const change = (n: Notes) => {
    setNotes(n);
    try { if (n.kept.length || n.drafts.length) localStorage.setItem(key, JSON.stringify(n)); else localStorage.removeItem(key); }
    catch { a.say("This phone could not save your notes."); }
  };
  const on = (x: Line, y: Line) => x.path === y.path && x.line === y.line && x.quote === y.quote;
  const files = r ? shown(r) : [], sum = files.reduce((n, f) => [n[0] + f.added, n[1] + f.removed], [0, 0]);
  const add = (f: Shown, i: number, k: number) => {
    const rows = rowsOf(f), n = rows.findIndex((x) => x.k === k && x.i === i), x = rows[n];
    if (!x) return;
    const line = { path: f.path, line: x.line, quote: x.quote };
    const old = notes.drafts.find((m) => on(m, line)) ?? notes.kept.find((m) => on(m, line));
    setText(old?.text ?? "");
    setAt(line);
  };
  const save = () => {
    if (!at) return;
    const rest = notes.kept.filter((m) => !on(m, at));
    change({ drafts: notes.drafts.filter((m) => !on(m, at)), kept: text.trim() ? [...rest, { id: Date.now(), scope: "uncommitted", ...at, around: ["", ""], text: text.trim() }] : rest });
    setAt(null);
  };
  const cancel = () => { if (at) change({ ...notes, drafts: notes.drafts.filter((m) => !on(m, at)) }); setAt(null); };
  const send = () => {
    if (!app.send(letter(notes.kept, r?.prefix ?? ""), { pc, c, dir })) return;
    change({ ...notes, kept: [] });
    a.back();
  };
  return (<>
    <header className="on"><button className="ib" aria-label="Back" onClick={() => a.back()}><Icon n="back" size={24} /></button>
      <span className="ti"><span className="cut">All uncommitted changes</span><span className="sub cut">{r && <Parts of={[`${files.length} file${files.length === 1 ? "" : "s"}`, <><span className="p">+{sum[0]}</span> <span className="m">−{sum[1]}</span></>]} />}</span></span>
      <button className="ib" aria-label="Read again" disabled={a.state !== "on"} onClick={read}><Icon n="again" size={19} /></button></header>
    <div className="scroll">
      {!r && !failed && <p className="empty">{a.state === "off" ? "No copy of the changes is kept on this phone." : "Reading the changes from your computer"}</p>}
      {(failed || (r && a.state !== "on")) && <p className="ban" role="status">{r && "Showing the last copy. "}{failed || "Your computer can't be reached yet."}</p>}
      {r && !files.length && <p className="empty">Nothing has changed since the last commit.</p>}
      {files.map((f) => {
        const why = folds(f), is = open[f.path] ?? !why, dir = f.path.slice(0, -nameOf(f.path).length).replace(/\/$/, ""), words = said(f);
        return (<section key={f.path}>
          <button className="file" aria-expanded={is} onClick={() => setOpen({ ...open, [f.path]: !is })}><b className="cut">{nameOf(f.path)}</b><span className="sub cut">{statusOf(f)[0] === "M" ? dir : `${dir ? `${dir}, ` : ""}${statusOf(f)[1]}`}</span>{!f.binary && <><span className="p">+{f.added}</span><span className="m">−{f.removed}</span></>}</button>
          <Stay>{is && <In key="d" way="grow"><div className="diff">{words && <p className="sub pad">{words}</p>}
            {f.pieces.map((p, k) => <div key={k} className="piece"><Lines p={p} on={(i) => add(f, i, k)} under={(i) => {
              const x = rowsOf(f).find((y) => y.k === k && y.i === i), line = x && { path: f.path, line: x.line, quote: x.quote };
              const here = line && at && on(at, line), note = line && notes.kept.find((m) => on(m, line)), draft = line && notes.drafts.some((m) => on(m, line));
              return <Stay>{here ? <In key="e" way="grow"><div className="note"><textarea autoFocus rows={2} aria-label="Your note" placeholder="Your note on this line" value={text} onChange={(e) => {
                const text = e.currentTarget.value;
                setText(text); change({ ...notes, drafts: [...notes.drafts.filter((m) => !on(m, at)), { ...at, text }] });
              }} /><div className="acts"><button onClick={cancel}>Cancel</button><button className="yes" onClick={save}>{text.trim() || !note ? "Keep" : "Remove"}</button></div></div></In>
                : note || draft ? <In key="n" way="grow"><div className="note">{note?.text}{draft && <p className="sub">Unfinished note</p>}<div className="acts"><button onClick={() => add(f, i, k)}>{draft ? "Continue note" : "Edit"}</button>{note && <button onClick={() => change({ ...notes, kept: notes.kept.filter((m) => m !== note) })}>Remove</button>}</div></div></In> : null}</Stay>;
            }} /></div>)}</div></In>}
            {!is && why && <In key="w" way="grow"><p className="sub pad">{why}</p></In>}</Stay>
        </section>);
      })}
      <div className="end-room" />
    </div>
    <div className="box">{a.readOnly ? <p className="cap mid" role="status">Read only on {a.pc?.name}. Notes stay on this phone.</p>
      : notes.kept.length ? <button className="btn go wide" onClick={send}><Swap>{`Send ${notes.kept.length} note${notes.kept.length === 1 ? "" : "s"}`}</Swap></button>
      : !!files.length && <p className="cap mid">Tap a line to leave a note.</p>}</div>
  </>);
}
